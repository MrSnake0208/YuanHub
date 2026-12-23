use super::{Catalogs, owner_filter};
use chrono::NaiveDate;
use mongodb::bson::{Bson, DateTime, Document, doc};
use serde_json::{Value, json};
use std::collections::HashMap;
use yuanhub_application::yearreview::*;

#[async_trait::async_trait]
impl Statistics for Catalogs {
    async fn operators(&self, s: &Scope<'_>) -> Read<Value> {
        self.annual_operators(s.user, s.id, s.game)
            .await
            .map_err(unavailable)
    }
    async fn hearts(&self, s: &Scope<'_>) -> Read<Value> {
        let mut rows = self.rows("operator_catalog")
            .find(doc! {})
            .projection(doc! {"_id":0,"operatorId":1,"rarity":1})
            .await
            .map_err(unavailable)?;
        let mut catalog = Vec::new();
        while rows.advance().await.map_err(unavailable)? {
            let row = rows.deserialize_current().map_err(unavailable)?;
            if let (Ok(id), Ok(rarity)) = (row.get_str("operatorId"), number(&row, "rarity")) {
                catalog.push((id.to_owned(), rarity));
            }
        }
        let mut hearts = Hearts::new(catalog.into_iter());
        self.replay_inventory(s, "agent", |c, undo| hearts.push(c, undo)).await?;
        Ok(hearts.finish())
    }
    async fn draws(&self, s: &Scope<'_>) -> Read<(Value, Read<Value>)> {
        self.annual_draws(s).await
    }
}
fn unavailable<T>(_: T) -> Unavailable {
    Unavailable
}
fn owner(s: &Scope<'_>, extra: Document) -> Document {
    let mut q = owner_filter(s.user, s.id);
    q.extend(extra);
    q
}
fn range(s: &Scope<'_>) -> Document {
    doc! {"$gte":DateTime::from_millis(s.period.start),"$lt":DateTime::from_millis(s.period.until)}
}
fn instant(row: &Document, key: &str) -> Read<chrono::DateTime<chrono::Utc>> {
    let t = row
        .get_datetime(key)
        .map_err(unavailable)?
        .timestamp_millis();
    chrono::DateTime::from_timestamp_millis(t).ok_or(Unavailable)
}
fn day(row: &Document, key: &str) -> Read<NaiveDate> {
    Ok(date(instant(row, key)?))
}
fn number(row: &Document, key: &str) -> Read<i64> {
    row.get_i64(key)
        .or_else(|_| row.get_i32(key).map(i64::from))
        .map_err(unavailable)
}
fn entries(row: &Document) -> Read<Vec<(String, i64)>> {
    row.get_array("entries")
        .map_err(unavailable)?
        .iter()
        .map(|v| {
            let e = v.as_document().ok_or(Unavailable)?;
            Ok((
                e.get_str("id").map_err(unavailable)?.into(),
                number(e, "count")?,
            ))
        })
        .collect()
}
fn optional(row: &Document, key: &str) -> Read<Option<String>> {
    match row.get(key) {
        None | Some(Bson::Null) => Ok(None),
        Some(Bson::String(v)) => Ok(Some(v.clone())),
        _ => Err(Unavailable),
    }
}
fn change(row: Document) -> Read<Change> {
    Ok(Change {
        effective_at: instant(&row, "effectiveAt")?,
        kind: row.get_str("recordType").map_err(unavailable)?.into(),
        record: row.get_str("recordId").map_err(unavailable)?.into(),
        transaction: optional(&row, "transactionId")?,
        channel: optional(&row, "acquisitionChannel")?.unwrap_or_default(),
        identity: optional(&row, "resourceRequestIdentity")?.unwrap_or_default(),
        entries: entries(&row)?,
    })
}
impl Catalogs {
    async fn replay_inventory(
        &self,
        s: &Scope<'_>,
        entity: &str,
        mut apply: impl FnMut(&Change, Option<i64>) -> Read<()>,
    ) -> Read<()> {
        let mut q = owner(s, doc! {
            "entityType":entity, "effectiveAt":range(s),
            "recordType":{"$in":["reward_delta","consumption_delta","resource_delta","stock_snapshot"]}
        });
        let entries = if entity == "item" {
            q.insert("entries.id", "baijinbi");
            doc! {"$filter":{"input":"$entries","as":"entry",
                "cond":{"$in":["$$entry.id",["baijinbi","fuchuan","tianjifuchuan"]]}}}
        } else {
            doc! {"$map":{"input":"$entries","as":"entry",
                "in":{"id":"$$entry.id","count":"$$entry.count"}}}
        };
        let mut cursor = self.rows("inventory_records")
            .aggregate([
                doc! {"$match":q},
                doc! {"$project":{
                    "_id":0,"recordId":1,"recordType":1,"transactionId":1,"acquisitionChannel":1,
                    "resourceRequestIdentity":1,"effectiveAt":1,"receivedAt":1,
                    "snapshot":{"$eq":["$recordType","stock_snapshot"]},
                    "revision":{"$ifNull":["$resourceRevision",0]},
                    "entries":entries
                }},
                doc! {"$sort":{"effectiveAt":1,"snapshot":1,"revision":1,"receivedAt":1,"recordId":1}},
            ])
            .allow_disk_use(true)
            .batch_size(256)
            .await
            .map_err(unavailable)?;
        let mut batch = Vec::with_capacity(256);
        loop {
            batch.clear();
            while batch.len() < 256 && cursor.advance().await.map_err(unavailable)? {
                batch.push(change(cursor.deserialize_current().map_err(unavailable)?)?);
            }
            if batch.is_empty() {
                return Ok(());
            }
            let undone = self.undone_upgrades(s, &batch).await?;
            for c in &batch {
                apply(c, c.transaction.as_ref().and_then(|tx| undone.get(tx)).copied())?;
            }
        }
    }
    async fn undone_upgrades(&self, s: &Scope<'_>, batch: &[Change]) -> Read<HashMap<String, i64>> {
        let ids: Vec<_> = batch
            .iter()
            .filter(|c| c.kind == "consumption_delta")
            .filter_map(|c| {
                c.transaction
                    .as_deref()
                    .filter(|id| id.starts_with("upgrade_"))
            })
            .collect();
        let mut undone = HashMap::new();
        if !ids.is_empty() {
            let q = owner(s, doc! {"_id":{"$in":ids},"undoneAt":{"$ne":null}});
            let mut cursor = self
                .rows("operator_upgrade_transaction")
                .find(q)
                .projection(doc! {"_id":1,"undoneAt":1})
                .batch_size(256)
                .await
                .map_err(unavailable)?;
            while cursor.advance().await.map_err(unavailable)? {
                let row = cursor.deserialize_current().map_err(unavailable)?;
                undone.insert(
                    row.get_str("_id").map_err(unavailable)?.to_owned(),
                    row.get_datetime("undoneAt").map_err(unavailable)?.timestamp_millis(),
                );
            }
        }
        Ok(undone)
    }
    async fn pool_ids(&self, s: &Scope<'_>) -> Read<Vec<String>> {
        let mut ids = vec![];
        let q = owner(s, doc! {"gameSnapshot":s.game});
        let Some(row) = self
            .rows("recruitment_archives")
            .find_one(q)
            .projection(
                doc! {"pools.poolId":1,"pools.snapshot.game":1,"pools.mappedSnapshot.game":1},
            )
            .await
            .map_err(unavailable)?
        else {
            return Ok(ids);
        };
        if !row.contains_key("pools") {
            return Ok(ids);
        }
        for pool in row.get_array("pools").map_err(unavailable)? {
            let p = pool.as_document().ok_or(Unavailable)?;
            let key = match p.get("mappedSnapshot") {
                None | Some(Bson::Null) => "snapshot",
                _ => "mappedSnapshot",
            };
            if p.get_document(key)
                .map_err(unavailable)?
                .get_str("game")
                .map_err(unavailable)?
                == s.game
            {
                ids.push(p.get_str("poolId").map_err(unavailable)?.into())
            }
        }
        Ok(ids)
    }
    async fn daily(
        &self,
        s: &Scope<'_>,
        records: &mut Records,
        module: usize,
        table: &str,
        time: &str,
        mut filter: Document,
    ) -> Read<()> {
        filter.insert(time, range(s));
        if let Some(mut operations) = Operations::for_collection(table) {
            let mut cursor = self.rows(table)
                .aggregate([
                    doc! {"$match":owner(s, filter)},
                    doc! {"$project":{"_id":0, (time):1}},
                    doc! {"$sort":{(time):1}},
                ])
                .allow_disk_use(true)
                .batch_size(256)
                .await
                .map_err(unavailable)?;
            while cursor.advance().await.map_err(unavailable)? {
                let at = instant(&cursor.deserialize_current().map_err(unavailable)?, time)?;
                if operations.starts(at) {
                    records.push(module, date(at), 1)?;
                }
            }
            return Ok(());
        }
        let key = doc! {"$dateToString":{"date":format!("${time}"),"format":"%Y-%m-%d","timezone":"Asia/Shanghai"}};
        let mut cursor = self
            .rows(table)
            .aggregate([
                doc! {"$match":owner(s,filter)},
                doc! {"$group":{"_id":key,"n":{"$sum":1}}},
            ])
            .batch_size(256)
            .await
            .map_err(unavailable)?;
        while cursor.advance().await.map_err(unavailable)? {
            let row = cursor.deserialize_current().map_err(unavailable)?;
            records.push(
                module,
                row.get_str("_id")
                    .map_err(unavailable)?
                    .parse()
                    .map_err(unavailable)?,
                number(&row, "n")?,
            )?;
        }
        Ok(())
    }
}
#[async_trait::async_trait]
impl Store for Catalogs {
    async fn account(&self, user: &str, id: &str) -> Read<Option<(String, String)>> {
        self.rows("sub_accounts")
            .find_one(owner_filter(user, id))
            .projection(doc! {"name":1,"game":1})
            .await
            .map_err(unavailable)?
            .map(|row| {
                Ok((
                    row.get_str("name").map_err(unavailable)?.into(),
                    optional(&row, "game")?.unwrap_or_else(|| "代号鸢".into()),
                ))
            })
            .transpose()
    }
    async fn journey(&self, s: &Scope<'_>) -> Read<Value> {
        let q = doc! {"userId":s.user,"$expr":{"$eq":["$userId",{"$literal":s.user}]},"accountId":{"$ne":null},"createdAt":{"$ne":null}};
        let Some(row) = self
            .rows("sub_accounts")
            .find_one(q)
            .projection(doc! {"createdAt":1})
            .sort(doc! {"createdAt":1})
            .await
            .map_err(unavailable)?
        else {
            return Ok(Value::Null);
        };
        let first = day(&row, "createdAt")?;
        if first > s.period.through {
            return Ok(Value::Null);
        }
        Ok(json!({"start_date":first,"days":(s.period.through-first).num_days()}))
    }
    async fn records(&self, s: &Scope<'_>) -> Read<Value> {
        let ids = self.pool_ids(s).await?;
        let mut records = Records::default();
        for (module, table, time, filter) in [
            (
                0,
                "inventory_records",
                "receivedAt",
                doc! {"recordType":{"$in":["stock_snapshot","reward_delta","resource_delta"]},"transactionId":null},
            ),
            (
                2,
                "operator_records",
                "receivedAt",
                doc! {"game":s.game,"recordType":"operator_snapshot"},
            ),
            (
                2,
                "operator_v3_import_records",
                "importedAt",
                doc! {"game":s.game},
            ),
            (
                2,
                "operator_correction_records",
                "createdAt",
                doc! {"game":s.game,"reason":"manual_correction"},
            ),
            (
                2,
                "operator_upgrade_transaction",
                "createdAt",
                doc! {"undoneAt":null,"undoSnapshot.game":s.game,"dimension":{"$in":["level","elite","huaji","awakening"]}},
            ),
            (
                1,
                "recruitment_sync_batches",
                "committedAt",
                doc! {"game":s.game,"originalBatchId":null,"undoBatchId":null},
            ),
        ] {
            self.daily(s, &mut records, module, table, time, filter)
                .await?
        }
        let mut imports = HashMap::new();
        for (table, mut active) in [
            (
                "recruitment_events",
                doc! {"poolSnapshot.game":s.game,"deletedAt":null},
            ),
            (
                "recruitment_batches",
                doc! {"poolId":{"$in":ids},"deletedAt":null},
            ),
        ] {
            let mut manual = active.clone();
            manual.insert("importBatchId", Bson::Null);
            if table == "recruitment_events" {
                manual.extend(doc! {"batchId":null,"source":"manual"})
            }
            self.daily(s, &mut records, 1, table, "createdAt", manual)
                .await?;
            active.extend(doc! {"importedAt":range(s),"importBatchId":{"$regex":"^import_"}});
            let mut cursor = self
                .rows(table)
                .aggregate([
                    doc! {"$match":owner(s,active)},
                    doc! {"$group":{"_id":"$importBatchId","at":{"$min":"$importedAt"}}},
                ])
                .batch_size(256)
                .await
                .map_err(unavailable)?;
            while cursor.advance().await.map_err(unavailable)? {
                let row = cursor.deserialize_current().map_err(unavailable)?;
                imports.insert(
                    row.get_str("_id").map_err(unavailable)?.to_owned(),
                    day(&row, "at")?,
                );
                if imports.len() > 100_000 {
                    return Err(Unavailable);
                }
            }
        }
        for d in imports.into_values() {
            records.push(1, d, 1)?
        }
        Ok(records.finish())
    }
    async fn snapshot(&self, s: &Scope<'_>) -> Read<Value> {
        let q = owner(
            s,
            doc! {"entityType":"item","recordType":"stock_snapshot","effectiveAt":{"$lt":DateTime::from_millis(s.period.until)},"entries.id":"baijinbi"},
        );
        let Some(row) = self
            .rows("inventory_records")
            .find_one(q)
            .sort(doc! {"effectiveAt":-1,"recordId":-1})
            .projection(doc! {"effectiveAt":1,"entries":{"$elemMatch":{"id":"baijinbi"}}})
            .await
            .map_err(unavailable)?
        else {
            return Ok(Value::Null);
        };
        let at = instant(&row, "effectiveAt")?;
        let mut balance = CoinBalance::new(at, entries(&row)?.first().ok_or(Unavailable)?.1)?;
        let mut cursor = self.rows("inventory_records")
            .find(owner(s, doc! {
                "entityType":"item","entries.id":"baijinbi",
                "recordType":{"$in":["reward_delta","resource_delta","consumption_delta"]},
                "effectiveAt":{"$gt":DateTime::from_millis(at.timestamp_millis()),"$lt":DateTime::from_millis(s.period.until)}
            }))
            .projection(doc! {"effectiveAt":1,"recordType":1,"entries":{"$elemMatch":{"id":"baijinbi"}}})
            .batch_size(256)
            .await
            .map_err(unavailable)?;
        while cursor.advance().await.map_err(unavailable)? {
            let row = cursor.deserialize_current().map_err(unavailable)?;
            balance.apply(
                instant(&row, "effectiveAt")?,
                row.get_str("recordType").map_err(unavailable)?,
                entries(&row)?.first().ok_or(Unavailable)?.1,
            )?;
        }
        balance.finish()
    }
    async fn coins(&self, s: &Scope<'_>) -> Read<Value> {
        let mut totals = Coins::default();
        self.replay_inventory(s, "item", |c, undo| totals.push(s.id, c, undo)).await?;
        totals.finish()
    }
}
