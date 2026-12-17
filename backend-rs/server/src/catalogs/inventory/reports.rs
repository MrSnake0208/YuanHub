use super::*;
use base64::{
    Engine,
    engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD},
};
use mongodb::options::{Hint, ReadConcern};
fn range(c: &Command, export: bool) -> Result<Document> {
    let parse = |key: &str| -> Result<Option<Time>> {
        c.param(key)
            .filter(|s| !s.is_empty())
            .map(|s| instant(s, key))
            .transpose()
    };
    let from = parse("from")?;
    let to = parse("to")?;
    if matches!((from,to),(Some(l),Some(r)) if l>=r) {
        return Err(schema("from must be earlier than to"));
    }
    let bound = |t: Time| {
        DateTime::from_millis(
            t.timestamp_millis()
                + i64::from(export && !t.timestamp_subsec_nanos().is_multiple_of(1_000_000)),
        )
    };
    let mut q = Document::new();
    if let Some(t) = from {
        q.insert("$gte", bound(t));
    }
    if let Some(t) = to {
        q.insert("$lt", bound(t));
    }
    Ok(q)
}
fn before(at: DateTime, id: &str) -> Document {
    doc! {"$or":[{"effectiveAt":{"$lt":at}},{"effectiveAt":at,"recordId":{"$lt":id}}]}
}
fn cursor(s: &str) -> Result<Document> {
    let bad = || schema("cursor is invalid");
    let bytes = URL_SAFE_NO_PAD
        .decode(s)
        .or_else(|_| URL_SAFE.decode(s))
        .map_err(|_| bad())?;
    let (at, id) = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|s| s.split_once('\n'))
        .filter(|(_, id)| !id.trim().is_empty())
        .ok_or_else(bad)?;
    Ok(before(date(instant(at, "cursor").map_err(|_| bad())?), id))
}
fn encode(d: &Document) -> Result<String> {
    let t = time(d, "effectiveAt")?.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true);
    Ok(URL_SAFE_NO_PAD.encode(format!("{t}\n{}", text(d, "recordId")?)))
}
fn flag(c: &Command, key: &str) -> Result<bool> {
    match c
        .param(key)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "true" | "1" | "yes" | "on" => Ok(true),
        "" | "false" | "0" | "no" | "off" => Ok(false),
        _ => Err(schema("Invalid request parameter")),
    }
}
fn filters(c: &Command, a: &str) -> Result<(Document, Hint)> {
    let mut q = owner_filter(&c.user, a);
    if let Some(t) = c.entity()? {
        q.insert("entityType", t);
    }
    let time = range(c, false)?;
    if !time.is_empty() {
        q.insert("effectiveAt", time);
    }
    let bad = |s: &String| !valid_text(s, 128);
    if c.items.len() > 200
        || c.items.iter().any(bad)
        || c.param("source")
            .is_some_and(|s| s.encode_utf16().count() > 128)
        || ["record_id", "search_source"]
            .iter()
            .filter_map(|k| c.param(k))
            .any(|s| !valid_text(s, 128))
    {
        return Err(schema("Invalid record filters"));
    }
    if let Some(id) = c.param("record_id") {
        q.insert("recordId", id);
    }
    if let Some(source) = c.param("source") {
        if source.is_empty() {
            q.insert("acquisitionChannel", doc! {"$in":[null,""]});
        } else {
            q.insert("acquisitionChannel", source);
        }
    }
    let mut and = Vec::new();
    let linked = "^(upgrade_|reset_)";
    match c.param("kind") {
        None => (),
        Some("gain") => {
            q.insert("recordType", REWARD);
        }
        Some("count") => {
            q.insert("recordType", SNAPSHOT);
        }
        Some("delta") => {
            q.insert(
                "recordType",
                doc! {"$in":[REWARD,"consumption_delta","resource_delta"]},
            );
        }
        Some("use") => {
            q.extend(
                doc! {"recordType":"resource_delta","transactionId":{"$not":{"$regex":linked}}},
            );
        }
        Some("grow") => and.push(doc! {"$or":[
            {"recordType":"consumption_delta"},
            {"recordType":"resource_delta","transactionId":{"$regex":linked}}
        ]}),
        _ => return Err(schema("Invalid record kind")),
    }
    let items = doc! {"entries.id":{"$in":c.items.clone()}};
    if let Some(search) = c.param("search_source") {
        let pattern = format!("\\Q{}\\E", search.replace("\\E", "\\E\\\\E\\Q"));
        let channel = doc! {"acquisitionChannel":{"$regex":pattern,"$options":"i"}};
        and.push(if c.items.is_empty() {
            channel
        } else {
            doc! {"$or":[channel,items]}
        });
    } else if !c.items.is_empty() {
        q.extend(items);
    }
    if !and.is_empty() {
        q.insert("$and", and);
    }
    let index = if c.param("record_id").is_some() {
        "idx_user_account_record_unique"
    } else if c.items.len() == 1 && c.param("search_source").is_none() {
        "idx_inventory_record_entry_page"
    } else if c.param("kind") == Some("count") && c.entity()?.is_some() {
        "idx_inventory_snapshot_previous"
    } else {
        "idx_inventory_record_page"
    };
    Ok((q, Hint::Name(index.into())))
}
impl Catalogs {
    pub(super) async fn page(&self, c: &Command, a: &str) -> Result<Value> {
        let limit = c
            .param("limit")
            .filter(|s| !s.is_empty())
            .unwrap_or("50")
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=100).contains(n))
            .ok_or_else(|| schema("limit must be between 1 and 100"))?;
        let details = flag(c, "details")?;
        let (mut q, hint) = filters(c, a)?;
        let rows = self.rows(LOG);
        let total = if flag(c, "include_total")? && c.param("cursor").is_none() {
            Some(
                rows.count_documents(q.clone())
                    .hint(hint.clone())
                    .await
                    .map_err(failure)?,
            )
        } else {
            None
        };
        if let Some(token) = c.param("cursor") {
            q.extend(cursor(token)?);
        }
        let mut cur = rows
            .find(q)
            .sort(doc! {"effectiveAt":-1,"recordId":-1})
            .limit(limit as i64 + 1)
            .hint(hint)
            .await
            .map_err(failure)?;
        let mut page = vec![];
        while cur.advance().await.map_err(failure)? {
            page.push(cur.deserialize_current().map_err(discard)?);
        }
        let next = if page.len() > limit {
            page.pop();
            Some(encode(&page[limit - 1])?)
        } else {
            None
        };
        let mut items = vec![];
        for d in page {
            let mut previous = None;
            let mut pair = None;
            let kind = text(&d, "recordType")?;
            let t = text(&d, "entityType")?;
            if details && kind == SNAPSHOT {
                let mut prev = scoped(&c.user, a, doc! {"recordType":SNAPSHOT,"entityType":t});
                prev.extend(before(
                    date(time(&d, "effectiveAt")?),
                    text(&d, "recordId")?,
                ));
                let index = if let Some(v) =
                    string(&d, "acquisitionChannel")?.filter(|s| !s.trim().is_empty())
                {
                    prev.insert("acquisitionChannel", v);
                    "idx_inventory_snapshot_channel_previous"
                } else {
                    "idx_inventory_snapshot_previous"
                };
                previous = rows
                    .find_one(prev)
                    .sort(doc! {"effectiveAt":-1,"recordId":-1})
                    .hint(Hint::Name(index.into()))
                    .await
                    .map_err(failure)?;
            }
            if details
                && let Some(link) =
                    string(&d, "transactionId")?.filter(|s| s.starts_with("upgrade_"))
                && matches!(kind, "consumption_delta" | "resource_delta")
            {
                let (id, other) = if kind == "consumption_delta" {
                    (format!("upgrade:{link}:undo:{t}"), "resource_delta")
                } else {
                    (format!("upgrade:{link}:{t}"), "consumption_delta")
                };
                if rows
                    .find_one(scoped(
                        &c.user,
                        a,
                        doc! {"recordId":&id,"transactionId":link,"recordType":other},
                    ))
                    .await
                    .map_err(failure)?
                    .is_some()
                {
                    pair = Some(id)
                }
            }
            items.push(dto(&d, previous.as_ref(), pair)?);
        }
        Ok(json!({"items":items,"next_cursor":next,"total":total}))
    }
    pub(in crate::catalogs) async fn acquired(&self, c: &Command, a: &str) -> Result<Value> {
        let t = c
            .entity()?
            .ok_or_else(|| schema("Missing query parameter: entity_type"))?;
        let zone = if c.op == ByDay {
            Some(c.require("timezone")?)
        } else {
            None
        };
        let (from, to) = if let Some(z) = zone {
            (
                day_start(c.require("from_date")?, z)?,
                day_start(c.require("to_date")?, z)?,
            )
        } else {
            (
                instant(c.require("from")?, "from")?,
                instant(c.require("to")?, "to")?,
            )
        };
        if from >= to {
            return Err(schema("from must be earlier than to"));
        }
        let q = scoped(
            &c.user,
            a,
            doc! {"entityType":t,"recordType":REWARD,"effectiveAt":{"$gte":date(from),"$lt":date(to)}},
        );
        let mut pipeline = vec![doc! {"$match":q}, doc! {"$unwind":"$entries"}];
        let mut group = doc! {"_id":"$entries.id","count":{"$sum":"$entries.count"}};
        let mut result = json!({"account_id":a,"entity_type":t,"from":from,"to":to});
        if let Some(z) = zone {
            result["timezone"] = json!(z);
            pipeline.push(doc! {"$match":{"entries.count":{"$gt":0}}});
            group.insert("days",doc!{"$addToSet":{"$dateToString":{"format":"%Y-%m-%d","date":"$effectiveAt","timezone":if z=="Z"{"UTC"}else{z}}}});
        }
        pipeline.push(doc! {"$group":group});
        let mut cur = self.rows(LOG).aggregate(pipeline).await.map_err(failure)?;
        let mut counts = json!({});
        while cur.advance().await.map_err(failure)? {
            let d: Document = cur.deserialize_current().map_err(discard)?;
            let count = number(&d, "count")?;
            counts[text(&d, "_id")?] = if zone.is_some() {
                json!({"acquired":count,"active_days":d.get_array("days").map_err(discard)?.len()})
            } else {
                json!(count)
            };
        }
        result[if zone.is_some() { "items" } else { "acquired" }] = counts;
        Ok(result)
    }
    pub(super) async fn inventory_export(&self, c: &Command) -> Result<Value> {
        let rewards = match c.param("include") {
            None | Some("" | "current") => false,
            Some("current,rewards") => true,
            _ => return Err(schema("include must be current or current,rewards")),
        };
        let interval = range(c, true)?;
        let u = &c.user;
        let query = match (c.param("account_id"), c.param("scope")) {
            (Some(a), None) => owner_filter(u, a),
            (None, Some("all")) => doc! {"userId":u,"$expr":{"$eq":["$userId",{"$literal":u}]}},
            _ => {
                return Err(schema(
                    "Exactly one of account_id or scope=all must be provided",
                ));
            }
        };
        let mut tx = self.db.client().start_session().await.map_err(failure)?;
        tx.start_transaction()
            .read_concern(ReadConcern::snapshot())
            .await
            .map_err(failure)?;
        let mut cur = self
            .rows("sub_accounts")
            .find(query)
            .sort(doc! {"createdAt":1})
            .session(&mut tx)
            .await
            .map_err(failure)?;
        let mut accounts = vec![];
        while let Some(row) = cur.next(&mut tx).await {
            let d = row.map_err(failure)?;
            accounts.push((
                text(&d, "accountId")?.to_owned(),
                text(&d, "name")?.to_owned(),
            ));
        }
        if accounts.is_empty() {
            return Err(if c.param("account_id").is_some() {
                missing()
            } else {
                schema("No inventory accounts are available to export")
            });
        }
        let at = Utc::now();
        let export = Uuid::new_v4();
        let mut records = vec![];
        for (a, _) in &accounts {
            for t in ["item", "agent"] {
                let stock = self.load_stock(u, a, t, &mut tx).await?;
                let entries = stock
                    .entries
                    .iter()
                    .map(|(id, b)| json!({"id":id,"count":b.count}))
                    .collect::<Vec<_>>();
                records.push(json!({
                    "account_id":a, "record_id":format!("myshare:export:{export}:{a}:{t}"),
                    "record_type":SNAPSHOT, "entity_type":t, "acquisition_channel":"背包",
                    "effective_at":at, "snapshot_scope":"full", "entries":entries
                }));
            }
        }
        if rewards {
            for (a, _) in &accounts {
                let mut q = scoped(u, a, doc! {"recordType":REWARD});
                if !interval.is_empty() {
                    q.insert("effectiveAt", interval.clone());
                }
                let mut cur = self
                    .rows(LOG)
                    .find(q)
                    .sort(doc! {"effectiveAt":1})
                    .session(&mut tx)
                    .await
                    .map_err(failure)?;
                while let Some(row) = cur.next(&mut tx).await {
                    let r = record(&row.map_err(failure)?)?;
                    if r.effective_at > at {
                        return Err(err(
                            409,
                            "export_reward_in_future",
                            "奖励发生时间晚于本次库存快照，请核对流水时间或稍后重新导出",
                        )
                        .at(&r.record_id, None));
                    }
                    records.push(json!(r));
                }
            }
        }
        let version = self.public_items().await?["catalog_version"].clone();
        tx.commit_transaction().await.map_err(failure)?;
        Ok(json!({
            "format":"myshare-inventory-exchange", "version":2, "exported_at":at,
            "catalog_version":version, "producer":{"platform":"myshare"},
            "accounts":accounts.iter().map(|(id,name)|json!({"id":id,"name":name})).collect::<Vec<_>>(),
            "records":records
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_and_export_submillisecond_bounds() {
        let d = doc! {"effectiveAt":DateTime::from_millis(100),"recordId":"a\nb"};
        assert_eq!(
            cursor(&encode(&d).unwrap()).unwrap(),
            before(DateTime::from_millis(100), "a\nb")
        );
        let c = Command {
            op: Export,
            user: "u".into(),
            id: String::new(),
            entry: String::new(),
            query: HashMap::from([
                ("from".into(), "1970-01-01T00:00:00.001001Z".into()),
                ("to".into(), "1970-01-01T00:00:00.003Z".into()),
            ]),
            items: vec![],
            body: Value::Null,
            file: None,
        };
        assert_eq!(
            range(&c, true).unwrap(),
            doc! {"$gte":DateTime::from_millis(2),"$lt":DateTime::from_millis(3)}
        );
    }
}
