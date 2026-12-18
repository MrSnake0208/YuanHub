use super::*;
use crate::operator::panel::{
    SLOTS,
    rules::{restriction, wearable},
};
use std::collections::VecDeque;
pub fn conflict() -> Error {
    err(
        409,
        "star_loadout_revision_conflict",
        "Star loadout changed during star state mutation",
    )
}
pub fn changed() -> Error {
    err(
        409,
        "star_loadout_revision_conflict",
        "Star loadout changed; reload before saving",
    )
}
pub fn generation() -> Error {
    err(
        409,
        "star_generation_changed",
        "Star generation changed; reload before saving loadout",
    )
}
fn kind(k: &str) -> &'static str {
    if k.starts_with("main") {
        "main"
    } else {
        "support"
    }
}
pub fn rows(v: &Value) -> Vec<Value> {
    array(&v["loadouts"]).iter().map(|r|json!({"operator_id":r["operator_id"],"slots":fields(&r["slots"],"main1 main2 main3 support1 support2 support3")})).collect()
}
pub fn response(a: &str, v: &Value) -> Value {
    let mut map = json!({});
    for r in rows(v) {
        map[s(&r["operator_id"])] = r["slots"].clone()
    }
    json!({"account_id":a,"revision":v["revision"].as_i64().unwrap_or(0),"loadouts":map,"updated_at":v["updated_at"],"generation":v["generation"].as_i64().unwrap_or(0)})
}
pub fn normalize(b: &Value) -> Result<Vec<Value>> {
    let bad = |m: &str| err(422, "star_loadout_invalid_snapshot", m);
    let schema = || bad("Request body does not match the inventory schema");
    if !only(b, "expected_revision expected_generation loadouts") {
        return Err(schema());
    }
    if b["expected_revision"].as_i64().ok_or_else(schema)? < 0 {
        return Err(bad("expected_revision 不能小于 0"));
    }
    let map = b["loadouts"].as_object().ok_or_else(schema)?;
    if map.len() > 500 {
        return Err(bad("loadouts 数量不能超过 500"));
    }
    let mut out = vec![];
    for (id, slots) in map {
        if !id_ok(id) {
            return Err(bad("operator_id 格式无效"));
        }
        if slots.as_object().is_none_or(|m| m.len() != 6)
            || SLOTS.iter().any(|k| slots.get(k).is_none())
        {
            return Err(bad("每个 operator 必须恰好提供六个合法槽位"));
        }
        if SLOTS
            .iter()
            .any(|k| !slots[*k].is_null() && !id_ok(s(&slots[*k])))
        {
            return Err(bad("instance_id 格式无效"));
        }
        out.push(json!({"operator_id":id,"slots":fields(slots,"main1 main2 main3 support1 support2 support3")}));
    }
    out.sort_by(|a, b| s(&a["operator_id"]).cmp(s(&b["operator_id"])));
    if b["expected_generation"].as_i64().ok_or_else(schema)? < 0 {
        return Err(bad("expected_generation 不能为空且不能小于 0"));
    }
    Ok(out)
}
fn assignment(op: &Value, k: &str, e: &Value) -> Value {
    json!({"operator_id":op,"slot":k,"instance_id":e["instance_id"],"star_name":e["name"]})
}
fn assignments(rows: &[Value], state: &Value) -> Vec<Value> {
    let entries = by_id(array(&state["inventory"]));
    let mut out = vec![];
    for r in rows {
        for k in SLOTS {
            if let Some(e) = entries.get(s(&r["slots"][k])) {
                out.push(assignment(&r["operator_id"], k, e))
            }
        }
    }
    out
}
pub fn validate(
    rows: &[Value],
    state: &Value,
    present: &HashSet<String>,
    old: &Value,
) -> Result<Vec<Value>> {
    let bad = |c: &str, m: &str| err(422, c, m);
    if rows.iter().any(|r| !present.contains(s(&r["operator_id"]))) {
        return Err(bad(
            "star_loadout_invalid_operator",
            "operator_id does not exist in the current account",
        ));
    }
    let entries = by_id(array(&state["inventory"]));
    let mut occupied = HashSet::new();
    let mut changes = vec![];
    for r in rows {
        let prior = array(&old["loadouts"])
            .iter()
            .rev()
            .find(|v| v["operator_id"] == r["operator_id"]);
        for k in SLOTS {
            let Some(id) = r["slots"][k].as_str() else {
                continue;
            };
            if entries.is_empty() {
                return Err(bad(
                    "star_loadout_inventory_required",
                    "A current star inventory is required before assigning stars",
                ));
            }
            let e = entries.get(id).ok_or_else(|| {
                bad(
                    "star_loadout_invalid_reference",
                    "Assigned instance_id does not exist in the current star inventory",
                )
            })?;
            if e["kind"] != kind(k) {
                return Err(bad(
                    "star_loadout_slot_kind_mismatch",
                    "Star kind does not match the target slot",
                ));
            }
            if !occupied.insert(id) {
                return Err(bad(
                    "star_loadout_instance_occupied",
                    "A star instance can be assigned only once per account",
                ));
            }
            if prior.is_none_or(|v| v["slots"][k] != id) {
                changes.push(assignment(&r["operator_id"], k, e))
            }
        }
    }
    Ok(changes)
}
pub fn eligibility(a: &Value, profile: &Value) -> Result<()> {
    let star = s(&a["star_name"]);
    let Some(rule) = restriction(star)? else {
        return Ok(());
    };
    if wearable(star, profile) {
        return Ok(());
    }
    let sub = !array(&rule["subProf"]).is_empty();
    let known = array(&profile[if sub { "sub_prof" } else { "prof" }])
        .iter()
        .any(|v| !matches!(s(v).trim(), "" | "未知"));
    let mut reason = s(&rule["reason"]).to_owned();
    if !known {
        reason = format!("缺少{}资料，{reason}", if sub { "从属" } else { "属性" })
    }
    let slot = s(&a["slot"]);
    let label = if slot.starts_with("main") {
        "主星"
    } else {
        "辅星"
    };
    let name = profile["name"].as_str().unwrap_or(s(&a["operator_id"]));
    let mut e = err(
        422,
        "star_loadout_operator_restriction",
        format!(
            "{name}的{label}{}「{star}」：{reason}",
            slot.chars().last().unwrap_or_default()
        ),
    );
    e.1["entry_id"] = a["operator_id"].clone();
    e.1["details"] = json!({"slot":slot,"star_name":star,"reason":reason});
    Err(e)
}
pub fn restricted(a: &Value) -> bool {
    matches!(restriction(s(&a["star_name"])), Ok(Some(_)) | Err(_))
}
pub fn renamed(rows: &[Value], old: &Value, next: &Value) -> Vec<Value> {
    let before = by_id(array(&old["inventory"]));
    assignments(rows, next)
        .into_iter()
        .filter(|x| {
            before
                .get(s(&x["instance_id"]))
                .is_none_or(|v| v["name"] != x["star_name"])
        })
        .collect()
}
pub fn patch(
    old: &Value,
    next: &Value,
    wear: &Value,
    restores: &[Value],
) -> Result<(Vec<Value>, Vec<Value>)> {
    let before = by_id(array(&old["inventory"]));
    let after = by_id(array(&next["inventory"]));
    let undo =
        if wear["generation"].as_i64().unwrap_or(0) == old["generation"].as_i64().unwrap_or(0) {
            array(&wear["removed_for_undo"])
        } else {
            &[]
        };
    let mut check = renamed(array(&wear["loadouts"]), old, next);
    for r in restores {
        let id = s(&r["instance_id"]);
        if before.contains_key(id) {
            return Err(conflict());
        }
        if let Some(e) = after.get(id) {
            let a = assignment(&r["operator_id"], s(&r["slot"]), e);
            if !undo.contains(&a) {
                check.push(a)
            }
        }
    }
    let mut removed: Vec<_> = assignments(array(&wear["loadouts"]), old)
        .into_iter()
        .filter(|x| restricted(x) && !after.contains_key(s(&x["instance_id"])))
        .collect();
    if removed.is_empty() {
        removed.extend(
            undo.iter()
                .filter(|x| !after.contains_key(s(&x["instance_id"])))
                .cloned(),
        )
    }
    Ok((check, removed))
}
pub fn count(rows: &[Value]) -> (usize, usize) {
    let slots = rows
        .iter()
        .map(|r| SLOTS.iter().filter(|k| !r["slots"][**k].is_null()).count());
    (slots.clone().filter(|n| *n > 0).count(), slots.sum())
}
pub fn filter(
    source: &[Value],
    state: &Value,
    present: &HashSet<String>,
    restore: &[Value],
    historical: bool,
) -> Result<(Vec<Value>, Value)> {
    let entries = by_id(array(&state["inventory"]));
    let restores: HashMap<_, _> = restore
        .iter()
        .map(|r| ((s(&r["operator_id"]), s(&r["slot"])), s(&r["instance_id"])))
        .collect();
    let mut occupied = HashSet::new();
    let mut missing = vec![];
    let (mut skipped, mut invalid_slots, mut restored) = (0, 0, 0);
    let mut clean = vec![];
    for r in source {
        let op = s(&r["operator_id"]);
        if !present.contains(op) {
            missing.push(op);
            skipped += count(std::slice::from_ref(r)).1;
            continue;
        }
        let mut slots = json!({});
        for k in SLOTS {
            let target = restores.get(&(op, k)).copied();
            let prior = r["slots"][k].as_str();
            if target.is_some() && prior.is_some() {
                return Err(conflict());
            }
            slots[k] = Value::Null;
            let Some(id) = prior.or(target) else { continue };
            if entries.get(id).is_some_and(|v| v["kind"] == kind(k)) && occupied.insert(id) {
                slots[k] = json!(id);
                restored += usize::from(target.is_some())
            } else if target.is_some() {
                return Err(invalid("invalid restored slot"));
            } else {
                invalid_slots += 1
            }
        }
        clean.push(json!({"operator_id":op,"slots":slots}))
    }
    if restored != restore.len() {
        return Err(conflict());
    }
    let (ops, slots) = count(&clean);
    Ok((
        clean,
        json!({"restored_operators":ops,"restored_slots":slots,"skipped_operators":missing.len(),"skipped_slots":skipped,"skipped_operator_ids":missing,"skipped_invalid_slots":invalid_slots,"historical_loadout_available":historical}),
    ))
}
pub fn ocr(
    wear: &Value,
    old: &Value,
    next: &Value,
    submitted: &[Value],
    present: &HashSet<String>,
) -> Result<(Vec<Value>, HashMap<String, i64>)> {
    let mut source = rows(wear);
    source.sort_by(|a, b| s(&a["operator_id"]).cmp(s(&b["operator_id"])));
    let (mut clean, _) = filter(&source, old, present, &[], false)?;
    let previous = by_id(array(&old["inventory"]));
    let normalized = by_id(array(&next["inventory"]));
    fn key(e: &Value) -> (&str, &str, &str, i64) {
        (
            s(&e["kind"]),
            s(&e["name"]).trim(),
            s(&e["quality"]),
            e["level"].as_i64().unwrap_or(0),
        )
    }
    let mut available = HashMap::new();
    let mut worn = HashMap::new();
    for r in submitted {
        let id = s(&r["instance_id"]);
        let e = normalized.get(id).ok_or_else(storage)?;
        available
            .entry(key(e))
            .or_insert_with(VecDeque::new)
            .push_back(id)
    }
    for r in &mut clean {
        for k in SLOTS {
            let Some(e) = previous.get(s(&r["slots"][k])) else {
                continue;
            };
            let id = available.get_mut(&key(e)).and_then(VecDeque::pop_front);
            if let (Some(id), Some(n)) = (id, recorded(e)) {
                worn.insert(id.to_owned(), n);
            }
            r["slots"][k] = json!(id);
        }
    }
    clean.retain(|r| SLOTS.iter().any(|k| !r["slots"][*k].is_null()));
    Ok((clean, worn))
}
pub fn presets(b: &Value) -> Result<Value> {
    let bad = |m: &str| err(422, "star_loadout_preset_invalid_snapshot", m);
    let schema = || bad("Request body does not match the inventory schema");
    if !only(b, "expected_revision main_presets support_presets") {
        return Err(schema());
    }
    if b["expected_revision"].as_i64().ok_or_else(schema)? < 0 {
        return Err(bad("expected_revision 不能小于 0"));
    }
    let mut out = json!({});
    let mut size = 0;
    for label in ["main_presets", "support_presets"] {
        let rows = b[label].as_array().ok_or_else(schema)?;
        if rows.len() > 20 {
            return Err(bad(&format!("{label} 数量不能超过 20")));
        }
        let mut ids = HashSet::new();
        let mut list = vec![];
        for r in rows {
            if !only(r, "id name star_names") {
                return Err(schema());
            }
            let id = s(&r["id"]).trim();
            let name = s(&r["name"]).trim();
            if id.is_empty() {
                return Err(bad("preset id 不能为空"));
            }
            if len(s(&r["id"])) > 128 {
                return Err(bad("preset id 长度不能超过 128"));
            }
            if !ids.insert(id) {
                return Err(bad(&format!("{label} 内 preset id 不能重复")));
            }
            if name.is_empty() {
                return Err(bad("preset name 不能为空"));
            }
            if len(s(&r["name"])) > 64 {
                return Err(bad("preset name 长度不能超过 64"));
            }
            let names: Vec<_> = r["star_names"]
                .as_array()
                .ok_or_else(schema)?
                .iter()
                .map(|v| s(v).trim())
                .collect();
            if !(1..=3).contains(&names.len()) {
                return Err(bad("star_names 数量必须为 1 到 3"));
            }
            if names.contains(&"") {
                return Err(bad("star_names 不能包含空名称"));
            }
            if names.iter().any(|x| len(x) > 32) {
                return Err(bad("star name 长度不能超过 32"));
            }
            if names.iter().collect::<HashSet<_>>().len() != names.len() {
                return Err(bad("同一 preset 内 star_names 不能重复"));
            }
            size += len(id) + len(name) + names.iter().map(|n| len(n)).sum::<usize>();
            list.push(json!({"id":id,"name":name,"star_names":names}))
        }
        out[label] = json!(list)
    }
    if size > 16384 {
        return Err(bad("preset payload 过大"));
    }
    Ok(out)
}
