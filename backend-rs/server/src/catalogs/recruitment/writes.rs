use super::*;
use mutation::{Action, Command, Records};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

struct Write<'a> {
    user: &'a str,
    account: &'a str,
    request: &'a str,
    hash: String,
}
impl Write<'_> {
    fn query(&self, extra: Document) -> Document {
        owner(self.user, self.account, extra)
    }
    fn scoped(&self, id: &str) -> String {
        format!("{}:{}:{id}", self.user, self.account)
    }
    fn owned(&self, mut d: Document, id: &str) -> Document {
        d.extend(doc! {"_id":self.scoped(id),"userId":self.user,"accountId":self.account});
        d
    }
}
#[derive(Default)]
struct Loaded {
    records: Records,
    event_keys: HashMap<String, Bson>,
    batch_keys: HashMap<String, Bson>,
}
fn write_error(e: mongodb::error::Error) -> Error {
    if e.contains_label("UnknownTransactionCommitResult") {
        err(409, "conflict", "提交结果未知")
    } else {
        mongo(e)
    }
}
impl Catalogs {
    async fn receipt(&self, w: &Write<'_>, tx: Option<&mut Tx>) -> Result<Option<Value>> {
        let col = self.rows(REQUESTS);
        let find = col.find_one(w.query(doc! {"requestId":w.request}));
        let Some(row) = match tx {
            Some(tx) => find.session(tx).await,
            None => find.await,
        }
        .map_err(mongo)?
        else {
            return Ok(None);
        };
        if row.get_str("requestHash").ok() != Some(&w.hash) {
            return Err(err(
                409,
                "recruitment_request_conflict",
                "该请求ID已用于其他内容，请用新的请求ID重试",
            ));
        }
        Ok(Some(json!(decode::<Receipt>(row)?)))
    }
    pub(super) async fn recruit_command(&self, c: Request) -> Result<Value> {
        let hash = digest::command(&c.body)?;
        let cmd = Command::parse(c.body)?;
        let a = cmd.account_id.clone();
        let req = cmd.request_id.clone();
        let w = Write {
            user: &c.actor,
            account: &a,
            request: &req,
            hash,
        };
        self.account(w.user, &a, None).await?;
        if let Some(v) = self.receipt(&w, None).await? {
            return Ok(v);
        }
        match self.commit_recruit(&w, cmd).await {
            Err(e) if matches!(s(&e.1["code"]), "conflict" | "duplicate") => {
                self.account(w.user, &a, None).await?;
                self.receipt(&w, None).await?.ok_or_else(stale)
            }
            other => other,
        }
    }
    async fn commit_recruit(&self, w: &Write<'_>, cmd: Command) -> Result<Value> {
        let mut tx = self.begin().await?;
        let g = self.account(w.user, w.account, Some(&mut tx)).await?;
        if let Some(v) = self.receipt(w, Some(&mut tx)).await? {
            tx.commit_transaction().await.map_err(write_error)?;
            return Ok(v);
        }
        let (mut a, exists) = self.recruit_archive(w.user, w.account, &g, &mut tx).await?;
        if a.game_snapshot != g {
            return Err(err(
                409,
                "recruitment_game_mismatch",
                "档案所属游戏与账号不一致，当前只能读取和导出",
            ));
        }
        if a.archive_revision != cmd.expected_revision {
            return Err(stale());
        }
        self.fence(&owner_filter(w.user, w.account), &g, &mut tx)
            .await
            .map_err(|e| {
                if e.1["code"] == "conflict" && e.1["message"] == "账号正在修改" {
                    conflict("账号已变化或删除，请重新读取账号列表")
                } else {
                    e
                }
            })?;
        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let action = cmd.action()?;
        let mut loaded = self.load_records(w, &action, &mut tx).await?;
        let catalog = self.recruit_catalog(&mut tx).await?;
        let receipt = a.apply(&catalog, action, &mut loaded.records, &now)?;
        self.persist_records(w, loaded, &mut tx).await?;
        let mut row = document(json!(a), "Archive")?;
        if exists {
            row.remove("_class");
            if a.current_pool_id.is_none() {
                row.insert("currentPoolId", Bson::Null);
            }
            let matched = self
                .rows(ARCHIVES)
                .update_one(
                    w.query(doc! {"archiveRevision":a.archive_revision-1}),
                    doc! {"$set":row},
                )
                .session(&mut tx)
                .await
                .map_err(mongo)?
                .matched_count;
            if matched != 1 {
                return Err(stale());
            }
        } else {
            row.extend(doc! {"_id":format!("{}:{}",w.user,w.account),"userId":w.user});
            self.rows(ARCHIVES)
                .insert_one(row)
                .session(&mut tx)
                .await
                .map_err(mongo)?;
        }
        let mut d = w.owned(document(json!(receipt), "RequestRecord")?, w.request);
        d.extend(doc!{"requestId":w.request,"requestHash":&w.hash,"createdAt":encode("created_at",&json!(now))?});
        self.rows(REQUESTS)
            .insert_one(d)
            .session(&mut tx)
            .await
            .map_err(mongo)?;
        tx.commit_transaction().await.map_err(write_error)?;
        self.accounts
            .publish(
                w.user,
                w.account,
                "recruitment_changed",
                &Uuid::new_v4().to_string(),
                json!({"archive_revision":a.archive_revision,"account_id":w.account}),
            )
            .await;
        Ok(json!(receipt))
    }
    async fn load_records(&self, w: &Write<'_>, op: &Action, tx: &mut Tx) -> Result<Loaded> {
        let selection = op.selection()?;
        let mut data = Loaded::default();
        let mut batches: HashSet<String> = selection.batch.into_iter().map(str::to_owned).collect();
        if !selection.events.is_empty() {
            self.load_events(
                w.query(doc! {"eventId":{"$in":selection.events}}),
                false,
                &mut data,
                tx,
            )
            .await?;
            if selection.adjust {
                batches.extend(
                    data.records
                        .events
                        .values()
                        .filter_map(|e| e.batch_id.clone()),
                )
            }
        }
        if let Some(pool) = selection.order {
            self.load_events(
                w.query(doc! {"poolId":pool,"deletedAt":null}),
                true,
                &mut data,
                tx,
            )
            .await?;
        }
        if !batches.is_empty() {
            let ids: Vec<_> = batches.into_iter().collect();
            let q = w.query(doc! {"batchId":{"$in":ids}});
            let mut cur = self
                .rows(BATCHES)
                .find(q.clone())
                .session(&mut *tx)
                .await
                .map_err(mongo)?;
            while let Some(d) = cur.next(&mut *tx).await {
                let d = d.map_err(mongo)?;
                let key = d.get("_id").ok_or_else(storage)?.clone();
                let b: Batch = decode(d)?;
                data.batch_keys.insert(b.batch_id.clone(), key);
                data.records.batches.insert(b.batch_id.clone(), b);
            }
            if !matches!(
                op,
                Action::BatchCreate(_) | Action::EventDelete { .. } | Action::EventRestore { .. }
            ) {
                self.load_events(q, false, &mut data, tx).await?
            }
        }
        Ok(data)
    }
    async fn load_events(
        &self,
        q: Document,
        ordered: bool,
        data: &mut Loaded,
        tx: &mut Tx,
    ) -> Result<()> {
        let col = self.rows(EVENTS);
        let find = col.find(q);
        let find = if ordered {
            find.limit(20001).sort(doc! {"sortOrder":1,"eventId":1})
        } else {
            find
        };
        let mut cur = find.session(&mut *tx).await.map_err(mongo)?;
        let mut n = 0;
        while let Some(d) = cur.next(&mut *tx).await {
            n += 1;
            if ordered && n > 20000 {
                return Err(conflict("排序需要当前卡池完整有效记录，请刷新后重试"));
            }
            let d = d.map_err(mongo)?;
            let key = d.get("_id").ok_or_else(storage)?.clone();
            let e: Event = decode(d)?;
            data.event_keys.insert(e.event_id.clone(), key);
            data.records.events.insert(e.event_id.clone(), e);
        }
        Ok(())
    }
    async fn persist_records(&self, w: &Write<'_>, data: Loaded, tx: &mut Tx) -> Result<()> {
        let r = data.records;
        for id in r.changed_batches.iter().chain(r.new_batch.iter()) {
            let b = r.batches.get(id).ok_or_else(storage)?;
            let d = w.owned(document(json!(b), "Batch")?, id);
            self.save_record(
                BATCHES,
                d,
                w.query(doc! {"batchId":id}),
                data.batch_keys.get(id),
                tx,
            )
            .await?;
        }
        for (id, e) in &r.events {
            if !r.changed.contains(id) && !r.inserted.contains(id) {
                continue;
            }
            let mut d = w.owned(document(json!(e), "Event")?, id);
            d.insert("batchCountDeducted", e.batch_count_deducted);
            self.save_record(
                EVENTS,
                d,
                w.query(doc! {"eventId":id}),
                data.event_keys.get(id),
                tx,
            )
            .await?;
        }
        Ok(())
    }
    async fn save_record(
        &self,
        t: &str,
        mut d: Document,
        mut q: Document,
        key: Option<&Bson>,
        tx: &mut Tx,
    ) -> Result<()> {
        if let Some(id) = key {
            d.insert("_id", id.clone());
            q.insert("_id", id.clone());
            if self
                .rows(t)
                .replace_one(q, d)
                .session(tx)
                .await
                .map_err(mongo)?
                .matched_count
                != 1
            {
                return Err(stale());
            }
        } else {
            self.rows(t)
                .insert_one(d)
                .session(tx)
                .await
                .map_err(mongo)?;
        }
        Ok(())
    }
}
