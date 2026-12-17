use super::*;
use subjective::Subjects;
fn compact(v: &Value, keys: &str) -> Value {
    Value::Object(
        keys.split_whitespace()
            .filter(|k| !v[*k].is_null())
            .map(|k| (k.into(), v[k].clone()))
            .collect(),
    )
}
fn combat(v: &Value, version: i64) -> Value {
    let mut out = compact(v, "observed_attack observed_hp");
    for k in ["manual_attack", "manual_hp"] {
        out[k] = v[k].clone()
    }
    let mode = compact(&v["display_mode"], "attack hp");
    if mode != json!({}) {
        out["display_mode"] = mode
    }
    for k in [
        "source",
        "observed_at",
        "observed_status",
        "combat_input_signature",
    ] {
        if !v[k].is_null() {
            out[k] = v[k].clone()
        }
    }
    let inputs = &v["observed_inputs"];
    if !inputs.is_null() {
        let mut i = compact(inputs, "level");
        if version >= 5 {
            i["level_breakthrough_stage"] = inputs["level_breakthrough_stage"].clone()
        }
        for k in [
            "elite",
            "star_level",
            "huaji",
            "oddities_signature",
            "equipped_star_stones_signature",
        ] {
            if !inputs[k].is_null() && (version >= 4 || k != "huaji") {
                i[k] = inputs[k].clone()
            }
        }
        if i != json!({}) {
            out["observed_inputs"] = i
        }
    }
    if v["oddities"].as_object().is_some_and(|m| !m.is_empty()) {
        out["oddities"] = v["oddities"].clone()
    }
    out
}
pub fn objective(id: &str, raw: &Value, c: &Value, version: i64) -> Value {
    let e = current::display(raw, c, false);
    let h = &e["huaji"];
    let mut out = json!({"operator_id":id,"level":e["level"],"elite":e["elite"]});
    if version == 3 {
        out["star_level"] = e["star_level"].clone()
    }
    if version == 5 {
        out["level_breakthrough_stage"] = e["level_breakthrough_stage"].clone()
    } else {
        let mut warnings=vec!["level_breakthrough_information_loss: use v5 to preserve level breakthrough and observed inputs".to_owned()];
        if version == 3 {
            warnings.push(format!("legacy_huaji_information_loss: owned={}, stage={}, awakened={}; legacy star_level={} cannot encode independent facts, use v4",h["owned"],h["stage"],h["awakened"],e["star_level"]))
        }
        out["warnings"] = json!(warnings);
    }
    if version >= 4 {
        out["huaji"] = h.clone();
        out["huaji_legacy"] = e["huaji_legacy"].clone()
    }
    out["disc_loadouts"]=Value::Array(array(&e["disc_loadouts"]).iter().map(|x|json!({"id":x["id"],"name":x["name"],"discs":scan::discs(x,"discs"),"status":x["status"],"target_discs":scan::discs(x,"target_discs")})).collect());
    out["equipped_star_stones"]=Value::Array(array(&e["star_stones"]).iter().map(|x|json!({"type":x["type"],"name":x["name"].as_str().unwrap_or(s(&x["type"])),"level":x["level"]})).collect());
    if !e["combat_stats"].is_null() {
        out["combat_stats"] = combat(&e["combat_stats"], version)
    }
    out
}
pub fn annotations(subjects: &Subjects, version: i64) -> Value {
    Value::Array(subjects.iter().map(|(id,x)|{
        let v=x.state(Some(version));
        json!({"operator_id":id,"growth_state":v["growth_state"],"favorite":v["favorite"],"note":v["note"],"targets":v["targets"]})
    }).collect())
}
pub fn legacy(account: &str, prefix: &str, row: &Value) -> Result<Value> {
    let game = s(&row["game"]);
    let key = if game == "*" { "generic" } else { game };
    let mut entries = vec![];
    for (id, raw) in row["entries"].as_object().ok_or_else(storage)? {
        let e = current::normalize(raw, &Value::Null);
        entries.push(json!({"id":id,"name":null,"alias":null,"rarity":null,"prof":null,"subProf":null,"games":null,"elite":e["elite"],"starLevel":e["star_level"],"level":e["level"],"discs":e["discs"],"starStones":e["star_stones"]}));
    }
    Ok(
        json!({"account_id":account,"record_id":format!("{prefix}:{key}"),"record_type":"operator_snapshot","game":(game!="*").then_some(game),"effective_at":row["full_baseline_at"].as_str().unwrap_or(s(&row["updated_at"])),"snapshot_scope":"full","entries":entries}),
    )
}
