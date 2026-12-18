use super::writes::{Write, write_error};
use super::*;
use chrono::{DateTime as Instant, Duration};
use digest::{Base, PROTOCOL, Pair};
use exchange::{Backup, MAX_BYTES};
use rec::sync::*;
use std::collections::HashMap;
#[path = "sync/history.rs"]
mod history;
#[path = "sync/pair.rs"]
mod pair;
#[path = "sync/receipts.rs"]
mod receipts;

const PAIRS: &str = "recruitment_sync_pairs";
const BASES: &str = "recruitment_sync_bases";
const PREVIEWS: &str = "recruitment_sync_previews";
const TICKETS: &str = "recruitment_sync_receipts";
const RESULTS: &str = "recruitment_sync_results";
const HISTORY: &str = "recruitment_sync_batches";
const SLOT: &str = "slot";
fn now() -> Instant<Utc> {
    Instant::from_timestamp_millis(Utc::now().timestamp_millis()).unwrap_or_default()
}
fn contention(e: Error) -> Error {
    if matches!(s(&e.1["code"]), "conflict" | "duplicate") {
        busy()
    } else {
        e
    }
}
fn request(u: &str, a: &str, id: &str) -> Document {
    owner(u, a, doc! {"requestId":id})
}
fn entity(table: &str) -> (&'static str, &'static str) {
    match table {
        PAIRS => ("pair_id", "SyncPair"),
        PREVIEWS => ("preview_id", "SyncPreview"),
        TICKETS => ("sync_batch_id", "SyncReceipt"),
        RESULTS => ("result_id", "SyncResult"),
        HISTORY => ("id", "SyncBatch"),
        BASES => ("id", "SyncBase"),
        _ => unreachable!(),
    }
}
fn from_row<T: DeserializeOwned>(table: &str, d: Document) -> Result<T> {
    let mut v = read(d)?;
    let (id, _) = entity(table);
    if id != "id" {
        v[id] = v["id"].take();
    }
    serde_json::from_value(v).map_err(|_| storage())
}
fn to_row(table: &str, mut v: Value) -> Result<Document> {
    let (key, class) = entity(table);
    if key != "id" {
        v["id"] = v[key].take();
    }
    let mut row = document(v.clone(), class)?;
    if let Some(n) = v[SLOT].as_i64() {
        row.insert(SLOT, i32::try_from(n).map_err(|_| storage())?);
    }
    for (field, stored) in [
        ("action_counts", "actionCounts"),
        ("pending_counts", "pendingCounts"),
    ] {
        if let Some(counts) = v[field].as_object() {
            let mut map = Document::new();
            for (k, n) in counts {
                map.insert(
                    k,
                    i32::try_from(n.as_i64().ok_or_else(storage)?).map_err(|_| storage())?,
                );
            }
            row.insert(stored, map);
        }
    }
    Ok(row)
}
struct Account {
    user: String,
    id: String,
    key: String,
    game: String,
    name: String,
    epoch: String,
}
impl Account {
    fn owner(&self, q: Document) -> Document {
        owner(&self.user, &self.id, q)
    }
    fn request(&self, id: &str) -> Document {
        request(&self.user, &self.id, id)
    }
}
struct Hub {
    archive: Archive,
    exists: bool,
    doc: Backup,
}
impl Catalogs {
    pub(in crate::catalogs) async fn recruit_sync_indexes(&self) -> Result<()> {
        use mongodb::{IndexModel, options::IndexOptions};
        let mut indexes = crate::store::Indexes::default();
        for (table, name, keys, unique) in [
            (
                PAIRS,
                "sync_binding",
                doc! {"userId":1,"accountId":1,"connectionId":1,"game":1,"localArchiveId":1,"replicaId":1,"bindingEpoch":1},
                true,
            ),
            (PAIRS, "sync_pair_slot", doc! {"userId":1,"slot":1}, true),
            (
                PAIRS,
                "sync_pair_request",
                doc! {"userId":1,"accountId":1,"requestId":1},
                true,
            ),
            (
                BASES,
                "sync_object",
                doc! {"pairId":1,"objectType":1,"objectKey":1},
                true,
            ),
            (
                PREVIEWS,
                "sync_preview_request",
                doc! {"userId":1,"accountId":1,"requestId":1},
                true,
            ),
            (
                PREVIEWS,
                "sync_preview_slot",
                doc! {"userId":1,"slot":1},
                true,
            ),
            (PREVIEWS, "sync_preview_expiry", doc! {"expiresAt":1}, false),
            (
                TICKETS,
                "sync_receipt_request",
                doc! {"userId":1,"accountId":1,"requestId":1},
                true,
            ),
            (TICKETS, "sync_receipt_claim", doc! {"previewId":1}, true),
            (RESULTS, "sync_result_pair", doc! {"pairId":1}, false),
            (RESULTS, "sync_result_expiry", doc! {"expiresAt":1}, false),
            (
                HISTORY,
                "sync_batch_owner",
                doc! {"userId":1,"accountId":1,"syncBatchId":1},
                true,
            ),
            (
                HISTORY,
                "sync_batch_request",
                doc! {"userId":1,"accountId":1,"requestId":1},
                true,
            ),
            (
                HISTORY,
                "sync_batch_account_history",
                doc! {"userId":1,"accountId":1,"game":1,"originalBatchId":1,"committedAt":-1,"syncBatchId":-1},
                false,
            ),
            (
                HISTORY,
                "sync_batch_history",
                doc! {"connectionId":1,"committedAt":-1,"syncBatchId":-1},
                false,
            ),
        ] {
            let mut options = IndexOptions::builder().name(name.to_owned()).build();
            if unique {
                options.unique = Some(true)
            }
            if name.ends_with("_expiry") {
                options.expire_after = Some(std::time::Duration::ZERO)
            }
            indexes.add(table, IndexModel::builder().keys(keys).options(options).build());
        }
        indexes.create(&self.db).await.map_err(mongo)
    }
    async fn sync_read<T: DeserializeOwned>(
        &self,
        table: &str,
        q: Document,
        tx: &mut Tx,
    ) -> Result<Option<T>> {
        self.rows(table)
            .find_one(q)
            .session(tx)
            .await
            .map_err(mongo)?
            .map(|v| from_row(table, v))
            .transpose()
    }
    async fn sync_insert(&self, table: &str, v: Value, tx: &mut Tx) -> Result<()> {
        self.rows(table)
            .insert_one(to_row(table, v)?)
            .session(tx)
            .await
            .map_err(mongo)?;
        Ok(())
    }
    async fn sync_cas(
        &self,
        table: &str,
        q: Document,
        update: Document,
        tx: &mut Tx,
    ) -> Result<bool> {
        Ok(self
            .rows(table)
            .update_one(q, update)
            .session(tx)
            .await
            .map_err(mongo)?
            .matched_count
            == 1)
    }
    async fn free_slot(&self, user: &str, table: &str, tx: &mut Tx) -> Result<Option<i32>> {
        let count = if table == PAIRS { 32 } else { 8 };
        let mut cur = self
            .rows(table)
            .find(doc! {"userId":user})
            .projection(doc! {"_id":0,"slot":1})
            .limit(i64::from(count))
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        let mut used = vec![];
        while let Some(d) = cur.next(&mut *tx).await {
            used.push(d.map_err(mongo)?.get_i32("slot").map_err(|_| storage())?)
        }
        Ok((0..count).find(|n| !used.contains(n)))
    }
    async fn sync_account(&self, u: &str, a: &str, tx: &mut Tx) -> Result<Option<Account>> {
        let Some(row) = self
            .rows("sub_accounts")
            .find_one(owner_filter(u, a))
            .projection(doc! {"game":1,"name":1,"createdAt":1})
            .session(tx)
            .await
            .map_err(mongo)?
        else {
            return Ok(None);
        };
        let v = read(row)?;
        let key = v["id"].as_str().ok_or_else(storage)?.to_owned();
        let created = v["created_at"].as_str().ok_or_else(storage)?;
        Ok(Some(Account {
            user: u.into(),
            id: a.into(),
            game: v["game"].as_str().unwrap_or("代号鸢").into(),
            name: s(&v["name"]).into(),
            epoch: digest::sync(&(&key, created))?,
            key,
        }))
    }
    async fn hub(&self, a: &Account, tx: &mut Tx) -> Result<Hub> {
        let (archive, exists) = self.recruit_archive(&a.user, &a.id, &a.game, tx).await?;
        if archive.game_snapshot != a.game {
            return Err(mismatch());
        }
        let (events, batches) = self.recruit_history_rows(&a.user, &a.id, tx).await?;
        let doc = Backup::hub(archive.clone(), events, batches)?;
        Ok(Hub {
            archive,
            exists,
            doc,
        })
    }
    async fn sync_fence(&self, a: &Account, undo: bool, tx: &mut Tx) -> Result<()> {
        self.fence(&a.owner(doc! {}), &a.game, tx)
            .await
            .map_err(|e| {
                if e.1["message"] == "账号正在修改" {
                    if undo { undo_conflict() } else { stale() }
                } else {
                    e
                }
            })
    }
    async fn persist_sync(
        &self,
        a: &Account,
        hub: &Hub,
        next: &Backup,
        t: Instant<Utc>,
        tx: &mut Tx,
    ) -> Result<()> {
        if next.archive_revision == hub.doc.archive_revision {
            return Ok(());
        }
        if next.archive_revision != hub.doc.archive_revision + 1 || a.game != next.game {
            return Err(stale());
        }
        let w = Write::sync(&a.user, &a.id);
        let events: HashMap<_, _> = hub.doc.events.iter().map(|x| (&x.event_id, x)).collect();
        let batches: HashMap<_, _> = hub.doc.batches.iter().map(|x| (&x.batch_id, x)).collect();
        for b in &next.batches {
            let prev = batches.get(&b.batch_id);
            if prev.copied() == Some(b) {
                continue;
            }
            let row = w.owned(document(json!(b), "Batch")?, &b.batch_id);
            self.sync_record(
                BATCHES,
                row,
                a.owner(doc! {"batchId":&b.batch_id}),
                prev.is_some(),
                tx,
            )
            .await?;
        }
        for e in &next.events {
            let prev = events.get(&e.event_id);
            if prev.copied() == Some(e) {
                continue;
            }
            let mut row = w.owned(document(json!(e), "Event")?, &e.event_id);
            row.insert("batchCountDeducted", e.batch_count_deducted);
            self.sync_record(
                EVENTS,
                row,
                a.owner(doc! {"eventId":&e.event_id}),
                prev.is_some(),
                tx,
            )
            .await?;
        }
        let mut archive = hub.archive.clone();
        archive.archive_revision = next.archive_revision;
        archive.updated_at = time(t);
        archive.next_event_order = archive
            .next_event_order
            .max(next.events.iter().map(|x| x.sort_order).max().unwrap_or(0) + 1);
        for p in &next.pools {
            if let Some(old) = archive.pools.iter_mut().find(|x| x.pool_id == p.pool_id) {
                old.progress = p.progress
            } else {
                archive.pools.push(p.clone())
            }
        }
        self.save_archive(&w, &archive, hub.exists, tx).await
    }
    async fn sync_record(
        &self,
        table: &str,
        mut row: Document,
        q: Document,
        existing: bool,
        tx: &mut Tx,
    ) -> Result<()> {
        if existing {
            // Mongo preserves the existing _id when absent from a replacement.
            row.remove("_id");
            if self
                .rows(table)
                .replace_one(q, row)
                .session(tx)
                .await
                .map_err(mongo)?
                .matched_count
                != 1
            {
                return Err(stale());
            }
        } else {
            self.rows(table)
                .insert_one(row)
                .session(tx)
                .await
                .map_err(mongo)?;
        }
        Ok(())
    }
    async fn synced(&self, a: &Account, revision: Option<i64>, tx: &mut Tx) -> Result<()> {
        tx.commit_transaction().await.map_err(write_error)?;
        if let Some(n) = revision {
            self.recruitment_changed(&a.user, &a.id, n).await
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spring_ids_counts_and_receipt_dates_roundtrip() {
        let pair = doc! {"_id":"p","userId":"u","accountId":"a","connectionId":"c","game":"如鸢","archiveEpoch":"e","localArchiveId":"l","replicaId":"r","bindingEpoch":"b","requestId":"q","requestHash":"h","slot":0,"baseGeneration":1_i64,"previewVersion":3_i64};
        let p: Pair = from_row(PAIRS, pair).unwrap();
        let row = to_row(PAIRS, json!(p)).unwrap();
        assert_eq!(row.get_str("_id").unwrap(), "p");
        assert!(!row.contains_key("pairId"));
        assert_eq!(row.get_i32("slot").unwrap(), 0);
        assert_eq!(row.get_i64("baseGeneration").unwrap(), 1);
        let old = doc! {"_id":"s","userId":"u","accountId":"a","connectionId":"c","pairId":"p","bindingEpoch":"b","requestId":"q","requestHash":"h","previewId":"v","planHash":"plan","direction":"download","hubRevision":2_i64,"baseGeneration":1_i64,"expectedLocalRevision":3_i64,"expectedLocalDigest":"digest","resultId":"result","resultDigest":"hash","resultExpiresAt":DateTime::from_millis(123),"groupIds":["g"],"pendingCounts":{"possible_duplicate":2}};
        let r: Ticket = from_row(TICKETS, old).unwrap();
        r.check(&p).unwrap();
        assert_eq!(r.response(&p)["applied_ids"], json!([]));
        let row = to_row(TICKETS, json!(r)).unwrap();
        assert_eq!(
            row.get_document("pendingCounts")
                .unwrap()
                .get_i32("possible_duplicate")
                .unwrap(),
            2
        );
        assert_eq!(
            row.get_datetime("resultExpiresAt")
                .unwrap()
                .timestamp_millis(),
            123
        );
        assert_eq!(row.get_str("_id").unwrap(), "s");
        assert!(!row.contains_key("syncBatchId"));
        let base:Base=from_row(BASES,doc!{"_id":"k","pairId":"p","objectType":"event","objectKey":"e","localKey":"l","commonJson":"{}"}).unwrap();
        assert_eq!(
            digest::string(&base).unwrap(),
            r#"{"id":"k","pair_id":"p","object_type":"event","object_key":"e","local_key":"l","common_json":"{}","alias_only":false,"local_tombstone":null,"hub_tombstone":null,"deducted":null}"#
        );
    }
}
