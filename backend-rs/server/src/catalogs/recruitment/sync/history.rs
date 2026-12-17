use super::*;
impl Catalogs {
    pub(in crate::catalogs::recruitment) async fn recruit_history(
        &self,
        c: Request,
    ) -> Result<Value> {
        self.history_transaction(c).await.map_err(contention)
    }
    async fn history_transaction(&self, c: Request) -> Result<Value> {
        if c.op == Op::SyncBatches {
            let id = c.param("account_id").unwrap_or_default();
            let limit = c
                .param("limit")
                .filter(|x| !x.is_empty())
                .unwrap_or("20")
                .parse::<i32>()
                .unwrap_or(0);
            if !valid(id) || !(1..=50).contains(&limit) {
                return Err(invalid("账号或记录条数不正确"));
            }
            let mut tx = self.begin().await?;
            let a = self
                .sync_account(&c.actor, id, &mut tx)
                .await?
                .ok_or_else(no_batch)?;
            let result = self.uploads(&a, limit, &mut tx).await?;
            self.synced(&a, None, &mut tx).await?;
            return Ok(result);
        }
        let commit = c.op == Op::UndoCommit;
        let i: Undo = parse(c.body)?;
        i.validate(commit)?;
        let mut tx = self.begin().await?;
        let a = self
            .sync_account(&c.actor, &i.account_id, &mut tx)
            .await?
            .filter(|x| x.game == i.game)
            .ok_or_else(no_batch)?;
        let hash = digest::sync(&i)?;
        if commit
            && let Some(b) = self
                .sync_read::<History>(HISTORY, a.request(&i.request_id), &mut tx)
                .await?
        {
            if b.original_batch_id.as_ref() != Some(&i.sync_batch_id) || b.request_hash != hash {
                return Err(request_conflict());
            }
            self.synced(&a, None, &mut tx).await?;
            return Ok(b.response());
        }
        let batch = self.batch(&a, &i.sync_batch_id, &mut tx).await?;
        let t = now();
        batch.window(t)?;
        let current = self.hub(&a, &mut tx).await?;
        let r = batch.prepare(&current.doc, i.expected_hub_revision, t)?;
        let plan = digest::undo_plan(
            &a.user,
            &a.key,
            &a.game,
            &batch.sync_batch_id,
            &batch.after_digest,
            batch.after_revision,
            &r.groups,
        )?;
        let target = format!("undo:{}", batch.sync_batch_id);
        if !commit {
            let v = if let Some(p) = self
                .sync_read::<Preview>(PREVIEWS, a.request(&i.request_id), &mut tx)
                .await?
            {
                if p.request_hash != hash || p.pair_id != target {
                    return Err(request_conflict());
                }
                p.load(&a.user, &a.id, &target, t)
                    .map_err(|e| if e.0 == 409 { undo_expired() } else { e })?
            } else {
                let slot = self
                    .free_slot(&a.user, PREVIEWS, &mut tx)
                    .await?
                    .ok_or_else(|| err(429, "sync_quota", "预览数量已达上限"))?;
                let expires = (t + Duration::seconds(600)).min(batch.undo_expires_at);
                let id = new_id();
                let v = json!({"protocol":PROTOCOL,"request_id":i.request_id,"account_id":a.id,"game":a.game,"sync_batch_id":batch.sync_batch_id,"hub_revision":current.doc.archive_revision,"preview_id":id,"plan_hash":plan,"expires_at":expires,"undo_expires_at":batch.undo_expires_at,"before":batch.after,"after":batch.before,"groups":r.groups,"can_commit":true});
                let text = digest::string(&v)?;
                size(text.len() + 256, MAX_BYTES)?;
                let p = Preview {
                    preview_id: id,
                    user_id: a.user.clone(),
                    account_id: a.id.clone(),
                    pair_id: target,
                    request_id: i.request_id,
                    request_hash: hash,
                    slot,
                    frozen_input: String::new(),
                    response_json: text,
                    expires_at: expires,
                };
                self.sync_insert(PREVIEWS, json!(p), &mut tx).await?;
                v
            };
            self.synced(&a, None, &mut tx).await?;
            return Ok(v);
        }
        let p = self
            .sync_read::<Preview>(
                PREVIEWS,
                a.owner(doc! {"_id":i.preview_id.as_deref()}),
                &mut tx,
            )
            .await?
            .ok_or_else(undo_expired)?;
        let v = p
            .load(&a.user, &a.id, &target, t)
            .map_err(|e| if e.0 == 409 { undo_expired() } else { e })?;
        if p.request_id == i.request_id
            || i.plan_hash.as_ref() != Some(&plan)
            || v["plan_hash"] != plan
        {
            return Err(err(409, "sync_plan_mismatch", "撤销确认与原预览不符"));
        }
        self.sync_fence(&a, true, &mut tx).await?;
        let reverse = batch.reverse(&i, &current.doc, &r, t)?;
        self.persist_sync(&a, &current, &r.after, t, &mut tx)
            .await?;
        if !self
            .sync_cas(
                HISTORY,
                a.owner(doc! {"syncBatchId":&batch.sync_batch_id,"undoBatchId":null}),
                doc! {"$set":{"undoBatchId":&reverse.sync_batch_id}},
                &mut tx,
            )
            .await?
        {
            return Err(undo_conflict());
        }
        self.sync_insert(HISTORY, json!(reverse), &mut tx).await?;
        self.synced(&a, Some(reverse.after_revision), &mut tx)
            .await?;
        Ok(reverse.response())
    }
    async fn batch(&self, a: &Account, id: &str, tx: &mut Tx) -> Result<History> {
        self.sync_read(
            HISTORY,
            a.owner(doc! {"syncBatchId":id,"game":&a.game,"originalBatchId":null}),
            tx,
        )
        .await?
        .ok_or_else(no_batch)
    }
    async fn uploads(&self, a: &Account, limit: i32, tx: &mut Tx) -> Result<Value> {
        let mut cur = self
            .rows(HISTORY)
            .find(a.owner(doc! {"game":&a.game,"originalBatchId":null}))
            .sort(doc! {"committedAt":-1,"syncBatchId":-1})
            .limit(i64::from(limit))
            .projection(doc! {"beforeJson":0,"afterDeductions":0})
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        let mut batches: Vec<History> = vec![];
        while let Some(x) = cur.next(&mut *tx).await {
            batches.push(from_row(HISTORY, x.map_err(mongo)?)?)
        }
        let mut names = HashMap::new();
        if !batches.is_empty() {
            let ids: Vec<_> = batches.iter().map(|x| x.connection_id.clone()).collect();
            let mut cur = self
                .rows("open_api_token")
                .find(a.owner(doc! {"_id":{"$in":ids}}))
                .projection(doc! {"remark":1})
                .limit(i64::from(limit))
                .session(&mut *tx)
                .await
                .map_err(mongo)?;
            while let Some(x) = cur.next(&mut *tx).await {
                let x = x.map_err(mongo)?;
                names.insert(
                    x.get_str("_id").map_err(|_| storage())?.to_owned(),
                    x.get_str("remark").unwrap_or_default().to_owned(),
                );
            }
        }
        let t = now();
        let mut current = None;
        let mut items = vec![];
        for b in batches {
            let available: Result<()> = async {
                b.window(t)?;
                if b.before_revision == b.after_revision {
                    return Err(err(409, "sync_no_changes", ""));
                }
                if current.is_none() {
                    current = Some(self.hub(a, tx).await?)
                }
                let doc = &current.as_ref().ok_or_else(storage)?.doc;
                if doc.archive_revision != b.after_revision {
                    return Err(undo_conflict());
                }
                self.batch(a, &b.sync_batch_id, tx)
                    .await?
                    .prepare(doc, b.after_revision, t)?;
                Ok(())
            }
            .await;
            let reason = match available {
                Ok(()) => None,
                Err(e) if e.0 >= 500 || matches!(s(&e.1["code"]), "conflict" | "duplicate") => {
                    return Err(e);
                }
                Err(e) => Some(s(&e.1["code"]).to_owned()),
            };
            items.push(b.item(names.get(&b.connection_id), reason))
        }
        Ok(json!({"items":items}))
    }
}
