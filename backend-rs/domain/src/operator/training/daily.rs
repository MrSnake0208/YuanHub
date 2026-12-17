use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Task {
    id: String,
    group_id: String,
    stage_level: i32,
    count: i32,
    #[serde(default = "cost")]
    cost_per: i32,
    #[serde(default)]
    completed_count: i32,
}
fn cost() -> i32 {
    20
}
fn stage_cost() -> i32 {
    10
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Stage {
    count: i32,
    #[serde(default)]
    completed_count: i32,
    #[serde(default = "stage_cost")]
    cost_per: i32,
}
fn adopted() -> bool {
    true
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tasks {
    pub version: i64,
    tasks: Vec<Task>,
    #[serde(default)]
    reserve_tasks: Vec<Task>,
    #[serde(default = "adopted")]
    schedule_adopted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    stage624: Option<Stage>,
}
#[derive(Serialize)]
pub struct Source {
    status: &'static str,
    revision: i64,
    items: Vec<Task>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stage624: Option<Stage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_date: Option<String>,
}
fn number(x: &Value) -> Option<f64> {
    x.as_f64().or_else(|| x.as_str()?.parse().ok())
}
fn task(group: &str, level: i32, count: i32) -> Task {
    Task {
        id: format!("{group}-{level}"),
        group_id: group.into(),
        stage_level: level,
        count,
        cost_per: 20,
        completed_count: 0,
    }
}
fn planned(spends: &Value) -> Option<(Vec<Task>, Option<Stage>)> {
    let mut items = BTreeMap::new();
    let mut stage = 0_i32;
    for x in spends.as_array()? {
        if x["kind"] == "stage624" || x["id"] == "stage624" {
            let n = i32::try_from(x["value"].as_i64()?).ok()?;
            if n < 0 {
                return None;
            }
            stage = stage.checked_add(n)?;
        } else if x["kind"] == "training" {
            let n = number(&x["value"])?;
            if n == 0. {
                continue;
            }
            let group = s(&x["group_id"]);
            let level = number(&x["stage_level"])?;
            if n.fract() != 0.
                || !(1.0..=6.).contains(&n)
                || level.fract() != 0.
                || !(1.0..=max_stage(group) as f64).contains(&level)
                || number(&x["cost_per"]) != Some(20.)
            {
                return None;
            }
            let t = task(group, level as i32, 0);
            let entry = items.entry(t.id.clone()).or_insert(t);
            entry.count += n as i32;
            if entry.count > 6 {
                return None;
            }
        }
    }
    let items: Vec<_> = items.into_values().collect();
    if exceeds(&items, &[]) {
        return None;
    }
    Some((
        items,
        (stage > 0).then_some(Stage {
            count: stage,
            completed_count: 0,
            cost_per: 10,
        }),
    ))
}
pub fn source(v: &Value, d: &str, p: &Value) -> Result<Source> {
    let revision = v["revision"].as_i64().ok_or_else(storage)?;
    let empty = |status| {
        Ok(Source {
            status,
            revision,
            items: vec![],
            stage624: None,
            start_date: None,
        })
    };
    if status(p) == "scheduled" {
        return Ok(Source {
            start_date: p["start_date"].as_str().map(str::to_owned),
            ..empty("not_started")?
        });
    }
    if status(p) == "paused" && d >= s(&p["paused_at"]) {
        return empty("plan_paused");
    }
    if v["schema_version"] != 1 || v["rules_version"] != 13 {
        return empty("unsupported");
    }
    let sch = &v["schedule"];
    if !sch.is_object() {
        return empty("no_schedule");
    }
    let ctx = &sch["context"];
    if s(&ctx["display_start_date"]) > d {
        return empty("no_day");
    }
    let Some(day) = snapshot::days(sch).find(|x| x["date"] == d) else {
        return empty("no_day");
    };
    if truth(&day["paused"]) || !array(&day["errors"]).is_empty() {
        return empty("invalid");
    }
    if ctx["plan_baselines"]
        .get(d)
        .is_some_and(|x| x != &day["planned"])
        || truth(&sch["result"]["awaiting_recalculation"])
    {
        return empty("needs_recalculation");
    }
    let Some((items, stage624)) = planned(&day["planned"]["spends"]) else {
        return empty("invalid");
    };
    Ok(Source {
        status: "ready",
        revision,
        items,
        stage624,
        start_date: None,
    })
}
fn merge(planned: &[Task], old: &[Task]) -> Vec<Task> {
    let mut result = planned.to_vec();
    for prev in old.iter().filter(|x| x.completed_count > 0) {
        if let Some(t) = result.iter_mut().find(|x| x.id == prev.id) {
            t.completed_count = prev.completed_count
        } else {
            result.push(Task {
                count: 0,
                ..prev.clone()
            })
        }
    }
    result.sort_by(|a, b| a.id.cmp(&b.id));
    result
}
fn totals<'a>(a: &'a [Task], b: &'a [Task]) -> HashMap<&'a str, i64> {
    let mut map = HashMap::new();
    for t in a.iter().chain(b) {
        *map.entry(t.group_id.as_str()).or_default() += i64::from(t.count.max(t.completed_count));
    }
    map
}
fn exceeds(a: &[Task], b: &[Task]) -> bool {
    totals(a, b).values().any(|n| *n > 6)
}
pub fn conflict_task(msg: &str) -> Error {
    err(409, "training_tasks_conflict", msg)
}
pub fn stale() -> Error {
    conflict_task("待办已在其他设备更新，请读取最新状态后重试")
}
fn version(b: &Value, k: &str) -> Result<i64> {
    b[k].as_i64()
        .filter(|x| (0..9007199254740991).contains(x))
        .ok_or_else(|| invalid(format!("{k} 不正确")))
}
fn check(b: &Value, keys: &str) -> Result<()> {
    if !exact(b, keys) {
        return Err(invalid("请求字段不正确"));
    }
    Ok(())
}
fn reserve_items(items: &Value) -> Result<Vec<Task>> {
    let mut out = vec![];
    for x in items
        .as_array()
        .filter(|a| a.len() <= 44)
        .ok_or_else(|| invalid("历练项目列表不正确"))?
    {
        check(x, "group_id stage_level count")?;
        let g = x["group_id"]
            .as_str()
            .ok_or_else(|| invalid("历练分组不正确"))?;
        let bad = || invalid("历练层数或次数不正确");
        let level = x["stage_level"]
            .as_i64()
            .filter(|n| (1..=max_stage(g)).contains(n))
            .ok_or_else(bad)?;
        let n = x["count"]
            .as_i64()
            .filter(|n| (1..=6).contains(n))
            .ok_or_else(bad)?;
        out.push(task(g, level as i32, n as i32));
    }
    if out.iter().map(|x| &x.id).collect::<HashSet<_>>().len() != out.len() {
        return Err(invalid("历练项目不可重复"));
    }
    Ok(out)
}
pub enum Change {
    Read,
    Adopt(i64, i64),
    Supplement(i64, Vec<Task>),
    Complete(i64, bool, Value),
    Open(i64, i64, bool),
}
impl Change {
    pub fn parse(action: Action, b: &Value, d: &str, today: &str) -> Result<Self> {
        let expected = || version(b, "expected_version");
        let result = match action {
            Action::Daily => Self::Read,
            Action::Adopt => {
                check(b, "expected_version expected_schedule_revision")?;
                Self::Adopt(expected()?, version(b, "expected_schedule_revision")?)
            }
            Action::Supplement => {
                check(b, "expected_version items")?;
                Self::Supplement(expected()?, reserve_items(&b["items"])?)
            }
            Action::OpenCompletion => {
                check(
                    b,
                    "date expected_version expected_schedule_revision completed",
                )?;
                if !b["date"].is_string() {
                    return Err(invalid("date 不正确"));
                }
                Self::Open(
                    expected()?,
                    version(b, "expected_schedule_revision")?,
                    b["completed"]
                        .as_bool()
                        .ok_or_else(|| invalid("completed 必须为布尔值"))?,
                )
            }
            Action::Complete => {
                let reserve = b.get("source").is_some();
                let count = b.get("completed_count").is_some();
                let key = if count {
                    "completed_count"
                } else {
                    "completed"
                };
                check(
                    b,
                    &format!(
                        "expected_version {key} {}",
                        if reserve { "source" } else { "" }
                    ),
                )?;
                if reserve && b["source"] != "reserve" {
                    return Err(invalid("source 不正确"));
                }
                let exp = expected()?;
                if !count && !b[key].is_boolean() {
                    return Err(invalid("completed 必须为布尔值"));
                }
                if count && !b[key].is_i64() && !b[key].is_u64() {
                    return Err(invalid("completed_count 必须为整数"));
                }
                Self::Complete(exp, reserve, b[key].clone())
            }
            _ => return Err(storage()),
        };
        if !date_ok(d) {
            return Err(invalid("日期不正确"));
        }
        if action.writes() && d != today {
            return Err(conflict_task("已跨过北京时间 05:00，请刷新今日待办"));
        }
        Ok(result)
    }
}
impl Tasks {
    pub fn keep(&self) -> bool {
        self.schedule_adopted
            || !self.reserve_tasks.is_empty()
            || self.tasks.iter().any(|x| x.completed_count > 0)
            || self
                .stage624
                .as_ref()
                .is_some_and(|t| t.completed_count > 0)
    }
    pub fn change(&mut self, change: Change, src: &Source, id: &str) -> Result<bool> {
        let inactive = matches!(src.status, "not_started" | "plan_paused");
        match change {
            Change::Read => return Ok(false),
            Change::Adopt(expected, rev) => {
                if src.revision != rev {
                    return Err(conflict_task("日程已变化，请读取最新方案后重试"));
                }
                if inactive {
                    return Err(invalid("清单尚未开始或已暂停，无法加入待办"));
                }
                if src.status != "ready" {
                    return Err(invalid("当前日程不可加入待办，请先在养成页更新日程"));
                }
                let next = merge(&src.items, &self.tasks);
                let stage = Stage {
                    count: src.stage624.as_ref().map_or(0, |t| t.count),
                    completed_count: self.stage624.as_ref().map_or(0, |t| t.completed_count),
                    cost_per: 10,
                };
                let stage = (stage.count > 0 || stage.completed_count > 0).then_some(stage);
                if exceeds(&next, &self.reserve_tasks) {
                    return Err(invalid(
                        "新方案加上已完成或储备补足次数超过同类历练每日 6 次",
                    ));
                }
                if self.schedule_adopted && self.tasks == next && self.stage624 == stage {
                    return Ok(false);
                }
                if self.version != expected {
                    return Err(stale());
                }
                if !self.schedule_adopted && next.is_empty() && stage.is_none() {
                    return Err(invalid("今日没有可加入的刷取安排"));
                }
                self.schedule_adopted = true;
                self.tasks = next;
                self.stage624 = stage;
            }
            Change::Supplement(expected, items) => {
                if inactive {
                    return Err(invalid("当前清单不可加入储备补足"));
                }
                if expected != self.version {
                    return Err(stale());
                }
                let next = merge(&items, &self.reserve_tasks);
                if next == self.reserve_tasks {
                    return Ok(false);
                }
                let projected = merge(&src.items, &self.tasks);
                let old = totals(&projected, &self.reserve_tasks);
                if exceeds(&self.tasks, &next)
                    || src.status == "ready"
                        && totals(&projected, &next)
                            .into_iter()
                            .any(|(g, n)| n > 6 && n > *old.get(g).unwrap_or(&0))
                {
                    return Err(invalid("日程和储备补足合计同类历练每日最多 6 次"));
                }
                self.reserve_tasks = next;
            }
            Change::Open(expected, rev, completed) => {
                if expected != 0 {
                    return self.change(
                        Change::Complete(expected, false, json!(completed)),
                        src,
                        id,
                    );
                }
                if self.schedule_adopted {
                    return Err(stale());
                }
                match src.status {
                    "ready" => (),
                    "needs_recalculation" | "daily_limit" => {
                        return Err(conflict_task("今日规划已变化，请刷新后核对"));
                    }
                    "not_started" | "plan_paused" => {
                        return Err(invalid("清单尚未开始或已暂停，无法加入待办"));
                    }
                    _ => return Err(invalid("今天没有可完成的刷取安排")),
                }
                if src.revision != rev {
                    return Err(conflict_task("日程已变化，请刷新后重试"));
                }
                let mut next = self.clone();
                next.tasks = src.items.clone();
                next.stage624 = src.stage624.clone();
                next.schedule_adopted = true;
                next.version = 1;
                next.change(Change::Complete(1, false, json!(completed)), src, id)?;
                if exceeds(&next.tasks, &next.reserve_tasks) {
                    return Err(conflict_task("同类历练每日最多 6 次，请先调整规划"));
                }
                next.version = self.version.checked_add(1).ok_or_else(storage)?;
                *self = next;
                return Ok(true);
            }
            Change::Complete(expected, reserve, value) => {
                if self.version == 0 {
                    return Err(conflict_task("请先加入今日待办"));
                }
                if expected != self.version {
                    return Err(stale());
                }
                let progress = |limit: i32| match value.as_bool() {
                    Some(true) => Ok(limit),
                    Some(false) => Ok(0),
                    None => value
                        .as_i64()
                        .filter(|n| (0..=i64::from(limit)).contains(n))
                        .map(|n| n as i32)
                        .ok_or_else(|| {
                            invalid(format!("completed_count 必须在 0 到 {limit} 之间"))
                        }),
                };
                if !reserve && id == "stage624" {
                    let t = self
                        .stage624
                        .as_mut()
                        .ok_or_else(|| invalid("6-24 待办不存在"))?;
                    let n = progress(t.count.max(t.completed_count))?;
                    if t.completed_count == n {
                        return Ok(false);
                    }
                    t.completed_count = n;
                    if t.count == 0 && n == 0 {
                        self.stage624 = None
                    }
                } else {
                    let items = if reserve {
                        &mut self.reserve_tasks
                    } else {
                        &mut self.tasks
                    };
                    let t = items
                        .iter_mut()
                        .find(|x| x.id == id)
                        .ok_or_else(|| invalid("历练待办不存在"))?;
                    let n = progress(t.count.max(t.completed_count))?;
                    if n == t.completed_count {
                        return Ok(false);
                    }
                    t.completed_count = n;
                    items.retain(|x| x.count > 0 || x.completed_count > 0);
                }
                if !reserve {
                    self.schedule_adopted = true
                }
            }
        }
        self.version += 1;
        Ok(true)
    }
    pub fn response(&self, a: &str, p: &str, d: &str, mut src: Source) -> Value {
        let mut goals: Vec<_> = self
            .tasks
            .iter()
            .filter(|x| x.count > 0)
            .map(|x| Task {
                completed_count: 0,
                ..x.clone()
            })
            .collect();
        goals.sort_by(|a, b| a.id.cmp(&b.id));
        let needs = self.schedule_adopted
            && src.status == "ready"
            && (goals != src.items
                || self.stage624.as_ref().map_or(0, |x| x.count)
                    != src.stage624.as_ref().map_or(0, |x| x.count));
        if src.status == "ready" && exceeds(&merge(&src.items, &self.tasks), &self.reserve_tasks) {
            src.status = "daily_limit";
        }
        let mut out = json!({"account_id":a,"plan_id":p,"date":d,"version":self.version,"source":src,"tasks":self.tasks,"needs_update":needs,"reserve_tasks":self.reserve_tasks,"schedule_adopted":self.schedule_adopted});
        if let Some(t) = &self.stage624 {
            out["stage624"] = json!(t);
        }
        out
    }
}

pub fn open_response(account: &str, day: &str, plan: &Value, d: &Value) -> Value {
    let tasks = |values: &Value| {
        array(values).iter().map(|v|{
        let name=match s(&v["group_id"]){"fh"=>Some("风火"),"ds"=>Some("地水"),"yy"=>Some("阴阳"),"experience"=>Some("经验"),_=>None};
        json!({"id":v["id"],"group_id":v["group_id"],"group_name":name,"stage_level":v["stage_level"],"count":v["count"],"completed_count":v["completed_count"],"cost_per":v["cost_per"]})
    }).collect::<Vec<_>>()
    };
    let src = &d["source"];
    let ready = src["status"] == "ready";
    let mut out = json!({"account_id":account,"plan_id":plan["id"],"plan_name":plan["name"],"date":day,"version":if d["schedule_adopted"]==true{d["version"].as_i64().unwrap_or(0)}else{0},"needs_update":d["needs_update"]==true,"source_status":src["status"].as_str().unwrap_or("no_schedule"),"tasks":tasks(&d["tasks"]),"schedule_revision":src["revision"].as_i64().unwrap_or(0),"planned_tasks":if ready{tasks(&src["items"])}else{vec![]}});
    if !d["stage624"].is_null() {
        out["stage624"] = d["stage624"].clone()
    }
    if ready && !src["stage624"].is_null() {
        out["planned_stage624"] = src["stage624"].clone()
    }
    out
}
