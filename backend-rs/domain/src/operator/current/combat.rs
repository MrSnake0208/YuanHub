use super::*;
use sha2::{Digest, Sha256};
const STATS: &str = "observed_attack observed_hp manual_attack manual_hp source observed_at observed_status combat_input_signature observed_inputs display_mode oddities";
const INPUTS: &str = "level elite star_level oddities_signature equipped_star_stones_signature huaji level_breakthrough_stage";
fn bad(id: &str, k: &str, msg: &str) -> Error {
    located(
        err(422, "invalid_combat_stats", msg),
        Some(id),
        Some(&format!("combat_stats{k}")),
    )
}
fn signature(v: &Value) -> String {
    format!(
        "sha256:{}",
        hex::encode(Sha256::digest(v.to_string().as_bytes()))
    )
}
fn canonical(e: &Value) -> Value {
    // Object insertion order, explicit nulls and integral oddities are part of the digest.
    let mut v = fields(e, "level level_breakthrough_stage elite star_level");
    v["level_breakthrough_stage"] = stage(e);
    if !e["huaji"].is_null() {
        v["huaji"] = fields(&e["huaji"], "owned stage awakened")
    }
    for key in ["attack", "hp", "special"] {
        let x = &e["combat_stats"]["oddities"][key]["current"];
        let n = match x.as_f64() {
            Some(n) if n.fract() == 0.0 => json!(n as i64),
            _ => x.clone(),
        };
        v["oddities"][key] = json!({"current":n});
    }
    let mut stones = array(&e["star_stones"]).to_vec();
    let slots = ["main1", "main2", "main3", "assist1", "assist2", "assist3"];
    stones.sort_by_key(|x| {
        (
            slots.iter().position(|t| *t == s(&x["type"])).unwrap_or(6),
            s(&x["type"]).to_owned(),
            s(&x["name"]).to_owned(),
            x["level"].as_i64(),
        )
    });
    v["equipped_star_stones"] = Value::Array(
        stones
            .iter()
            .map(|x| fields(x, "type name level"))
            .collect(),
    );
    v
}
pub fn limits(c: &Value) -> Result<[i64; 3]> {
    match c["rarity"].as_i64() {
        Some(3) => Ok([300, 1560, 9]),
        Some(4) => Ok([350, 1820, 11]),
        Some(5) => Ok([500, 2600, 15]),
        _ => Err(storage()),
    }
}
pub fn oddity(id: &str, key: &str, x: &Value, max: i64) -> Result<f64> {
    let fail = |msg| bad(id, &format!(".oddities.{key}.current"), msg);
    if key != "special" && x.as_i64().and_then(|i| i32::try_from(i).ok()).is_none() {
        return Err(fail("current must be an integer"));
    }
    let n = x.as_f64().ok_or_else(|| fail("current must be a number"))?;
    if key == "special"
        && n != 0.0
        && n.to_string()
            .split_once('.')
            .is_some_and(|(_, f)| f.len() > 1)
    {
        return Err(fail("special current allows at most one decimal place"));
    }
    if n < 0.0 {
        return Err(fail("oddity current must be non-negative"));
    }
    if n > max as f64 {
        return Err(fail("oddity current exceeds the catalog limit"));
    }
    Ok(n)
}
fn inputs(id: &str, x: &Value, c: &Value) -> Result<Value> {
    let fail = |key: &str| {
        bad(
            id,
            &format!(".observed_inputs{key}"),
            "Invalid observed input",
        )
    };
    if !only(x, INPUTS) {
        return Err(fail(""));
    }
    let mut out = fields(x, INPUTS);
    for (k, max) in [("level", 100), ("elite", 17), ("star_level", 31)] {
        if !x[k].is_null() && x[k].as_i64().is_none_or(|n| !(0..=max).contains(&n)) {
            return Err(fail(&format!(".{k}")));
        }
    }
    if !x["level_breakthrough_stage"].is_null()
        && x["level_breakthrough_stage"]
            .as_i64()
            .is_none_or(|n| !valid(x["level"].as_i64().unwrap_or(0), n))
    {
        return Err(located(
            err(
                422,
                "invalid_level_breakthrough",
                "Breakthrough stage must match the current level and be 0..9",
            ),
            Some(id),
            Some("level_breakthrough_stage"),
        ));
    }
    for k in ["oddities_signature", "equipped_star_stones_signature"] {
        if !x[k].is_null() && !(1..=256).contains(&len(s(&x[k]))) {
            return Err(fail(&format!(".{k}")));
        }
    }
    if let Some(h) = x.get("huaji") {
        out["huaji"] = patch_facts(h, c, &facts(true, Value::Null, Value::Null))?
    }
    Ok(out)
}
fn merge(id: &str, raw: &Value, c: &Value, old: &Value) -> Result<Value> {
    if raw.is_null() {
        return Ok(Value::Null);
    }
    if !only(raw, STATS) {
        return Err(bad(id, "", "Invalid combat fields"));
    }
    let mut out = fields(old, STATS);
    if out["oddities"].is_null() {
        out["oddities"] = json!({})
    }
    for (k, x) in raw.as_object().ok_or_else(storage)? {
        let failure = || bad(id, &format!(".{k}"), &format!("Invalid {k}"));
        match k.as_str() {
            "source" if !matches!(s(x), "scan" | "manual" | "imported") => return Err(failure()),
            "observed_status"
                if !matches!(s(x), "valid" | "stale" | "unverified" | "unavailable") =>
            {
                return Err(failure());
            }
            "oddities" => {
                if !only(x, "attack hp special") {
                    return Err(failure());
                }
                for (key, max) in ["attack", "hp", "special"].into_iter().zip(limits(c)?) {
                    if let Some(item) = x.get(key) {
                        if !only(item, "current max")
                            || item
                                .get("max")
                                .is_some_and(|v| !matches!(v.as_i64(), Some(0..=2147483647)))
                        {
                            return Err(failure());
                        }
                        out[k][key] = json!({"current":oddity(id,key,&item["current"],max)?});
                    }
                }
                continue;
            }
            _ if x.is_null() => {}
            "observed_attack" | "observed_hp" | "manual_attack" | "manual_hp"
                if x.as_i64().is_none_or(|n| n < 0) =>
            {
                return Err(failure());
            }
            "observed_at" => {
                out[k] = json!(crate::catalogs::instant(x).map_err(|_| failure())?);
                continue;
            }
            "combat_input_signature" if !(1..=256).contains(&len(s(x))) => return Err(failure()),
            "observed_inputs" => {
                out[k] = inputs(id, x, c)?;
                continue;
            }
            "display_mode" => {
                if !only(x, "attack hp") {
                    return Err(failure());
                }
                for field in ["attack", "hp"] {
                    if let Some(m) = x.get(field) {
                        if !m.is_null() && !matches!(s(m), "manual" | "auto") {
                            return Err(failure());
                        }
                        if out[k].is_null() {
                            out[k] = fields(&Value::Null, "attack hp")
                        }
                        out[k][field] = m.clone();
                    }
                }
                continue;
            }
            _ => {}
        }
        out[k] = x.clone();
    }
    Ok(out)
}
pub(super) fn apply(
    id: &str,
    body: &Value,
    c: &Value,
    e: &mut Value,
    changed: bool,
) -> Result<bool> {
    let raw = &body["combat_stats"];
    let old = e["combat_stats"]["oddities"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    if body.get("combat_stats").is_some() {
        e["combat_stats"] = merge(id, raw, c, &e["combat_stats"])?;
    }
    let stats = &e["combat_stats"];
    let input = &stats["observed_inputs"];
    let breakthrough = stage(e);
    let signed = !raw["combat_input_signature"].is_null();
    let legacy = signed && raw["observed_inputs"].get("huaji").is_none();
    let capture = if raw.get("observed_inputs").is_some() {
        input["level"] == e["level"]
            && stage(input) == breakthrough
            && ["elite", "star_level"]
                .iter()
                .all(|k| input[*k].is_null() || input[*k] == e[*k])
    } else {
        !stage(&fields(e, "level")).is_null()
            || (!signed && !body["level"].is_null() && !body["level_breakthrough_stage"].is_null())
    };
    let observed = !raw["observed_attack"].is_null() || !raw["observed_hp"].is_null();
    let verified = observed
        && !matches!(
            s(&raw["observed_status"]),
            "stale" | "unavailable" | "unverified"
        )
        && matches!(s(&stats["source"]), "scan" | "imported" | "manual")
        && !breakthrough.is_null()
        && capture
        && (!signed || (!legacy && input["huaji"] == e["huaji"]));
    let is_stale = !verified
        && (changed || legacy || old != stats["oddities"].as_object().cloned().unwrap_or_default());
    if !observed {
        if is_stale {
            stale(e)
        }
        return Ok(is_stale);
    }
    let mut next = stats.clone();
    for key in ["attack", "hp"] {
        let manual = format!("manual_{key}");
        let value = &raw[format!("observed_{key}")];
        if !value.is_null() && raw.get(&manual).is_none() {
            next[manual] = value.clone();
            if raw["display_mode"].get(key).is_none() {
                if next["display_mode"].is_null() {
                    next["display_mode"] = fields(&Value::Null, "attack hp")
                }
                next["display_mode"][key] = json!("manual");
            }
        }
    }
    next["observed_status"] = json!(if verified {
        "valid"
    } else if matches!(s(&raw["observed_status"]), "stale" | "unavailable") {
        s(&raw["observed_status"])
    } else if legacy
        || (!raw["observed_inputs"].is_null()
            && !input["level_breakthrough_stage"].is_null()
            && input["level_breakthrough_stage"] != breakthrough)
    {
        "stale"
    } else {
        "unverified"
    });
    let payload = canonical(e);
    if !signed {
        next["combat_input_signature"] = json!(verified.then(|| signature(&payload)))
    }
    if raw.get("observed_inputs").is_none() {
        let mut i = fields(&Value::Null, INPUTS);
        i["level"] = e["level"].clone();
        if verified {
            for k in ["elite", "star_level", "huaji"] {
                i[k] = e[k].clone()
            }
            i["level_breakthrough_stage"] = breakthrough;
            i["oddities_signature"] = json!(signature(&payload["oddities"]));
            i["equipped_star_stones_signature"] =
                json!(signature(&payload["equipped_star_stones"]));
        }
        next["observed_inputs"] = i;
    }
    e["combat_stats"] = next;
    Ok(is_stale)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kotlin_signature_and_order() {
        let mut e = json!({"level":10,"level_breakthrough_stage":0,"elite":1,"star_level":3,"huaji":{"owned":true,"stage":3,"awakened":null},"star_stones":[{"type":"assist1","name":"生命值","level":20},{"type":"main1","name":"攻击力","level":10}]});
        let b = json!({"combat_stats":{"observed_attack":4001,"observed_inputs":{"level":10,"level_breakthrough_stage":0},"source":"scan","oddities":{"attack":{"current":100,"max":500},"hp":{"current":0},"special":{"current":15.0}}}});
        apply("a", &b, &json!({"rarity":5}), &mut e, true).unwrap();
        assert_eq!(
            e["combat_stats"]["combat_input_signature"],
            "sha256:28172395b7096cfae13a58b8cb11575f1135e018b4ffb96f9856ec4716b41bb5"
        );
        assert_eq!(e["combat_stats"]["manual_attack"], 4001);
        assert_eq!(e["combat_stats"]["observed_status"], "valid");
        assert!(oddity("a", "special", &json!(0.01), 15).is_err());
        assert!(oddity("a", "attack", &json!(1.0), 500).is_err());
    }
}
