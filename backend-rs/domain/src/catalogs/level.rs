use super::*;
use chrono::{NaiveDate, NaiveTime, TimeZone};
use std::collections::{HashMap, HashSet};
pub const CORE: &str =
    "game cat_one cat_two cat_three name level_id stage_id status is_open end_time sort_order";
pub fn boolean(raw: Option<&str>, default: bool) -> Result<bool> {
    match raw.unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "" => Ok(default),
        "true" | "on" | "yes" | "1" => Ok(true),
        "false" | "off" | "no" | "0" => Ok(false),
        _ => Err(err(400, "type_mismatch", "Invalid boolean")),
    }
}
fn field(k: &str, msg: impl AsRef<str>) -> Error {
    let mut e = invalid(msg);
    e.1["field_path"] = json!(k);
    e
}
pub fn game(g: &str) -> Result<()> {
    if !matches!(g, "代号鸢" | "如鸢" | "通用") {
        let mut e = field("game", "Unsupported game");
        e.1["code"] = json!("invalid_game");
        return Err(e);
    }
    Ok(())
}
pub fn project(v: &Value, admin: bool, export: bool) -> Value {
    let mut row = json!({"id":v["level_key"]});
    for k in CORE.split_whitespace() {
        row[k] = v[k].clone()
    }
    if admin {
        for k in [
            "revision",
            "created_at",
            "updated_at",
            "created_by",
            "updated_by",
        ] {
            row[k] = v[k].clone()
        }
    }
    if admin || export {
        row["calendar_schedules"] = v["calendar_schedules"].clone()
    }
    row
}
pub fn snapshot(v: &Value) -> Value {
    fields(v, &format!("level_key {CORE} calendar_schedules"))
}
pub fn normalize(input: &Value, old: &Value) -> Result<Value> {
    let mut v = json!({});
    let get = |k: &str| {
        if input[k].is_null() {
            &old[k]
        } else {
            &input[k]
        }
    };
    for (k, max) in [
        ("game", 128),
        ("cat_one", 128),
        ("cat_two", 128),
        ("cat_three", 128),
        ("name", 256),
        ("level_id", 512),
        ("stage_id", 512),
    ] {
        let x = get(k);
        let t = s(x).trim();
        if !matches!(k, "cat_two" | "cat_three") && t.is_empty() {
            return Err(field(
                k,
                format!(
                    "{k} {}",
                    if x.is_null() {
                        "is required"
                    } else {
                        "must not be blank"
                    }
                ),
            ));
        }
        if !x.is_null() && !x.is_string() {
            return Err(field(k, "Invalid text"));
        }
        if k == "game" {
            game(t)?
        }
        if len(t) > max {
            return Err(field(k, format!("{k} must be at most {max} characters")));
        }
        v[k] = json!(t)
    }
    if !get("status").is_null() && !get("status").is_string() {
        return Err(field("status", "status must be ACTIVE or ARCHIVED"));
    }
    let status = get("status")
        .as_str()
        .unwrap_or("ACTIVE")
        .trim()
        .to_uppercase();
    if !matches!(status.as_str(), "ACTIVE" | "ARCHIVED") {
        let mut e = field("status", "status must be ACTIVE or ARCHIVED");
        e.1["code"] = json!("invalid_level_status");
        return Err(e);
    }
    if !old.is_null() && old["status"] != status {
        return Err(field(
            "status",
            "status changes must use the archive or restore endpoint",
        ));
    }
    v["status"] = json!(status);
    v["is_open"] = if get("is_open").is_null() {
        json!(true)
    } else {
        json!(
            get("is_open")
                .as_bool()
                .ok_or_else(|| field("is_open", "Invalid boolean"))?
        )
    };
    let end = input.get("end_time").unwrap_or(&old["end_time"]);
    if !end.is_null() && !end.is_string() {
        return Err(field("end_time", "end_time must be a string or null"));
    }
    v["end_time"] = if s(end).trim().is_empty() {
        Value::Null
    } else {
        json!(instant(&json!(s(end).trim())).map_err(|_| field(
            "end_time",
            "end_time must be an ISO-8601 timestamp with timezone"
        ))?)
    };
    let sort = get("sort_order");
    v["sort_order"] = if sort.is_null() {
        json!(0)
    } else {
        json!(
            sort.as_i64()
                .filter(|i| (-1000000..=1000000).contains(i))
                .ok_or_else(|| field("sort_order", "sort_order is out of range"))?
        )
    };
    Ok(v)
}
pub fn schedules(v: &mut Value, items: &Value) -> Result<()> {
    let mut rows = vec![];
    let mut games = HashSet::new();
    let mut latest = None;
    if !items.is_null() && !items.is_array() {
        return Err(field("calendar_schedules", "日历时间须为数组"));
    }
    for (i, r) in items.as_array().into_iter().flatten().enumerate() {
        let default = match s(&v["cat_one"]) {
            "活动" => "LARGE_EVENT",
            "地宫" => "UNDERGROUND",
            "洞窟" | "家具" => "TRIAL_CAVE",
            "白鹄" => "WHITE_PIGEON",
            _ => return Err(field("calendar_schedules", "此关卡分类不能设置日历时间")),
        };
        let bad = |k: &str, m: &str| field(&format!("calendar_schedules[{i}].{k}"), m);
        let g = s(&r["game"]);
        if !matches!(g, "代号鸢" | "如鸢") || (v["game"] != "通用" && v["game"] != g) {
            return Err(bad("game", "日历时间的游戏须与关卡游戏匹配"));
        }
        if !games.insert(g) {
            return Err(bad("game", "每个游戏只能填写一组日历时间"));
        }
        let sub = r["subtype"].as_str().unwrap_or(default);
        if sub != default && !(default == "LARGE_EVENT" && sub == "SIGN_IN") {
            return Err(bad("subtype", "日历分类与关卡分类不匹配"));
        }
        let date = |k: &str| {
            let t = s(&r[k]);
            t.parse::<NaiveDate>()
                .ok()
                .filter(|d| d.to_string() == t && t.len() == 10 && !t.starts_with("0000"))
                .ok_or_else(|| bad(k, "日期必须为有效日期"))
        };
        let time = |k: &str| {
            let t = s(&r[k]);
            NaiveTime::parse_from_str(t, "%H:%M")
                .ok()
                .filter(|_| t.len() == 5)
                .ok_or_else(|| bad(k, "时间须为HH:mm"))
        };
        let (a, b) = (date("start_date")?, date("end_date")?);
        if b < a {
            return Err(bad("end_date", "结束日期不能早于开始日期"));
        }
        let (x, y) = (time("start_time")?, time("end_time")?);
        if a == b && y < x {
            return Err(bad("end_time", "结束时间不能早于开始时间"));
        }
        latest = latest.max(Some(b.and_time(y)));
        let mut row = fields(r, "game start_date start_time end_date end_time");
        row["subtype"] = json!(sub);
        rows.push(row)
    }
    if let Some(d) = latest
        && v["end_time"].is_null()
    {
        v["end_time"] = json!(
            chrono_tz::Asia::Shanghai
                .from_local_datetime(&d)
                .earliest()
                .ok_or_else(|| invalid("日期不正确"))?
                .to_utc()
        )
    }
    rows.sort_by(|a, b| s(&a["game"]).cmp(s(&b["game"])));
    v["calendar_schedules"] = json!(rows);
    Ok(())
}
pub fn expected(old: &Value, rev: &Value) -> Result<()> {
    let n = rev
        .as_i64()
        .ok_or_else(|| field("expected_revision", "expected_revision is required"))?;
    if n < 0 {
        return Err(field(
            "expected_revision",
            "expected_revision must not be negative",
        ));
    }
    if old["revision"] != n {
        return Err(changed(s(&old["level_key"])));
    }
    Ok(())
}
pub fn changed(key: &str) -> Error {
    Error(
        409,
        json!({"code":"level_revision_conflict","message":"Level revision has changed","level_key":key,"field_path":"expected_revision"}),
    )
}
pub fn conflict(key: &Value) -> Error {
    let mut e = err(
        409,
        "level_conflict",
        "Level stage_id or level_id is already used",
    );
    if !key.is_null() {
        e.1["level_key"] = key.clone()
    }
    e
}
pub fn single(input: &Value, old: &Value) -> Result<Value> {
    if old.is_null() && !input["expected_revision"].is_null() {
        return Err(field(
            "expected_revision",
            "Create must not provide expected_revision",
        ));
    }
    let mut v = normalize(input, old)?;
    schedules(
        &mut v,
        if input["calendar_schedules"].is_null() {
            &old["calendar_schedules"]
        } else {
            &input["calendar_schedules"]
        },
    )?;
    Ok(v)
}
pub struct Import {
    pub summary: Value,
    pub changes: Vec<(Value, Value)>,
}
pub fn prepare(body: &Value, rows: &[Value]) -> Result<Import> {
    let entries = body
        .as_array()
        .or_else(|| body["levels"].as_array())
        .or_else(|| body["data"]["levels"].as_array())
        .ok_or_else(|| {
            err(
                422,
                "level_import_invalid",
                "Import body must contain a levels array",
            )
        })?;
    let mut changes = vec![];
    let (mut errors, mut conflicts) = (vec![], vec![]);
    let mut seen = HashMap::new();
    let (mut created, mut updated, mut unchanged, mut duplicates) = (0, 0, 0, 0);
    for (i, node) in entries.iter().enumerate() {
        let key = s(node.get("id").unwrap_or(&node["level_key"])).trim();
        let issue = |code: &str, msg: &str| {
            let mut v = json!({"index":i});
            if !key.is_empty() {
                v["level_key"] = json!(key)
            }
            v["code"] = json!(code);
            v["message"] = json!(msg);
            v
        };
        let candidate = (|| {
            if !key.is_empty()
                && !key.strip_prefix("lvl_").is_some_and(|k| {
                    (1..=96).contains(&k.len())
                        && k.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                })
            {
                return Err(field(
                    "id",
                    "id must start with lvl_ and contain only letters, digits, _ or -",
                ));
            }
            let mut v = normalize(node, &Value::Null)?;
            let by_key = rows.iter().find(|r| r["level_key"] == key);
            let find = |k: &str| rows.iter().find(|r| r["game"] == v["game"] && r[k] == v[k]);
            let stage = find("stage_id");
            let level = find("level_id");
            let old = by_key.or(stage).or(level).unwrap_or(&Value::Null);
            let items = if node["calendar_schedules"].is_null() {
                &old["calendar_schedules"]
            } else {
                &node["calendar_schedules"]
            };
            if items.as_array().is_some_and(|a| !a.is_empty()) && node.get("end_time").is_none() {
                v["end_time"] = old["end_time"].clone()
            }
            schedules(&mut v, items)?;
            v["level_key"] = if key.is_empty() {
                Value::Null
            } else {
                json!(key)
            };
            Ok((
                v,
                old,
                (!key.is_empty() && by_key.is_none() && !old.is_null())
                    || [level, stage]
                        .into_iter()
                        .flatten()
                        .any(|r| r["level_key"] != old["level_key"]),
            ))
        })();
        let (mut v, old, collision) = match candidate {
            Ok(x) => x,
            Err(e) => {
                let code = s(&e.1["code"]);
                errors.push(issue(
                    if code == "schema_validation_failed" {
                        "level_import_invalid"
                    } else {
                        code
                    },
                    s(&e.1["message"]),
                ));
                continue;
            }
        };
        let (g, st, l) = (s(&v["game"]), s(&v["stage_id"]), s(&v["level_id"]));
        let ids = [
            if key.is_empty() {
                format!("{g}|{st}|{l}")
            } else {
                key.into()
            },
            format!("stage:{g}|{st}"),
            format!("level:{g}|{l}"),
        ];
        if let Some(prev) = seen.get(&ids[0]) {
            if prev == &v {
                duplicates += 1
            } else {
                conflicts.push(issue(
                    "level_import_conflict",
                    "Duplicate import identity has different content",
                ))
            }
            continue;
        }
        if ids[1..].iter().any(|k| seen.contains_key(k)) {
            conflicts.push(issue(
                "level_import_conflict",
                "Import entry conflicts with another entry",
            ));
            continue;
        }
        for id in ids {
            seen.insert(id, v.clone());
        }
        if collision {
            conflicts.push(issue(
                "level_import_conflict",
                "Import entry conflicts with an existing level",
            ));
            continue;
        }
        if old.is_null() {
            created += 1
        } else {
            v["level_key"] = old["level_key"].clone();
            if snapshot(old) == v {
                unchanged += 1;
                continue;
            }
            updated += 1
        }
        changes.push((old.clone(), v));
    }
    Ok(Import {
        changes,
        summary: json!({"created_count":created,"updated_count":updated,"unchanged_count":unchanged,"duplicate_count":duplicates,"error_count":errors.len(),"conflict_count":conflicts.len(),"conflicts":conflicts,"errors":errors}),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aliases() {
        assert!(boolean(Some(" ON "), false).unwrap());
        assert!(!boolean(Some("0"), true).unwrap());
        assert!(boolean(None, true).unwrap());
        let a = json!({"game":"通用","cat_one":"活动","name":"a","level_id":"1","stage_id":"1","level_key":"lvl_a","status":" archived "});
        let p = prepare(&json!([a, a]), &[]).unwrap();
        assert_eq!(p.summary["duplicate_count"], 1);
        assert_eq!(p.changes[0].1["status"], "ARCHIVED")
    }
}
