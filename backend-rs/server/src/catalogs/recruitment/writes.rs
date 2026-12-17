use super::*;
use mutation::{Action, Command, Records};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

pub(super) struct Write<'a> {
    user: &'a str,
    account: &'a str,
    request: &'a str,
    hash: String,
}
impl Write<'_> {
    async fn guard(&self) -> tokio::sync::MutexGuard<'static, ()> {
        super::super::receipt_guard((REQUESTS, self.user, self.account, self.request)).await
    }
    fn query(&self, extra: Document) -> Document {
        owner(self.user, self.account, extra)
    }
    fn scoped(&self, id: &str) -> String {
        format!("{}:{}:{id}", self.user, self.account)
    }
    pub(super) fn owned(&self, mut d: Document, id: &str) -> Document {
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
pub(super) fn write_error(e: mongodb::error::Error) -> Error {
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
    async fn resolve_write(&self, w: &Write<'_>, result: Result<Value>) -> Result<Value> {
        let Err(e) = result else { return result };
        let code = s(&e.1["code"]);
        let contended = code == "conflict";
        let fallback = match code {
            "duplicate" | "conflict" => stale(),
            "recruitment_revision_conflict" | "recruitment_preview_expired" => e,
            _ => return Err(e),
        };
        // A different process may still be committing the winning write.
        // Only reread outside the failed transaction. Never resubmit the mutation.
        let delays: &[u64] = if contended { &[0, 10, 30, 60] } else { &[0] };
        for &ms in delays {
            if ms > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
            }
            self.account(w.user, w.account, None).await?;
            if let Some(receipt) = self.receipt(w, None).await? {
                return Ok(receipt);
            }
        }
        Err(fallback)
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
        let _guard = w.guard().await;
        self.account(w.user, &a, None).await?;
        if let Some(v) = self.receipt(&w, None).await? {
            return Ok(v);
        }
        self.resolve_write(&w, self.commit_recruit(&w, cmd).await).await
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
        self.save_archive(w, &a, exists, &mut tx).await?;
        self.record_receipt(w, &receipt, &now, &mut tx).await?;
        tx.commit_transaction().await.map_err(write_error)?;
        self.recruitment_changed(w.user, w.account, a.archive_revision)
            .await;
        Ok(json!(receipt))
    }
    pub(super) async fn save_archive(
        &self,
        w: &Write<'_>,
        a: &Archive,
        exists: bool,
        tx: &mut Tx,
    ) -> Result<()> {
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
                .session(tx)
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
                .session(tx)
                .await
                .map_err(mongo)?;
        }
        Ok(())
    }
    async fn record_receipt(
        &self,
        w: &Write<'_>,
        receipt: &Receipt,
        now: &str,
        tx: &mut Tx,
    ) -> Result<()> {
        let mut d = w.owned(document(json!(receipt), "RequestRecord")?, w.request);
        d.extend(doc!{"requestId":w.request,"requestHash":&w.hash,"createdAt":encode("created_at",&json!(now))?});
        self.rows(REQUESTS)
            .insert_one(d)
            .session(tx)
            .await
            .map_err(mongo)?;
        Ok(())
    }
    pub(super) async fn recruitment_changed(&self, user: &str, account: &str, revision: i64) {
        self.accounts
            .publish(
                user,
                account,
                "recruitment_changed",
                &Uuid::new_v4().to_string(),
                json!({"archive_revision":revision,"account_id":account}),
            )
            .await;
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
    pub(super) async fn save_record(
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

struct Binding {
    user: String,
    account: String,
    document: String,
    options: String,
    revision: i64,
    expires: chrono::DateTime<Utc>,
    resolved: Option<String>,
}
#[derive(Default)]
pub(in crate::catalogs) struct Previews(std::sync::Mutex<indexmap::IndexMap<String, Binding>>);
impl Previews {
    fn check(
        &self,
        w: &Write<'_>,
        i: &import::Input,
        doc: &str,
        options: &str,
    ) -> Result<Option<String>> {
        let cache = self.0.lock().map_err(|_| storage())?;
        let x = cache
            .get(i.preview_token.as_deref().unwrap_or_default())
            .filter(|x| x.expires > Utc::now())
            .ok_or_else(|| {
                err(
                    409,
                    "recruitment_preview_expired",
                    "预览已过期或服务已重启，请重新预览",
                )
            })?;
        if x.user != w.user
            || x.account != w.account
            || x.document != doc
            || i.document_hash.as_deref() != Some(doc)
            || x.options != options
            || Some(x.revision) != i.expected_revision
        {
            return Err(err(
                409,
                "recruitment_preview_mismatch",
                "预览不属于当前账号、文件或选择，请重新预览",
            ));
        }
        Ok(x.resolved.clone())
    }
    fn insert(&self, token: String, b: Binding) -> Result<()> {
        let mut cache = self.0.lock().map_err(|_| storage())?;
        let now = Utc::now();
        cache.retain(|_, x| x.expires > now);
        if cache.len() >= 4096 {
            cache.shift_remove_index(0);
        }
        cache.insert(token, b);
        Ok(())
    }
}
impl<'a> Write<'a> {
    pub(super) fn sync(user: &'a str, account: &'a str) -> Self {
        Self {
            user,
            account,
            request: "",
            hash: String::new(),
        }
    }
}
impl Catalogs {
    pub(super) async fn import_recruitment(&self, c: Request) -> Result<Value> {
        let commit = c.op == Op::ImportCommit;
        let i = import::Input::parse(c.body, commit)?;
        let w = Write {
            user: &c.actor,
            account: &i.account_id,
            request: i.request_id.as_deref().unwrap_or_default(),
            hash: if commit {
                digest::command(&json!(["recruitment_import", i]))?
            } else {
                String::new()
            },
        };
        let _guard = if commit { Some(w.guard().await) } else { None };
        self.account(w.user, w.account, None).await?;
        if commit && let Some(v) = self.receipt(&w, None).await? {
            return Ok(v);
        }
        let doc = digest::command(&i.document)?;
        let options = digest::command(&json!(i.options))?;
        if commit {
            self.recruitment_previews.check(&w, &i, &doc, &options)?;
        }
        let result = self.import_tx(&w, &i, doc, options).await;
        let result = if commit { self.resolve_write(&w, result).await? } else { result? };
        if let Some(t) = &i.preview_token {
            self.recruitment_previews
                .0
                .lock()
                .map_err(|_| storage())?
                .shift_remove(t);
        }
        Ok(result)
    }
    async fn import_tx(
        &self,
        w: &Write<'_>,
        i: &import::Input,
        doc: String,
        options: String,
    ) -> Result<Value> {
        let mut tx = self.begin().await?;
        let commit = i.preview_token.is_some();
        if commit {
            if let Some(v) = self.receipt(w, Some(&mut tx)).await? {
                tx.commit_transaction().await.map_err(write_error)?;
                return Ok(v);
            }
            self.recruitment_previews.check(w, i, &doc, &options)?;
        }
        let g = self.account(w.user, w.account, Some(&mut tx)).await?;
        let (archive, exists) = self.recruit_archive(w.user, w.account, &g, &mut tx).await?;
        if archive.game_snapshot != g || i.document["game"] != g {
            return Err(import::game_error());
        }
        let revision = archive.archive_revision;
        if i.expected_revision.is_some_and(|r| r != revision) {
            return Err(conflict("目标档案已变化，请重新预览"));
        }
        let catalog = self.recruit_catalog(&mut tx).await?;
        let file = i.resolve(&archive, &catalog)?;
        let resolved = i
            .records()
            .then(|| digest::command(&json!(file)))
            .transpose()?;
        if commit
            && i.records()
            && self.recruitment_previews.check(w, i, &doc, &options)? != resolved
        {
            return Err(conflict("目录或记录解析已变化，请重新预览"));
        }
        let (events, batches) = self
            .recruit_history_rows(w.user, w.account, &mut tx)
            .await?;
        let old = exchange::Backup::stored(archive.clone(), events, batches);
        let mut plan = import::plan(archive, old, &file, &catalog, i, Utc::now())?;
        if !commit {
            tx.commit_transaction().await.map_err(write_error)?;
            let token = format!("recruitment_preview_{}", Uuid::new_v4());
            let expires = Utc::now() + chrono::Duration::seconds(600);
            self.recruitment_previews.insert(
                token.clone(),
                Binding {
                    user: w.user.into(),
                    account: w.account.into(),
                    document: doc.clone(),
                    options,
                    revision,
                    expires,
                    resolved,
                },
            )?;
            let mut response = json!({"preview_token":token,"document_hash":doc,"target_revision":revision,"expires_at":expires});
            response
                .as_object_mut()
                .ok_or_else(storage)?
                .append(plan.preview.as_object_mut().ok_or_else(storage)?);
            return Ok(response);
        }
        if !plan.can_commit {
            return Err(invalid("请先处理重复计数提示并重新预览"));
        }
        self.fence(&w.query(doc! {}), &g, &mut tx)
            .await
            .map_err(|e| {
                if e.1["message"] == "账号正在修改" {
                    conflict("账号已变化或删除，请重新读取账号列表")
                } else {
                    e
                }
            })?;
        let now = sync::time(Utc::now());
        plan.stamp(&format!("import_{}", Uuid::new_v4()), &now, i.records());
        self.save_archive(w, &plan.archive, exists, &mut tx).await?;
        for b in &plan.batches {
            let row = w.owned(document(json!(b), "Batch")?, &b.batch_id);
            self.save_record(BATCHES, row, doc! {}, None, &mut tx)
                .await?;
        }
        for e in &plan.events {
            let mut row = w.owned(document(json!(e), "Event")?, &e.event_id);
            row.insert("batchCountDeducted", false);
            self.save_record(EVENTS, row, doc! {}, None, &mut tx)
                .await?;
        }
        let receipt = Receipt {
            archive_revision: plan.archive.archive_revision,
            event_ids: plan.events.into_iter().map(|e| e.event_id).collect(),
            ..Default::default()
        };
        self.record_receipt(w, &receipt, &now, &mut tx).await?;
        tx.commit_transaction().await.map_err(write_error)?;
        self.recruitment_changed(w.user, w.account, receipt.archive_revision)
            .await;
        Ok(json!(receipt))
    }
}
