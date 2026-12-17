use super::*;
pub mod tool;
use chrono::{DateTime, Duration};
pub fn changed() -> Error {
    err(409, "run_changed", "刷取计划或批次已变化，请重新读取")
}
pub fn busy() -> Error {
    err(409, "batch_in_progress", "请先确认当前批次的刷取结果")
}
pub fn reserve_changed() -> Error {
    err(409, "reserve_changed", "储备方案已变化，请重新读取")
}
fn check(v: &Value, keys: &str) -> Result<()> {
    if !exact(v, keys) {
        return Err(invalid("请求字段不正确"));
    }
    Ok(())
}
fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .ok_or_else(|| invalid(format!("{k} 须为字符串")))
}
fn n(v: &Value, k: &str, min: i64, max: i64) -> Result<i64> {
    v[k].as_i64()
        .filter(|x| (min..=max).contains(x))
        .ok_or_else(|| invalid(format!("{k} 超出允许的整数范围")))
}
pub fn entries(b: &Value) -> Result<Value> {
    if b.get("connection_id").is_some() {
        check(b, "reserve_plan_id reserve_revision entries connection_id")?;
        text(b, "connection_id")?;
    } else {
        check(b, "reserve_plan_id reserve_revision entries")?;
    }
    text(b, "reserve_plan_id")?;
    if b["reserve_revision"].as_i64().is_none_or(|x| x < 0) {
        return Err(invalid("储备版本无效"));
    }
    let rows = b["entries"]
        .as_array()
        .filter(|a| (1..=48).contains(&a.len()))
        .ok_or_else(|| invalid("计划须包含 1–48 条历练"))?;
    let mut seen = HashSet::new();
    let mut out = vec![];
    for x in rows {
        check(x, "group_id stage_level runs")?;
        let g = text(x, "group_id")?;
        let max = max_stage(g);
        if max == 0 {
            return Err(invalid("不支持的历练类型"));
        }
        let l = n(x, "stage_level", 1, max)?;
        let count = n(x, "runs", 1, 999)?;
        seen.insert((g, l));
        out.push(json!({"group_id":g,"stage_level":l,"planned_runs":count,"completed_runs":0}));
    }
    if seen.len() != out.len() {
        return Err(invalid("同一历练层数不能重复"));
    }
    Ok(Value::Array(out))
}
pub fn resolution(b: &Value, id: &str) -> Result<(String, i64)> {
    check(b, "actual_runs")?;
    let actual = n(b, "actual_runs", 0, 6)?;
    if !uuid(id) {
        return Err(invalid("批次和计划 ID 须为 UUID"));
    }
    Ok((id.to_ascii_lowercase(), actual))
}
pub fn outcome(actual: i64) -> &'static str {
    if actual == 0 {
        "not_started"
    } else {
        "completed"
    }
}
pub fn resolve(
    run: &mut Value,
    receipt: &Value,
    id: &str,
    actual: i64,
    now: DateTime<Utc>,
) -> Result<bool> {
    if !run["run_id"].is_string()
        || !receipt.is_object()
        || !receipt["run_id"].is_null() && receipt["run_id"] != run["run_id"]
    {
        return Err(changed());
    }
    if !receipt["result"].is_null() {
        return if receipt["result"] == outcome(actual) && receipt["actual_runs"] == actual {
            Ok(false)
        } else {
            Err(changed())
        };
    }
    let batch = &run["open_batch"];
    if batch["execution_id"] != id {
        return Err(changed());
    }
    let claimed = s(&batch["claimed_at"])
        .parse::<DateTime<Utc>>()
        .map_err(|_| storage())?;
    if batch["status"] != "uncertain"
        && now.signed_duration_since(claimed) < Duration::seconds(1800)
    {
        return Err(busy());
    }
    if actual > batch["runs"].as_i64().ok_or_else(storage)? {
        return Err(invalid("实际完成次数不能超过领取次数"));
    }
    settle(run, id, actual, now, true)?;
    Ok(true)
}
fn settle(run: &mut Value, id: &str, actual: i64, now: DateTime<Utc>, manual: bool) -> Result<()> {
    let batch = &run["open_batch"];
    let mut entries = run["entries"].clone();
    let entry = entries
        .as_array_mut()
        .ok_or_else(storage)?
        .iter_mut()
        .find(|x| x["group_id"] == batch["group_id"] && x["stage_level"] == batch["stage_level"])
        .ok_or_else(changed)?;
    let n = entry["completed_runs"]
        .as_i64()
        .unwrap_or(0)
        .checked_add(actual)
        .ok_or_else(storage)?;
    if n > entry["planned_runs"].as_i64().ok_or_else(storage)? {
        return Err(changed());
    }
    entry["completed_runs"] = json!(n);
    let done = array(&entries)
        .iter()
        .all(|x| x["planned_runs"] == x["completed_runs"]);
    run["status"] = json!(if done {
        "completed"
    } else if manual {
        "cancelled"
    } else {
        "active"
    });
    run["entries"] = entries;
    run["updated_at"] = json!(now);
    run["last_execution_id"] = json!(id);
    strip(run, "open_batch");
    Ok(())
}
pub fn visible(v: &Value, limited: bool) -> Value {
    if v.is_null() {
        return Value::Null;
    }
    let mut run = if limited {
        fields(v, "status")
    } else {
        fields(
            v,
            "run_id status reserve_plan_id plan_name created_at updated_at entries",
        )
    };
    if !limited {
        run["entries"] = Value::Array(
            array(&v["entries"])
                .iter()
                .map(|x| fields(x, "group_id stage_level planned_runs completed_runs"))
                .collect(),
        );
    }
    let batch = &v["open_batch"];
    run["open_batch"] = if batch.is_null() {
        Value::Null
    } else {
        fields(
            batch,
            if limited {
                "execution_id status claimed_at group_id stage_level runs"
            } else {
                "execution_id instance_id group_id stage_level runs status claimed_at"
            },
        )
    };
    run
}
// The preset never adds training. Both the stored scope and its grant ceiling must allow it.
pub fn grant(token: &Value) -> Option<i64> {
    let contains = |k: &str| array(&token[k]).iter().any(|x| x == 20006);
    if !contains("scope") {
        return None;
    }
    if token["authorization_version"].is_null()
        && token["granted_scopes"].is_null()
        && token["grant_evidence"].is_null()
    {
        return Some(0);
    }
    token["authorization_version"].as_i64().filter(|v| {
        *v > 0
            && matches!(
                s(&token["grant_evidence"]),
                "confirmed-v1" | "legacy-sync-v1"
            )
            && contains("granted_scopes")
    })
}
