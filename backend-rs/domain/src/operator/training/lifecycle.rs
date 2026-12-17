use super::*;
const FEATURE: &str = "plan-lifecycle-v1";
fn capable(v: &Value, f: &str) -> bool {
    array(&v["client_features"]).iter().any(|x| x == f)
}
fn outdated() -> Error {
    err(
        409,
        "plan_lifecycle_client_outdated",
        "当前页面不支持清单开始与暂停，请刷新页面后重试",
    )
}
fn required() -> Error {
    conflict("plan_lifecycle_transition_required")
}
fn contains(v: &Value, routine: bool) -> bool {
    match v {
        Value::Object(o) => o.iter().any(|(k, x)| {
            let found = if routine {
                k == "routine_periods" && !array(x).is_empty()
                    || k == "fixed_sources"
                        && array(x)
                            .iter()
                            .any(|d| d.get("start_date").is_some() || d.get("end_date").is_some())
            } else {
                k == "custom_spend_overrides" && !array(x).is_empty()
            };
            found || contains(x, routine)
        }),
        Value::Array(a) => a.iter().any(|x| contains(x, routine)),
        _ => false,
    }
}
fn protect(old: &Value, v: &Value) -> Result<()> {
    if !capable(v, "routine-periods-v1") && (contains(old, true) || contains(v, true)) {
        return Err(conflict("routine_periods_client_outdated"));
    }
    Ok(())
}
pub fn workspace_settings(old: &Value, v: &mut Value) -> Result<()> {
    for k in ["stamina_sources", "routine_defaults"] {
        if let Some(x) = old.get(k)
            && v.get(k).is_none()
        {
            v[k] = x.clone();
        }
    }
    if v.get("stamina_sources") != old.get("stamina_sources") {
        protect(old, v)?;
    }
    strip(v, "client_features");
    Ok(())
}
pub fn check_plans(
    old: &Value,
    v: &mut Value,
    schedules: &HashMap<String, Value>,
    today: &str,
) -> Result<()> {
    let feature = capable(v, FEATURE);
    if !feature
        && array(&old["plans"])
            .iter()
            .chain(array(&v["plans"]))
            .any(|p| status(p) != "active")
    {
        return Err(outdated());
    }
    let previous: HashMap<_, _> = array(&old["plans"])
        .iter()
        .map(|p| (s(&p["id"]), p))
        .collect();
    for p in v["plans"].as_array_mut().ok_or_else(storage)? {
        let id = s(&p["id"]);
        let prior = previous.get(id).copied().unwrap_or(&Value::Null);
        if !prior.is_null()
            && status(p) == status(prior)
            && p.get("start_date") == prior.get("start_date")
            && p.get("paused_at") == prior.get("paused_at")
        {
            continue;
        }
        let schedule = &schedules.get(id).unwrap_or(&Value::Null)["schedule"];
        let paused = array(&schedule["pause_periods"])
            .last()
            .filter(|x| x.get("end_date").is_none())
            .and_then(|x| x.get("from_date"));
        if status(prior) == "paused" {
            return Err(required());
        }
        if let Some(d) = paused
            && prior.is_null()
            && feature
            && status(p) != "scheduled"
        {
            p["status"] = json!("paused");
            p["paused_at"] = d.clone();
            continue;
        }
        if status(p) == "paused"
            || paused.is_some()
            || status(p) == "scheduled" && schedule.is_object()
        {
            return Err(required());
        }
        if p.get("start_date").is_some()
            && p.get("start_date") != prior.get("start_date")
            && s(&p["start_date"]) <= today
        {
            return Err(bad(
                "plans.start_date",
                "The earliest start date is tomorrow",
            ));
        }
    }
    Ok(())
}
fn active(v: &Value) -> Result<()> {
    if v["schedule"]["result"]["status"] == "paused" {
        return Err(bad(
            "result.status",
            "A paused result is created by the pause action",
        ));
    }
    Ok(())
}
pub fn check_schedule(plan: &Value, v: &Value) -> Result<()> {
    let st = status(plan);
    if st != "active" && !capable(v, FEATURE) {
        return Err(outdated());
    }
    if st == "paused" || st == "scheduled" && !v["schedule"].is_null() {
        return Err(required());
    }
    active(v)
}
pub fn prepare(old: &Value, v: &mut Value, action: &str, today: &str) -> Result<()> {
    if action != "pause" {
        protect(old, v)?;
        let snapshots = [old, &*v];
        if !capable(v, "dispatch-settings-v1")
            && snapshots.iter().any(|x| settings::custom_dispatch(x))
        {
            return Err(err(
                409,
                "dispatch_settings_client_outdated",
                "当前页面不支持自定义派遣时长与飞云派驻，请更新页面后重新保存",
            ));
        }
        if !capable(v, "custom-daily-spends-v1")
            && snapshots.iter().any(|x| {
                contains(x, false)
                    || [&x["preferences"], &x["schedule"]["context"]["preferences"]]
                        .iter()
                        .any(|p| !array(&p["custom_spend_rules"]).is_empty())
            })
        {
            return Err(err(
                409,
                "custom_daily_spends_client_outdated",
                "当前页面不支持持续每日安排，请更新页面后重新保存",
            ));
        }
        if v["schedule"].is_object() {
            strip(&mut v["schedule"], "pause_periods");
            let mut periods = array(&old["schedule"]["pause_periods"]).to_vec();
            if action == "resume"
                && let Some(open) = periods.last_mut()
            {
                if !open.is_object() {
                    return Err(storage());
                }
                if s(&open["from_date"]) < today {
                    open["end_date"] = json!(today)
                } else {
                    periods.pop();
                }
            }
            if !periods.is_empty() {
                v["schedule"]["pause_periods"] = Value::Array(periods);
            }
        }
    }
    strip(v, "client_features");
    if old["preferences"].get("source_periods").is_some()
        && v["preferences"].get("source_periods").is_none()
    {
        return Err(conflict("stamina_sources_client_outdated"));
    }
    if old["schedule"].is_object() {
        if old["timezone"] != v["timezone"] {
            return Err(bad("timezone", "A saved schedule keeps its timezone"));
        }
        if v["schedule"].is_null() {
            return Err(bad(
                "schedule",
                "A fixed schedule cannot be silently cleared",
            ));
        }
        let after: HashMap<_, _> = snapshot::days(&v["schedule"])
            .map(|x| (s(&x["date"]), x))
            .collect();
        for x in snapshot::days(&old["schedule"]) {
            let d = date(s(&x["date"]))?;
            if d < today && after.get(d) != Some(&x) {
                return Err(bad(
                    "schedule.history",
                    "Saved past days must remain unchanged",
                ));
            }
        }
    }
    Ok(())
}
fn truncate(v: &mut Value, boundary: &str) -> Result<()> {
    let keep = |x: &Value| s(&x["date"]) < boundary;
    if let Some(o) = v.get_mut("manual_plans").and_then(Value::as_object_mut) {
        o.retain(|d, _| d.as_str() < boundary);
    }
    let sch = &mut v["schedule"];
    let previous = &sch["result"];
    let kept: Vec<_> = array(&previous["timeline"])
        .iter()
        .filter(|x| keep(x))
        .collect();
    let remaining = kept
        .last()
        .map(|x| &x["end"])
        .unwrap_or(&sch["context"]["initial_state"]);
    let mut result = json!({"status":"paused","eta_days":null,"timeline":kept,"remaining":remaining,"blocked":[]});
    if truth(&previous["awaiting_recalculation"]) {
        result["awaiting_recalculation"] = json!(true)
    }
    sch["result"] = result;
    sch["history"]
        .as_array_mut()
        .ok_or_else(storage)?
        .retain(keep);
    if let Some(o) = sch
        .pointer_mut("/context/plan_baselines")
        .and_then(Value::as_object_mut)
    {
        o.retain(|d, _| d.as_str() < boundary);
    }
    if !sch["pause_periods"].is_array() {
        sch["pause_periods"] = json!([]);
    }
    sch["pause_periods"]
        .as_array_mut()
        .ok_or_else(storage)?
        .push(json!({"from_date":boundary}));
    Ok(())
}
pub struct Transition<'a> {
    pub action: &'a str,
    from: &'static str,
    day: &'a str,
    pub work: i64,
    pub snap: i64,
    draft: Option<Value>,
}
impl<'a> Transition<'a> {
    pub fn parse(b: &'a Value, cat: &Catalog) -> Result<Self> {
        allowed(
            b,
            "action business_date expected_workspace_revision expected_schedule_revision snapshot",
        )?;
        let action = s(&b["action"]);
        let from = match action {
            "start" => "scheduled",
            "pause" => "active",
            "resume" => "paused",
            _ => return Err(bad("action", "Unknown plan action")),
        };
        let day = day(&b["business_date"], "business_date")?;
        let work = revision(b, "expected_workspace_revision")?;
        let snap = revision(b, "expected_schedule_revision")?;
        let draft = if action == "pause" {
            if b.get("snapshot").is_some() {
                return Err(bad("snapshot", "Pause uses the saved schedule"));
            }
            None
        } else {
            if !b["snapshot"].is_object() {
                return Err(bad("snapshot", "Missing schedule snapshot"));
            }
            if revision(&b["snapshot"], "expected_revision")? != snap {
                return Err(conflict(SNAP));
            }
            Some(schedule(b["snapshot"].clone(), cat)?)
        };
        Ok(Self {
            action,
            from,
            day,
            work,
            snap,
            draft,
        })
    }
    pub fn apply(
        &self,
        w: &mut Value,
        id: &str,
        previous: &Value,
        keep: bool,
        today: &str,
    ) -> Result<Value> {
        if self.day != today {
            return Err(conflict("planner_business_date_changed"));
        }
        if w["revision"] != self.work || w["active_plan_id"] != id {
            return Err(conflict(WORK));
        }
        let idx = plan_index(w, id)?;
        let p = &mut w["plans"][idx];
        if status(p) != self.from {
            return Err(conflict(WORK));
        }
        if previous["revision"] != self.snap
            || previous["schedule"].is_object() != (self.action != "start")
        {
            return Err(conflict(SNAP));
        }
        let mut next = if let Some(draft) = &self.draft {
            if draft["schedule"]["baseline_date"] != today {
                return Err(bad(
                    "schedule.baseline_date",
                    "The schedule must start calculating today",
                ));
            }
            active(draft)?;
            strip(p, "status start_date paused_at");
            draft.clone()
        } else {
            let boundary = if keep {
                today
                    .parse::<NaiveDate>()
                    .ok()
                    .and_then(|d| d.succ_opt())
                    .ok_or_else(storage)?
                    .to_string()
            } else {
                today.to_owned()
            };
            p["status"] = json!("paused");
            p["paused_at"] = json!(boundary);
            let mut v = previous.clone();
            strip(&mut v, "account_id plan_id revision updated_at");
            truncate(&mut v, &boundary)?;
            v
        };
        prepare(previous, &mut next, self.action, today)?;
        strip(w, "account_id revision updated_at");
        Ok(next)
    }
}
pub fn remove(w: &mut Value, b: &Value, plan: &str, id: &str) -> Result<Option<i64>> {
    allowed(b, "expected_revision graduate expected_annotation_revision")?;
    let expected = revision(b, "expected_revision")?;
    let graduate = b["graduate"]
        .as_bool()
        .ok_or_else(|| bad("graduate", "graduate must be boolean"))?;
    let annotation = graduate
        .then(|| revision(b, "expected_annotation_revision"))
        .transpose()?;
    if w["revision"] != expected {
        return Err(conflict(WORK));
    }
    let i = plan_index(w, plan)?;
    let p = &mut w["plans"][i];
    p["operator_ids"]
        .as_array_mut()
        .ok_or_else(storage)?
        .retain(|x| x != id);
    if plan == "favorites" {
        let excluded = p["excluded_operator_ids"]
            .as_array_mut()
            .ok_or_else(storage)?;
        if !excluded.iter().any(|x| x == id) {
            excluded.push(json!(id));
        }
    }
    strip(w, "account_id revision updated_at");
    Ok(annotation)
}
