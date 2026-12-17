use super::*;
use mongodb::{IndexModel, options::IndexOptions};
pub(super) fn class(name: &str) -> String {
    format!("com.lhs.share.hub.repository.entity.{name}")
}
pub(super) fn date(t: Time) -> DateTime {
    DateTime::from_millis(t.timestamp_millis())
}
pub(super) fn time(d: &Document, k: &str) -> Result<Time> {
    Time::from_timestamp_millis(d.get_datetime(k).map_err(discard)?.timestamp_millis())
        .ok_or_else(storage)
}
pub(super) fn text<'a>(d: &'a Document, k: &str) -> Result<&'a str> {
    d.get_str(k).map_err(discard)
}
pub(super) fn number(d: &Document, k: &str) -> Result<i64> {
    d.get_i64(k)
        .or_else(|_| d.get_i32(k).map(i64::from))
        .map_err(discard)
}
pub(super) fn opt<T>(
    d: &Document,
    k: &str,
    read: impl FnOnce(&Document, &str) -> Result<T>,
) -> Result<Option<T>> {
    match d.get(k) {
        None | Some(Bson::Null) => Ok(None),
        _ => read(d, k).map(Some),
    }
}
pub(super) fn string(d: &Document, k: &str) -> Result<Option<String>> {
    opt(d, k, |d, k| text(d, k).map(str::to_owned))
}
pub(super) fn stock(d: &Document) -> Result<Stock> {
    let mut s = Stock {
        full: opt(d, "fullBaselineAt", time)?,
        updated: Some(time(d, "updatedAt")?),
        ..Stock::default()
    };
    if d.contains_key("entries") {
        for (id, v) in d.get_document("entries").map_err(discard)? {
            let b = v.as_document().ok_or_else(storage)?;
            s.entries.insert(
                id.clone(),
                Balance {
                    count: opt(b, "count", number)?.unwrap_or(0),
                    listed_baseline_at: opt(b, "listedBaselineAt", time)?,
                },
            );
        }
    }
    Ok(s)
}
pub(super) fn stock_doc(u: &str, a: &str, t: &str, s: &Stock) -> Result<Document> {
    let mut entries = Document::new();
    for (id, b) in &s.entries {
        if id.contains(['.', '\0']) || id.starts_with('$') {
            return Err(storage());
        }
        let mut row = doc! {"count":b.count};
        if let Some(t) = b.listed_baseline_at {
            row.insert("listedBaselineAt", date(t));
        }
        entries.insert(id, row);
    }
    let mut d = doc! {"_id":format!("{u}:{a}:{t}"),"userId":u,"accountId":a,"entityType":t,"entries":entries,"updatedAt":date(s.updated.ok_or_else(storage)?),"_class":class("InventoryCurrent")};
    if let Some(t) = s.full {
        d.insert("fullBaselineAt", date(t));
    }
    Ok(d)
}
pub(super) fn entries_doc(entries: &[Entry]) -> Vec<Document> {
    entries
        .iter()
        .map(|e| {
            let mut d = doc! {"id":&e.id,"count":e.count};
            if let Some(n) = &e.name {
                d.insert("name", n);
            }
            if let Some(n) = e.original {
                d.insert("originalCount", n);
            }
            d
        })
        .collect()
}
pub(in crate::catalogs) fn record_doc(
    u: &str,
    r: &Record,
    p: &Producer,
    effect: &str,
    received: Time,
) -> Document {
    let mut producer = doc! {"platform":&p.platform};
    if let Some(v) = &p.version {
        producer.insert("version", v);
    }
    let mut d = doc! {
        "userId":u, "accountId":&r.account_id, "recordId":&r.record_id,
        "recordType":&r.record_type, "entityType":&r.entity_type,
        "effectiveAt":date(r.effective_at), "receivedAt":date(received),
        "producer":producer, "entries":entries_doc(&r.entries),
        "stockEffect":effect, "_class":class("InventoryRecord")
    };
    if let Some(s) = &r.acquisition_channel {
        d.insert("acquisitionChannel", s);
    }
    if let Some(n) = r.stamina_cost {
        d.insert("staminaCost", n);
    }
    if let Some(s) = &r.snapshot_scope {
        d.insert("snapshotScope", s);
    }
    d
}
pub(super) fn record(d: &Document) -> Result<Record> {
    let mut entries = vec![];
    for v in d.get_array("entries").map_err(discard)? {
        let e = v.as_document().ok_or_else(storage)?;
        entries.push(Entry {
            id: text(e, "id")?.into(),
            name: string(e, "name")?,
            count: number(e, "count")?,
            original: opt(e, "originalCount", number)?,
        });
    }
    Ok(Record {
        account_id: text(d, "accountId")?.into(),
        record_id: text(d, "recordId")?.into(),
        record_type: text(d, "recordType")?.into(),
        entity_type: text(d, "entityType")?.into(),
        acquisition_channel: string(d, "acquisitionChannel")?,
        stamina_cost: opt(d, "staminaCost", number)?,
        effective_at: time(d, "effectiveAt")?,
        snapshot_scope: string(d, "snapshotScope")?,
        entries,
    })
}
pub(super) fn dto(
    d: &Document,
    previous: Option<&Document>,
    paired: Option<String>,
) -> Result<Value> {
    let r = record(d)?;
    let prior = previous.map(record).transpose()?;
    let counts: HashMap<_, _> = prior
        .iter()
        .flat_map(|p| p.entries.iter())
        .map(|e| (&e.id, e.count))
        .collect();
    Ok(json!({
        "account_id":r.account_id, "record_id":r.record_id,
        "record_type":r.record_type, "entity_type":r.entity_type,
        "acquisition_channel":r.acquisition_channel, "stamina_cost":r.stamina_cost,
        "effective_at":r.effective_at, "received_at":time(d,"receivedAt")?,
        "stock_effect":string(d,"stockEffect")?.as_deref().unwrap_or(APPLIED),
        "transaction_id":string(d,"transactionId")?,
        "entries":r.entries.iter().map(|e|e.dto(counts.get(&e.id).copied())).collect::<Vec<_>>(),
        "resource_revision":opt(d,"resourceRevision",number)?,
        "snapshot_scope":r.snapshot_scope, "paired_record_id":paired,
        "previous_snapshot_at":prior.map(|p|p.effective_at)
    }))
}
impl Catalogs {
    pub(in crate::catalogs) async fn inventory_indexes(&self) -> Result<()> {
        for (table, name, keys, unique) in [
            (
                DELIVERIES,
                "idx_mail_delivery_day",
                doc! {"userId":1,"accountId":1,"type":1,"day":1},
                true,
            ),
            (
                MAIL_HISTORY,
                "idx_mailbox_history_version",
                doc! {"userId":1,"accountId":1,"version":1},
                true,
            ),
            (
                MAIL_HISTORY,
                "idx_mailbox_history_time",
                doc! {"userId":1,"accountId":1,"effectiveAt":1,"version":1},
                false,
            ),
            (
                STOCK,
                "idx_user_account_entity",
                doc! {"userId":1,"accountId":1,"entityType":1},
                true,
            ),
            (
                LOG,
                "idx_user_account_record_unique",
                doc! {"userId":1,"accountId":1,"recordId":1},
                true,
            ),
            (
                LOG,
                "idx_user_account_effective",
                doc! {"userId":1,"accountId":1,"effectiveAt":1},
                false,
            ),
            (
                LOG,
                "idx_user_account_type_effective",
                doc! {"userId":1,"accountId":1,"recordType":1,"effectiveAt":1},
                false,
            ),
            (
                LOG,
                "idx_user_account_entity_effective",
                doc! {"userId":1,"accountId":1,"entityType":1,"effectiveAt":1},
                false,
            ),
            (
                LOG,
                "idx_inventory_record_page",
                doc! {"userId":1,"accountId":1,"effectiveAt":-1,"recordId":-1},
                false,
            ),
            (
                LOG,
                "idx_inventory_record_entry_page",
                doc! {"userId":1,"accountId":1,"entries.id":1,"effectiveAt":-1,"recordId":-1},
                false,
            ),
            (
                LOG,
                "idx_inventory_snapshot_previous",
                doc! {"userId":1,"accountId":1,"entityType":1,"recordType":1,"effectiveAt":-1,"recordId":-1},
                false,
            ),
            (
                LOG,
                "idx_inventory_snapshot_channel_previous",
                doc! {"userId":1,"accountId":1,"entityType":1,"acquisitionChannel":1,"effectiveAt":-1,"recordId":-1},
                false,
            ),
            (
                TRASH,
                "idx_deleted_user_account_record",
                doc! {"userId":1,"accountId":1,"recordId":1},
                true,
            ),
            (
                REV,
                "idx_inventory_revision_owner_unique",
                doc! {"userId":1,"accountId":1},
                true,
            ),
            (
                FAV,
                "idx_account_agent_favorite_unique",
                doc! {"accountId":1,"agentId":1},
                true,
            ),
            (
                ITEMS,
                "idx_catalog_entity_unique",
                doc! {"entityType":1,"entityId":1},
                true,
            ),
        ] {
            let mut options = IndexOptions::builder()
                .name(name.to_string())
                .unique(unique)
                .build();
            if name == "idx_inventory_snapshot_channel_previous" {
                options.partial_filter_expression = Some(doc! {"recordType":SNAPSHOT});
            }
            // Spring also indexes InventoryDeletedRecord.record. It prefixes keys
            // and names, but leaves the annotation's partial filter unchanged.
            if table == LOG {
                let nested = keys
                    .iter()
                    .map(|(key, value)| (format!("record.{key}"), value.clone()))
                    .collect::<Document>();
                let mut backup = options.clone();
                backup.name = Some(format!("record.{name}"));
                self.rows(TRASH)
                    .create_index(IndexModel::builder().keys(nested).options(backup).build())
                    .await
                    .map_err(failure)?;
            }
            self.rows(table)
                .create_index(IndexModel::builder().keys(keys).options(options).build())
                .await
                .map_err(failure)?;
        }
        for table in [STOCK, LOG, TRASH, FAV, ITEMS] {
            let key = match table {
                ITEMS => "entityType",
                TRASH => "record.userId",
                _ => "userId",
            };
            let mut keys = Document::new();
            keys.insert(key, 1);
            self.rows(table)
                .create_index(
                    IndexModel::builder()
                        .keys(keys)
                        .options(IndexOptions::builder().name(key.to_string()).build())
                        .build(),
                )
                .await
                .map_err(failure)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kotlin_bson_and_wire_are_separate() {
        let at = Time::from_timestamp_millis(123).unwrap();
        let r = Record {
            account_id: "a".into(),
            record_id: "r".into(),
            record_type: SNAPSHOT.into(),
            entity_type: "agent".into(),
            acquisition_channel: None,
            stamina_cost: None,
            effective_at: at,
            snapshot_scope: Some("listed".into()),
            entries: vec![Entry {
                id: "x".into(),
                count: 4,
                name: None,
                original: Some(2),
            }],
        };
        let mut d = record_doc(
            "u",
            &r,
            &Producer {
                platform: "local".into(),
                version: None,
            },
            APPLIED,
            at,
        );
        d.insert("resourceRequestIdentity", "private");
        assert_eq!(d.get_str("_class").unwrap(), class("InventoryRecord"));
        let e = d.get_array("entries").unwrap()[0].as_document().unwrap();
        assert_eq!(e.get_i64("count").unwrap(), 4);
        assert_eq!(e.get_str("id").unwrap(), "x");
        assert!(!e.contains_key("_id"));
        assert!(!d.contains_key("staminaCost"));
        let decoded = record(&d).unwrap();
        assert_eq!(decoded.entries[0].original, Some(2));
        assert_eq!(decoded.effective_at, at);
        let v = dto(&d, None, None).unwrap();
        assert_eq!(v["entries"][0]["corrected"], true);
        assert_eq!(v.get("transaction_id"), Some(&Value::Null));
        assert!(!v.to_string().contains("private"));
        assert!(
            !json!(decoded)["entries"][0]
                .as_object()
                .unwrap()
                .contains_key("original_count")
        );
        let mut s = Stock::default();
        s.apply(&r, &HashSet::new(), false, at).unwrap();
        let current = stock_doc("u", "a", "agent", &s).unwrap();
        assert_eq!(current.get_str("_id").unwrap(), "u:a:agent");
        assert!(!current.contains_key("fullBaselineAt"));
        assert_eq!(
            stock(&current).unwrap().entries["x"].listed_baseline_at,
            Some(at)
        );
    }
}
