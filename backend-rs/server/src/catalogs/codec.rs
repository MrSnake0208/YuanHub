use super::*;
pub(super) fn camel(key: &str) -> String {
    let mut up = false;
    let mut out = String::new();
    for c in key.chars() {
        if c == '_' {
            up = true
        } else if up {
            out.push(c.to_ascii_uppercase());
            up = false
        } else {
            out.push(c)
        }
    }
    out
}
fn snake(key: &str) -> String {
    if key == "_id" {
        return "id".into();
    }
    if key.chars().all(|c| c.is_ascii_uppercase()) {
        return key.into();
    }
    let mut out = String::new();
    for c in key.chars() {
        if c.is_ascii_uppercase() {
            out.push('_')
        }
        out.push(c.to_ascii_lowercase())
    }
    out
}
fn encode(k: &str, v: &Value) -> Result<Bson> {
    Ok(match v {
        Value::Object(map) => {
            let mut d = Document::new();
            for (key, x) in map {
                if !x.is_null() {
                    d.insert(
                        if key == "id" {
                            "_id".into()
                        } else {
                            camel(key)
                        },
                        encode(key, x)?,
                    );
                }
            }
            d.into()
        }
        Value::Array(a) => Bson::Array(a.iter().map(|v| encode(k, v)).collect::<Result<_>>()?),
        Value::String(t) if matches!(k, "completed_on" | "date" | "excluded_dates") => {
            local_midnight(t)?.into()
        }
        Value::String(t) if k.ends_with("_at") || (k == "end_time" && t.contains('T')) => {
            DateTime::from_millis(instant(v)?.timestamp_millis()).into()
        }
        Value::Number(n) if n.is_i64() => {
            let i = n.as_i64().ok_or_else(storage)?;
            if matches!(
                k,
                "id" | "content_id"
                    | "last_id"
                    | "revision"
                    | "version"
                    | "total_points"
                    | "write_fence"
            ) {
                i.into()
            } else {
                if matches!(k, "quantity" | "target" | "at") && i32::try_from(i).is_err() {
                    i.into()
                } else {
                    i32::try_from(i).map_err(|_| storage())?.into()
                }
            }
        }
        Value::Number(n) => n.as_f64().ok_or_else(storage)?.into(),
        Value::String(t) => t.clone().into(),
        Value::Bool(b) => (*b).into(),
        Value::Null => Bson::Null,
    })
}
pub(super) fn write(v: &Value, class: &str) -> Result<Document> {
    let Bson::Document(mut d) = encode("", v)? else {
        return Err(storage());
    };
    d.insert(
        "_class",
        format!("com.lhs.share.hub.repository.entity.{class}"),
    );
    Ok(d)
}
pub(super) fn local_midnight(t: &str) -> Result<DateTime> {
    use chrono::TimeZone;
    let day = date(t)?.and_hms_opt(0, 0, 0).ok_or_else(storage)?;
    Ok(DateTime::from_millis(
        chrono::Local
            .from_local_datetime(&day)
            .earliest()
            .ok_or_else(storage)?
            .timestamp_millis(),
    ))
}
fn decode(b: Bson) -> Result<Value> {
    Ok(match b {
        Bson::Document(d) => read(d)?,
        Bson::Array(a) => Value::Array(a.into_iter().map(decode).collect::<Result<_>>()?),
        Bson::ObjectId(id) => json!(id.to_hex()),
        Bson::DateTime(dt) => json!(
            chrono::DateTime::from_timestamp_millis(dt.timestamp_millis()).ok_or_else(storage)?
        ),
        Bson::String(s) => json!(s),
        Bson::Boolean(b) => json!(b),
        Bson::Int64(n) => json!(n),
        Bson::Int32(n) => json!(n),
        Bson::Double(n) => json!(n),
        Bson::Null => Value::Null,
        _ => return Err(storage()),
    })
}
pub(super) fn read(d: Document) -> Result<Value> {
    let mut v = json!({});
    for (key, b) in d {
        if key != "_class" {
            v[snake(&key)] = if matches!(key.as_str(), "identities" | "syncedSources")
                && b.as_document().is_some()
            {
                let mut map = json!({});
                if let Bson::Document(d) = b {
                    for (k, x) in d {
                        map[k] = decode(x)?
                    }
                }
                map
            } else {
                decode(b)?
            }
        }
    }
    Ok(v)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar_and_archive_dates() {
        let d = write(
            &json!({"id":"e","start_date":"2026-12-17","version":0}),
            "ActivityCalendarEvent",
        )
        .unwrap();
        assert_eq!(d.get_str("startDate").unwrap(), "2026-12-17");
        let day = local_midnight("2026-12-17").unwrap();
        let row = read(doc! {"startDate":day,"endDate":null}).unwrap();
        assert_eq!(local_day(&row["start_date"]).unwrap(), "2026-12-17");
        assert!(local_day(&row["end_date"]).unwrap().is_null());
        let r = write(
            &json!({"completed_on":"2026-12-17","progress":1.0,"revision":2}),
            "AchievementArchive",
        )
        .unwrap();
        assert_eq!(r.get_datetime("completedOn").unwrap(), &day);
        assert_eq!(r.get_i64("revision").unwrap(), 2);
        assert_eq!(r.get_f64("progress").unwrap(), 1.0);
    }
    #[test]
    fn settings_and_counter() {
        let a=write(&json!({"id":"default","version":0,"exchange_rate":6.7,"updated_at":"2026-01-01T00:00:00Z"}),"LedgerCatalogSettings").unwrap();
        assert_eq!(a.get_i64("version").unwrap(), 0);
        assert!(a.get_datetime("updatedAt").is_ok());
        let b = write(
            &json!({"id":"counter:ru","last_id":999999}),
            "LedgerCatalogSequence",
        )
        .unwrap();
        assert_eq!(b.get_i64("lastId").unwrap(), 999999);
        assert_ne!(a.get_str("_class").unwrap(), b.get_str("_class").unwrap());
        assert_eq!(read(b).unwrap()["id"], "counter:ru");
    }
}
