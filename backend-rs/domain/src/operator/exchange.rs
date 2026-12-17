use super::*;
use crate::catalogs::instant;
use std::sync::OnceLock;
pub mod export;
pub mod objective;
pub mod scan;
pub mod subjective;
pub mod v2;
pub const ANNOTATION: &str = "operator_annotation_snapshot";
pub const PREVIEW_LIMIT: usize = 4096;
pub fn preview_limit_error() -> Error {
    invalid("Preview supports at most 4096 items")
}
pub fn record_error(mut e: Error, r: &Value) -> Error {
    e.1["record_id"] = r["record_id"].clone();
    e
}
pub fn check_subject(c: &Value, id: &str, game: &str) -> Result<()> {
    if c.is_null() {
        return Err(located(
            err(
                422,
                "unknown_operator",
                format!("Unknown operator_id: {id}"),
            ),
            Some(id),
            Some("operator_id"),
        ));
    }
    if !array(&c["games"]).iter().any(|g| g == game) {
        return Err(located(
            err(
                422,
                "invalid_game",
                "Operator is not available in the target game",
            ),
            Some(id),
            Some("game"),
        ));
    }
    Ok(())
}
pub struct Import<'a> {
    pub document: &'a Value,
    pub mapping: HashMap<&'a str, &'a str>,
    pub confirm: bool,
}
fn schema(version: i64) -> Result<&'static jsonschema::Validator> {
    static SCHEMAS: [OnceLock<Option<jsonschema::Validator>>; 3] = [const { OnceLock::new() }; 3];
    let bytes = match version {
        3 => include_str!(
            "../../../../backend/src/main/resources/schema/operator-growth-exchange-v3.schema.json"
        ),
        4 => include_str!(
            "../../../../backend/src/main/resources/schema/operator-growth-exchange-v4.schema.json"
        ),
        5 => include_str!(
            "../../../../backend/src/main/resources/schema/operator-growth-exchange-v5.schema.json"
        ),
        _ => return Err(invalid("Expected operator exchange version 3, 4 or 5")),
    };
    SCHEMAS[version as usize - 3]
        .get_or_init(|| jsonschema::validator_for(&serde_json::from_str(bytes).ok()?).ok())
        .as_ref()
        .ok_or_else(storage)
}
pub fn scan_command(body: &Value, target: &str, preview: bool) -> Result<Value> {
    if body.get("document").is_some() && !only(body, "document account_mapping confirm_review") {
        return Err(invalid("Unsupported request field"));
    }
    let d = body.get("document").unwrap_or(body);
    let plan = parse(d, preview)?;
    if plan.mapping.len() != 1 {
        return Err(err(
            422,
            "scan_scope_not_allowed",
            "Scan import requires one source account",
        ));
    }
    for r in array(&d["records"]) {
        if r["record_type"] != "operator_snapshot"
            || r["source_kind"] != "scan"
            || r["snapshot_scope"] != "listed"
        {
            let message = if r["record_type"] == ANNOTATION {
                "OpenAPI scan import cannot contain operator annotations"
            } else {
                "OpenAPI scan import requires source_kind=scan and snapshot_scope=listed"
            };
            return Err(record_error(err(422, "scan_scope_not_allowed", message), r));
        }
    }
    let source = *plan.mapping.keys().next().ok_or_else(storage)?;
    Ok(
        json!({"document":d,"account_mapping":{(source):target},"confirm_review":body.get("document").is_some()&&body["confirm_review"]==true}),
    )
}
pub fn parse(body: &Value, preview: bool) -> Result<Import<'_>> {
    let wrapped = body.get("document").is_some();
    if wrapped && !only(body, "document account_mapping confirm_review") {
        return Err(invalid("Unsupported request field"));
    }
    let d = body.get("document").unwrap_or(body);
    let mut count = 0usize;
    for r in array(&d["records"]) {
        let entries = array(&r["entries"]);
        count += entries.len();
        if preview && count > PREVIEW_LIMIT {
            return Err(preview_limit_error());
        }
        for e in entries {
            for k in ["attack", "hp", "special"] {
                if let Some(n) = e["combat_stats"]["oddities"][k].get("current") {
                    current::combat::oddity(s(&e["operator_id"]), k, n, 1_000_000)
                        .map_err(|x| record_error(x, r))?;
                }
            }
        }
    }
    schema(d["version"].as_i64().unwrap_or(0))?
        .validate(d)
        .map_err(|x| {
            located(
                invalid("Invalid operator exchange document"),
                None,
                Some(x.instance_path.to_string().trim_start_matches('/')),
            )
        })?;
    instant(&d["exported_at"]).map_err(|_| invalid("Invalid exported_at"))?;
    let mut mapping = HashMap::new();
    let missing = || {
        err(
            422,
            "account_mapping_required",
            "Every source account must be mapped",
        )
    };
    if wrapped
        && body["account_mapping"]
            .as_object()
            .ok_or_else(missing)?
            .values()
            .any(|v| s(v).trim().is_empty())
    {
        return Err(invalid("account_mapping values must be account ids"));
    }
    for a in array(&d["accounts"]) {
        let id = s(&a["id"]);
        let target = if wrapped {
            body["account_mapping"][id].as_str().ok_or_else(missing)?
        } else {
            id
        };
        if mapping.insert(id, target).is_some() {
            return Err(invalid("accounts[].id must be unique"));
        }
    }
    let mut seen = HashSet::new();
    for r in array(&d["records"]) {
        if !seen.insert(s(&r["record_id"])) {
            return Err(invalid("record_id must be unique"));
        }
        if !mapping.contains_key(s(&r["account_id"])) {
            return Err(record_error(
                invalid("record account_id does not reference accounts"),
                r,
            ));
        }
        instant(&r["effective_at"])
            .map_err(|_| record_error(invalid("Invalid effective_at"), r))?;
    }
    Ok(Import {
        document: d,
        mapping,
        confirm: wrapped && body["confirm_review"] == true,
    })
}
pub fn issue(code: &str, msg: &str, path: Option<&str>) -> Value {
    json!({"code":code,"message":msg,"field":path})
}
pub fn item(account: &str, id: &str, r: &Value) -> Value {
    json!({"account_id":account,"operator_id":id,"record_id":r["record_id"],"status":"unchanged","changes":{},"warnings":[],"blocking_errors":[],"stale":false})
}
pub fn reject(v: &mut Value, e: Error) {
    v["status"] = json!("rejected");
    v["blocking_errors"] = json!([issue(
        s(&e.1["code"]),
        s(&e.1["message"]),
        e.1["field_path"].as_str()
    )]);
}
pub fn change(out: &mut Value, field: &str, a: &Value, b: &Value) {
    if a != b {
        out["changes"][field] = json!({"before":a,"after":b})
    }
}
pub fn summary(mut items: Vec<Value>, preview: bool) -> Value {
    let mut v = if preview {
        json!({"format":"myshare-operator-import-preview","version":1})
    } else {
        json!({})
    };
    for k in ["accepted", "partial", "review", "rejected", "unchanged"] {
        v[k] = json!(items.iter().filter(|x| x["status"] == k).count())
    }
    for x in &mut items {
        if let Some(m) = x.as_object_mut() {
            m.retain(|_, v| !v.is_null())
        }
    }
    v["items"] = Value::Array(items);
    v
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_mapping_and_strict_schema() {
        for ver in 3..=5 {
            let mut v = json!({"format":"myshare-operator-exchange","version":ver,"exported_at":"2026-01-01T00:00:00Z","producer":{"platform":"p","version":"1"},"accounts":[{"id":"a","name":"A"}],"records":[{"account_id":"a","record_id":"r","record_type":"operator_snapshot","game":"如鸢","effective_at":"2026-01-01T00:00:00Z","snapshot_scope":"listed","source_kind":"scan","entries":[{"operator_id":"char_a","level":1}]}]});
            assert_eq!(parse(&v, true).unwrap().mapping["a"], "a");
            assert!(parse(&json!({"document":v}), true).is_err());
            v["records"][0]["entries"][0]["extra"] = json!(true);
            assert!(parse(&v, false).is_err());
        }
    }
}
