use super::*;
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize)]
struct Entry {
    id: String,
    name: Option<String>,
    alias: Option<String>,
    rarity: Option<i32>,
    prof: Option<Vec<String>>,
    #[serde(rename(deserialize = "subProf"))]
    sub_prof: Option<Vec<String>>,
    games: Option<Vec<String>>,
    elite: i32,
    #[serde(rename(deserialize = "starLevel"))]
    star_level: i32,
    level: i32,
    #[serde(default)]
    discs: Vec<Disc>,
    #[serde(default, rename(deserialize = "starStones"))]
    star_stones: Vec<Stone>,
}
#[derive(Serialize, Deserialize)]
struct Disc {
    ot_name: String,
    abbreviation: Option<String>,
    color: Option<String>,
    desp: Option<String>,
}
#[derive(Serialize, Deserialize)]
struct Stone {
    name: Option<String>,
    r#type: String,
    level: i32,
}
fn account(id: &str) -> bool {
    id.len() <= 64
        && id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && id
            .bytes()
            .all(|x| x.is_ascii_alphanumeric() || b"._-".contains(&x))
}
pub fn parse_v2(d: &Value) -> Result<Vec<Value>> {
    if d["format"] != "myshare-operator-exchange" {
        return Err(invalid("format must be myshare-operator-exchange"));
    }
    if d["version"] != 2 {
        return Err(err(
            422,
            "unsupported_version",
            "Unsupported operator exchange version",
        ));
    }
    instant(&d["exported_at"]).map_err(|_| invalid("Invalid exported_at"))?;
    let p = s(&d["producer"]["platform"]);
    let version = &d["producer"]["version"];
    if !account(p)
        || p.bytes().any(|b| b.is_ascii_uppercase())
        || (!version.is_null() && s(version).is_empty())
    {
        return Err(invalid("Invalid producer"));
    }
    let mut ids = HashSet::new();
    if !d["accounts"].is_null() && !d["accounts"].is_array() {
        return Err(invalid("accounts are invalid"));
    }
    for a in array(&d["accounts"]) {
        if !account(s(&a["id"])) || !ids.insert(s(&a["id"])) {
            return Err(invalid("accounts are invalid"));
        }
    }
    let mut result = vec![];
    for r in d["records"]
        .as_array()
        .ok_or_else(|| invalid("Invalid records"))?
    {
        let fail = |m| record_error(invalid(m), r);
        if !account(s(&r["account_id"])) {
            return Err(fail("record account_id is invalid"));
        }
        let id = s(&r["record_id"]);
        if id.trim().is_empty() || len(id) > 128 {
            return Err(fail("record_id length must be 1..128"));
        }
        if r["record_type"] != "operator_snapshot"
            || !matches!(s(&r["snapshot_scope"]), "listed" | "full")
        {
            return Err(fail("Invalid operator record enum"));
        }
        if !r["game"].is_null() && !game_ok(s(&r["game"])) {
            return Err(record_error(
                err(422, "invalid_game", "Unsupported game"),
                r,
            ));
        }
        let entries: Vec<Entry> = serde_json::from_value(r["entries"].clone())
            .map_err(|_| fail("Invalid record entries"))?;
        if r["snapshot_scope"] == "listed" && entries.is_empty() {
            return Err(fail("listed snapshots require at least one entry"));
        }
        let mut row = fields(
            r,
            "account_id record_id record_type game effective_at snapshot_scope",
        );
        row["entries"] = json!(entries);
        result.push((
            instant(&r["effective_at"]).map_err(|_| fail("Invalid effective_at"))?,
            row,
        ));
    }
    result.sort_by(|a, b| {
        s(&a.1["account_id"])
            .cmp(s(&b.1["account_id"]))
            .then(a.0.cmp(&b.0))
    });
    Ok(result.into_iter().map(|(_, r)| r).collect())
}
pub fn validate(
    r: &Value,
    game: &str,
    rows: &HashMap<String, Value>,
    warnings: &mut Vec<String>,
) -> Result<()> {
    if r["game"] != game {
        return Err(record_error(
            err(
                422,
                "account_game_mismatch",
                "Record game must match the account game",
            ),
            r,
        ));
    }
    let mut seen = HashSet::new();
    let mut groups = HashMap::new();
    for x in array(&r["entries"]) {
        let id = s(&x["id"]);
        let fail = |code, msg| {
            let mut e = record_error(err(422, code, msg), r);
            e.1["entry_id"] = json!(id);
            e
        };
        if !seen.insert(id) {
            return Err(fail("schema_validation_failed", "Duplicate entry id"));
        }
        let c = rows
            .get(id)
            .filter(|v| !v.is_null())
            .ok_or_else(|| fail("unknown_operator_id", "Unknown operator id"))?;
        if ["elite", "level", "star_level"]
            .iter()
            .any(|k| x[*k].as_i64().is_none_or(|n| n < 0))
        {
            return Err(fail(
                "schema_validation_failed",
                "Operator levels must be non-negative",
            ));
        }
        let star = x["star_level"].as_i64().ok_or_else(storage)?;
        if star > if c["sp_of"].is_null() { 31 } else { 5 } {
            return Err(located(
                fail("invalid_star_level", "Invalid star level"),
                Some(id),
                Some("star_level"),
            ));
        }
        if maximum(c) == 19 && star > 19 {
            warnings.push(format!(
                "{id}: legacy_huaji_requires_review raw={star}; original value retained"
            ))
        }
        if !array(&c["games"]).iter().any(|g| g == game) {
            return Err(fail("invalid_game", "Operator is not available in game"));
        }
        for (k, label) in [
            ("rarity", "rarity"),
            ("prof", "prof"),
            ("sub_prof", "subProf"),
        ] {
            if !x[k].is_null() && x[k] != c[k] {
                warnings.push(format!("{id}: {label} conflicts with catalog"))
            }
        }
        let mut names = HashSet::new();
        for disc in array(&x["discs"]) {
            if !names.insert(s(&disc["ot_name"]))
                || !array(&c["discs"])
                    .iter()
                    .any(|d| d["ot_name"] == disc["ot_name"])
            {
                return Err(fail("invalid_disc", "Invalid disc"));
            }
        }
        let mut slots = HashSet::new();
        for stone in array(&x["star_stones"]) {
            let slot = match s(&stone["type"]) {
                "main" => "main1",
                "assist" => "assist1",
                v => v,
            };
            if !matches!(
                slot,
                "main1" | "main2" | "main3" | "assist1" | "assist2" | "assist3"
            ) || !slots.insert(slot)
                || stone["level"].as_i64().is_none_or(|n| n < 0)
            {
                return Err(fail("invalid_star_stone", "Invalid star stone"));
            }
        }
        let growth = (&x["level"], &x["elite"]);
        if groups
            .insert(c["sp_of"].as_str().unwrap_or(id), growth)
            .is_some_and(|prior| prior != growth)
        {
            return Err(record_error(
                err(
                    422,
                    "shared_growth_conflict",
                    "Related forms must have identical level and elite",
                ),
                r,
            ));
        }
    }
    Ok(())
}
pub fn stored_entries(r: &Value) -> Result<Value> {
    let mut entries = r["entries"].as_array().ok_or_else(storage)?.clone();
    for x in &mut entries {
        *x = fields(
            x,
            "id name alias rarity prof sub_prof games elite star_level level discs star_stones",
        );
        for (key, keys) in [
            ("discs", "ot_name abbreviation color desp"),
            ("star_stones", "name type level"),
        ] {
            if !x[key].is_null() && !x[key].is_array() {
                return Err(storage());
            }
            x[key] = Value::Array(array(&x[key]).iter().map(|v| fields(v, keys)).collect());
        }
    }
    Ok(Value::Array(entries))
}
pub fn same_body(old: &Value, r: &Value) -> Result<bool> {
    let time = old
        .get("effective_at_precision")
        .filter(|v| !v.is_null())
        .unwrap_or(&old["effective_at"]);
    Ok(["record_type", "game", "snapshot_scope"]
        .iter()
        .all(|k| old[*k] == r[*k])
        && instant(time)? == instant(&r["effective_at"])?
        && stored_entries(old)? == r["entries"])
}
pub fn conflict(r: &Value) -> Error {
    record_error(
        err(
            409,
            "record_conflict",
            "Record conflicts with existing record",
        ),
        r,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn v2_wire_case_and_precision_are_part_of_identity() {
        let r = json!({"account_id":"a","record_id":"r","record_type":"operator_snapshot","snapshot_scope":"listed","game":"如鸢","effective_at":"2026-01-01T00:00:00.000001Z","entries":[{"id":"char_a","starLevel":3,"level":12,"elite":1,"starStones":[{"type":"main","level":1}]}]});
        let body = json!({"format":"myshare-operator-exchange","version":2,"exported_at":r["effective_at"],"producer":{"platform":"p"},"records":[r]});
        let parsed = parse_v2(&body).unwrap();
        let mut stored = parsed[0].clone();
        assert_eq!(stored["entries"][0]["star_level"], 3);
        stored["effective_at_precision"] = stored["effective_at"].clone();
        stored["effective_at"] = json!("2026-01-01T00:00:00Z");
        assert!(same_body(&stored, &parsed[0]).unwrap());
        stored["effective_at_precision"] = json!("2026-01-01T00:00:00.000002Z");
        assert!(!same_body(&stored, &parsed[0]).unwrap());
    }
}
