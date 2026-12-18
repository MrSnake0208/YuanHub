//! Star snapshots use stable instance IDs inside a generation. Plans and wear are separate facts.
pub use crate::catalogs::{Error, Result, err, fields, journal::array, len, s, storage};
use crate::operator::{
    exchange::scan::inherit_breakthroughs,
    projection::{stone_name, valid_stone},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
pub mod completion;
pub mod operations;
pub mod sync;
pub mod wear;
pub fn invalid(msg: &str) -> Error {
    err(422, "star_state_invalid_snapshot", msg)
}
pub fn id_ok(id: &str) -> bool {
    id.len() <= 128
        && id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
}
fn only(v: &Value, keys: &str) -> bool {
    v.as_object()
        .is_some_and(|m| m.keys().all(|k| keys.split_whitespace().any(|n| n == k)))
}
fn int(v: &Value) -> Option<i32> {
    v.as_i64().and_then(|n| n.try_into().ok())
}
pub fn number(v: &Value, k: &str) -> Result<i64> {
    v[k].as_i64().ok_or_else(storage)
}
pub fn version(v: &Value, k: &str) -> Result<i64> {
    v[k].as_i64()
        .filter(|n| *n >= 0)
        .ok_or_else(|| invalid(&format!("{k} must be nonnegative")))
}
pub fn maximum(q: &str) -> i64 {
    match q {
        "white" => 30,
        "green" => 40,
        "blue" => 50,
        "orange" | "purple" => 60,
        _ => 0,
    }
}
fn allowed(level: i64, q: &str) -> Option<(i64, i64)> {
    let cap = maximum(q);
    (1..=cap)
        .contains(&level)
        .then(|| ((level - 1) / 10, (level / 10).min(cap / 10 - 1)))
}
pub fn recorded(e: &Value) -> Option<i64> {
    let (a, b) = allowed(e["level"].as_i64()?, s(&e["quality"]))?;
    e["breakthrough_stage"]
        .as_i64()
        .filter(|n| (a..=b).contains(n))
}
pub fn active(state: &Value) -> Vec<Value> {
    let stars = by_id(array(&state["inventory"]));
    array(&state["plan_targets"])
        .iter()
        .filter_map(|t| {
            let id = s(&t["instance_id"]);
            let entry = stars.get(id)?;
            let level = t["target_level"]
                .as_i64()?
                .min(maximum(s(&entry["quality"])));
            (level > entry["level"].as_i64()?)
                .then(|| json!({"instance_id":id,"target_level":level}))
        })
        .collect()
}
fn by_id(entries: &[Value]) -> HashMap<&str, &Value> {
    entries.iter().map(|e| (s(&e["instance_id"]), e)).collect()
}
pub fn snapshot(v: &Value) -> Value {
    json!({"inventory":array(&v["inventory"]).iter().map(|e|fields(e,"instance_id kind name quality level breakthrough_stage")).collect::<Vec<_>>(),
      "plan_targets":array(&v["plan_targets"]),"experience":fields(&v["experience"],"orange purple white"),"bag":fields(&v["bag"],"current_count capacity")})
}
pub fn current(a: &str, v: &Value) -> Value {
    let mut data = snapshot(v);
    for e in data["inventory"].as_array_mut().into_iter().flatten() {
        e["breakthrough_stage"] = json!(recorded(e));
    }
    let mut plan = json!({});
    for t in active(v) {
        plan[s(&t["instance_id"])] = t["target_level"].clone();
    }
    json!({"account_id":a,"generation":v["generation"].as_i64().unwrap_or(0),"revision":v["revision"].as_i64().unwrap_or(0),
    "inventory":data["inventory"],"plan_targets":plan,"experience":data["experience"],"bag":data["bag"],"updated_at":v["updated_at"]})
}
pub fn public(game: &str, views: &[String], v: &Value) -> Value {
    let entries=array(&v["inventory"]).iter().filter(|e|valid_stone(e)).map(|e|{
        let name=stone_name(s(&e["kind"]),&e["name"]);
        json!({"kind":e["kind"],"name":name.as_str().unwrap_or("未收录星石"),"quality":e["quality"],"level":e["level"],"breakthrough_stage":recorded(e)})
    }).collect::<Vec<_>>();
    let bag = &v["bag"];
    let valid = int(&bag["current_count"])
        .zip(int(&bag["capacity"]))
        .is_some_and(|(n, c)| c > 0 && (0..=c).contains(&n));
    let mut exp = fields(&v["experience"], "orange purple white");
    for n in exp.as_object_mut().into_iter().flat_map(|map| map.values_mut()) {
        *n = json!(int(n).filter(|i| *i >= 0))
    }
    json!({"game":game,"available_views":views,"has_state":!v.is_null(),"updated_at":v["updated_at"].as_str().and_then(|t|t.parse::<crate::inventory::Time>().ok()),"inventory":entries,
      "bag":valid.then(||fields(bag,"current_count capacity")),"experience":(!v.is_null()).then_some(exp)})
}
fn normalize_entry(v: &Value, old: Option<&Value>) -> Result<Value> {
    if !only(v, "instance_id kind name quality level breakthrough_stage") {
        return Err(invalid("Request body does not match the inventory schema"));
    }
    if !id_ok(s(&v["instance_id"])) {
        return Err(invalid("instance_id must be unique and valid"));
    }
    if !matches!(s(&v["kind"]), "main" | "support") {
        return Err(invalid("star kind is invalid"));
    }
    let name = s(&v["name"]).trim();
    if name.is_empty() || len(s(&v["name"])) > 256 {
        return Err(invalid("star name is invalid"));
    }
    let q = s(&v["quality"]);
    if maximum(q) == 0 {
        return Err(invalid("star quality is invalid"));
    }
    let level = v["level"]
        .as_i64()
        .filter(|n| (1..=60).contains(n))
        .ok_or_else(|| invalid("star level is invalid"))?;
    let mut e = fields(v, "instance_id kind name quality level breakthrough_stage");
    e["name"] = json!(name);
    let raw = v.get("breakthrough_stage");
    if let Some(old) = old
        && ["kind", "name", "quality", "level"]
            .iter()
            .all(|k| old[*k] == e[*k])
        && (raw.is_none() || level > maximum(q) && v["breakthrough_stage"].is_null())
    {
        e["breakthrough_stage"] = old["breakthrough_stage"].clone();
        return Ok(e);
    }
    let (a, b) =
        allowed(level, q).ok_or_else(|| invalid("star level exceeds its quality limit"))?;
    match raw {
        None => e["breakthrough_stage"] = json!((a == b).then_some(a)),
        Some(Value::Null) => {}
        Some(n) if n.as_i64().is_some_and(|n| (a..=b).contains(&n)) => {}
        _ => {
            return Err(invalid(
                "breakthrough_stage must match star level and quality",
            ));
        }
    }
    Ok(e)
}
fn unchanged(old: &Value, e: &Value) -> Result<()> {
    if old["kind"] != e["kind"] {
        return Err(invalid(
            "Changing a star's kind in place is not allowed; delete and create a new instance",
        ));
    }
    Ok(())
}
pub fn normalize(b: &Value, previous: &Value, rebuild: bool) -> Result<Value> {
    let extra = if rebuild {
        "reason recovery_point_id"
    } else {
        "expected_loadout_revision restore_slots"
    };
    let bad = || invalid("Request body does not match the inventory schema");
    if !only(
        b,
        &format!(
            "expected_generation expected_revision inventory plan_targets experience bag {extra}"
        ),
    ) || !only(&b["experience"], "orange purple white")
        || !only(&b["bag"], "current_count capacity")
        || b.get("restore_slots").is_some_and(|v| {
            v.as_array().is_none_or(|a| {
                a.len() > 1000
                    || a.iter().any(|r| {
                        ["operator_id", "slot", "instance_id"]
                            .iter()
                            .any(|k| !r[*k].is_string())
                    })
            })
        })
        || !b["expected_loadout_revision"].is_null() && !b["expected_loadout_revision"].is_i64()
        || !b["recovery_point_id"].is_null() && !b["recovery_point_id"].is_string()
    {
        return Err(bad());
    }
    let old = by_id(array(&previous["inventory"]));
    let entries = b["inventory"].as_array().ok_or_else(bad)?;
    if entries.len() > 1000 {
        return Err(invalid("inventory exceeds 1000 entries"));
    }
    let mut sorted = BTreeMap::new();
    for v in entries {
        let id = s(&v["instance_id"]);
        let prior = old.get(id).copied();
        let e = normalize_entry(v, prior)?;
        if let Some(p) = prior {
            unchanged(p, &e)?
        }
        if sorted.insert(id, e).is_some() {
            return Err(invalid("instance_id must be unique and valid"));
        }
    }
    let plan = b["plan_targets"].as_object().ok_or_else(bad)?;
    if plan.len() > 1000 {
        return Err(invalid("plan_targets exceeds 1000 entries"));
    }
    let mut targets = BTreeMap::new();
    for (id, n) in plan {
        let Some(e) = sorted.get(id.as_str()) else {
            if old.contains_key(id.as_str()) {
                continue;
            }
            return Err(invalid("plan_targets must reference current inventory"));
        };
        let level = number(e, "level")?;
        let to = n.as_i64().ok_or_else(bad)?;
        if !(level..=maximum(s(&e["quality"]))).contains(&to) {
            return Err(invalid(
                "plan target must be between the current level and the quality limit",
            ));
        }
        if to > level {
            targets.insert(id, json!({"instance_id":id,"target_level":to}));
        }
    }
    for k in ["orange", "purple", "white"] {
        let n = &b["experience"][k];
        if !n.is_null() && int(n).is_none_or(|i| i < 0) {
            return Err(invalid("experience must be nonnegative"));
        }
    }
    let bag = &b["bag"];
    let count = &bag["current_count"];
    let cap = &bag["capacity"];
    if !count.is_null() && int(count).is_none_or(|n| n < 0)
        || !cap.is_null() && int(cap).is_none_or(|n| n < 1)
        || int(count).zip(int(cap)).is_some_and(|(n, c)| n > c)
    {
        return Err(invalid("bag counts are invalid"));
    }
    Ok(
        json!({"inventory":sorted.into_values().collect::<Vec<_>>(),"plan_targets":targets.into_values().collect::<Vec<_>>(),"experience":fields(&b["experience"],"orange purple white"),"bag":fields(bag,"current_count capacity")}),
    )
}
pub fn inherit(
    old: &Value,
    next: &mut Value,
    b: &Value,
    worn: &HashMap<String, i64>,
) -> Result<()> {
    inherit_breakthroughs(
        array(&old["inventory"]),
        next["inventory"].as_array_mut().ok_or_else(storage)?,
        array(&b["inventory"]),
        worn,
    )
}

#[cfg(test)]
mod tests;
