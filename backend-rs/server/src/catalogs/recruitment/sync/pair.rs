use super::receipts::pair_query;
use super::*;
fn quota() -> Error {
    err(429, "sync_quota", "配对或预览数量已达上限")
}
pub(super) async fn require_upload(
    auth: &dyn SyncAuthorization<Tx>,
    principal: &Principal,
    p: &Pair,
    tx: &mut Tx,
) -> Result<()> {
    if !auth.can_upload(principal, &p.pair_id, tx).await? {
        return Err(err(403, "sync_upload_disabled", "招募上传暂未开放"));
    }
    Ok(())
}
fn body<T: DeserializeOwned>(b: &[u8], max: usize) -> Result<T> {
    size(b.len(), max)?;
    parse(tree(b)?)
}
fn check(a: &Account, p: &Pair, user: &Principal) -> Result<()> {
    p.check_owner(&a.user, &a.id, &user.connection, &a.game, &a.epoch)
}
fn target(a: &Account, phone: &Phone) -> Result<()> {
    if a.game != phone.input.game || a.id != phone.input.expected_account_id {
        return Err(mismatch());
    }
    Ok(())
}
#[async_trait::async_trait]
impl SyncStore for Catalogs {
    type Tx = mongodb::ClientSession;
    async fn synchronize(
        &self,
        principal: &Principal,
        auth: &dyn SyncAuthorization<Tx>,
        call: SyncCall,
    ) -> Result<SyncResponse> {
        if principal.user.is_empty()
            || principal.account.is_empty()
            || principal.connection.is_empty()
        {
            return Err(mismatch());
        }
        self.run_sync(principal, auth, call)
            .await
            .map_err(contention)
    }
}
impl Catalogs {
    async fn run_sync(
        &self,
        user: &Principal,
        auth: &dyn SyncAuthorization<Tx>,
        call: SyncCall,
    ) -> Result<SyncResponse> {
        use SyncCall::*;
        let mut tx = self.begin().await?;
        let a = self
            .sync_account(&user.user, &user.account, &mut tx)
            .await?
            .ok_or_else(mismatch)?;
        let mut changed = None;
        let response = match call {
            Pair(b) => {
                self.pair(
                    &a,
                    user,
                    Phone::read(body(&b, 12 * 1024 * 1024)?, true)?,
                    &mut tx,
                )
                .await?
            }
            Preview(b) => {
                self.preview(
                    &a,
                    user,
                    auth,
                    Phone::read(body(&b, 12 * 1024 * 1024)?, false)?,
                    &mut tx,
                )
                .await?
            }
            Page(b) => {
                let i: sync::Page = body(&b, 4096)?;
                i.validate()?;
                let p = self
                    .owned_pair(&a, user, &i.pair_id, &i.binding_epoch, &mut tx)
                    .await?;
                let (_, v) = self.preview_by_id(&p, &i.preview_id, &mut tx).await?;
                page(
                    v.clone(),
                    i.page as usize,
                    v["direction"] != "upload"
                        || auth.can_upload(user, &p.pair_id, &mut tx).await?,
                )?
            }
            Commit(b) => {
                let i: sync::Commit = body(&b, 4096)?;
                i.validate()?;
                let (v, n) = self.sync_commit(&a, user, auth, i, &mut tx).await?;
                changed = n;
                v
            }
            Ack(b) => {
                let i: sync::Ack = body(&b, 4096)?;
                i.validate()?;
                let p = self
                    .owned_pair(&a, user, &i.pair_id, &i.binding_epoch, &mut tx)
                    .await?;
                self.acknowledge(&p, i, &mut tx).await?
            }
            Receipt {
                pair,
                epoch,
                request,
            } => {
                if !uuid(&request) {
                    return Err(invalid("同步标识不正确"));
                }
                let p = self.owned_pair(&a, user, &pair, &epoch, &mut tx).await?;
                self.current_ticket(&p, &request, Some((user, auth)), &mut tx)
                    .await?
                    .ok_or_else(not_found)?
                    .response(&p)
            }
            Document {
                pair,
                epoch,
                request,
                result,
            } => {
                if !uuid(&request) || !uuid(&result) {
                    return Err(invalid("同步标识不正确"));
                }
                let p = self.owned_pair(&a, user, &pair, &epoch, &mut tx).await?;
                let r = self
                    .current_ticket(&p, &request, None, &mut tx)
                    .await?
                    .ok_or_else(not_found)?;
                let doc = self.result(&r, &result, &mut tx).await?;
                self.synced(&a, None, &mut tx).await?;
                return Ok(SyncResponse::Document(doc.document.into_bytes()));
            }
        };
        self.synced(&a, changed, &mut tx).await?;
        Ok(SyncResponse::Json(response))
    }
    async fn pair(
        &self,
        a: &Account,
        user: &Principal,
        phone: Phone,
        tx: &mut Tx,
    ) -> Result<Value> {
        target(a, &phone)?;
        let i = phone.input;
        let p = if let Some(p) = self
            .sync_read::<Pair>(PAIRS, a.request(&i.request_id), tx)
            .await?
        {
            check(a, &p, user)?;
            p.check_retry(&i)?;
            p
        } else {
            if user.existing_pairs_only {
                return Err(mismatch());
            }
            let slot = self
                .free_slot(&a.user, PAIRS, tx)
                .await?
                .ok_or_else(quota)?;
            let p = Pair {
                pair_id: new_id(),
                user_id: a.user.clone(),
                account_id: a.id.clone(),
                connection_id: user.connection.clone(),
                game: a.game.clone(),
                archive_epoch: a.epoch.clone(),
                local_archive_id: i.local_archive_id.clone(),
                replica_id: i.replica_id.clone(),
                binding_epoch: digest::sync_id(&[&a.epoch, &i.replica_id, &i.local_archive_id]),
                request_id: i.request_id.clone(),
                request_hash: digest::sync(&i)?,
                slot,
                base_generation: 0,
                pending_request_id: None,
                confirmed_revision: None,
                confirmed_digest: None,
                preview_version: 0,
            };
            let q=a.owner(doc!{"connectionId":&p.connection_id,"game":&p.game,"localArchiveId":&p.local_archive_id,"replicaId":&p.replica_id});
            if self
                .rows(PAIRS)
                .find_one(q)
                .session(&mut *tx)
                .await
                .map_err(mongo)?
                .is_some()
            {
                return Err(err(
                    409,
                    "sync_repair_required",
                    "该副本已配对，请恢复原配对或生成新副本标识",
                ));
            }
            self.sync_insert(PAIRS, json!(p), tx).await?;
            p
        };
        Ok(
            json!({"protocol":PROTOCOL,"request_id":i.request_id,"pair_id":p.pair_id,"binding_epoch":p.binding_epoch,"base_generation":p.base_generation,"account_id":a.id,"account_name":a.name,"game":a.game,"local_archive_id":i.local_archive_id,"replica_id":i.replica_id}),
        )
    }
    async fn owned_pair(
        &self,
        a: &Account,
        user: &Principal,
        id: &str,
        binding: &str,
        tx: &mut Tx,
    ) -> Result<Pair> {
        if !uuid(id) || !uuid(binding) {
            return Err(invalid("同步标识不正确"));
        }
        let p = self
            .sync_read::<Pair>(PAIRS, a.owner(doc! {"_id":id,"bindingEpoch":binding}), tx)
            .await?
            .ok_or_else(mismatch)?;
        check(a, &p, user)?;
        if p.binding_epoch != binding || p.pair_id != id {
            return Err(mismatch());
        }
        Ok(p)
    }
    async fn preview_by_id(&self, p: &Pair, id: &str, tx: &mut Tx) -> Result<(Preview, Value)> {
        let stored = self
            .sync_read::<Preview>(
                PREVIEWS,
                owner(&p.user_id, &p.account_id, doc! {"_id":id}),
                tx,
            )
            .await?
            .ok_or_else(expired)?;
        let value = stored.load(&p.user_id, &p.account_id, &p.pair_id, now())?;
        Ok((stored, value))
    }
    async fn preview(
        &self,
        a: &Account,
        user: &Principal,
        auth: &dyn SyncAuthorization<Tx>,
        phone: Phone,
        tx: &mut Tx,
    ) -> Result<Value> {
        target(a, &phone)?;
        let i = &phone.input;
        let mut p = self
            .owned_pair(
                a,
                user,
                i.pair_id.as_deref().ok_or_else(mismatch)?,
                i.binding_epoch.as_deref().ok_or_else(mismatch)?,
                tx,
            )
            .await?;
        if p.replica_id != i.replica_id || p.local_archive_id != i.local_archive_id {
            return Err(mismatch());
        }
        let hash = digest::sync(i)?;
        if let Some(old) = self
            .sync_read::<Preview>(PREVIEWS, a.request(&i.request_id), tx)
            .await?
        {
            if old.request_hash != hash || old.pair_id != p.pair_id {
                return Err(request_conflict());
            }
            let v = old.load(&a.user, &a.id, &p.pair_id, now())?;
            let can = v["direction"] != "upload" || auth.can_upload(user, &p.pair_id, tx).await?;
            return page(v, 0, can);
        }
        self.available_pair(&mut p, tx).await?;
        let original = if let Some(id) = &i.preview_id {
            Some(self.preview_by_id(&p, id, tx).await?.1)
        } else {
            None
        };
        let slot = self
            .free_slot(&a.user, PREVIEWS, tx)
            .await?
            .ok_or_else(quota)?;
        let mut q = pair_query(&p, None);
        q.insert("previewVersion", p.preview_version);
        if !self
            .sync_cas(PAIRS, q, doc! {"$inc":{"previewVersion":1_i64}}, tx)
            .await?
        {
            return Err(busy());
        }
        let (hub, calc) = self
            .calculate_sync(a, &p, &phone, original.as_ref(), tx)
            .await?;
        let expires = now() + Duration::seconds(600);
        let id = new_id();
        let can = calc.candidate.is_some()
            || (calc.upload.is_some() || calc.merged.is_some())
                && auth.can_upload(user, &p.pair_id, tx).await?;
        let mut v = json!(calc.plan);
        let mut fields = json!({"protocol":PROTOCOL,"request_id":i.request_id,"direction":i.direction,"pair_id":p.pair_id,"binding_epoch":p.binding_epoch,"base_generation":p.base_generation,"local_revision":i.local_revision,"local_digest":i.local_digest,"hub_revision":hub.doc.archive_revision,"catalog_revision":calc.catalog_revision,"preview_id":id,"input_hash":calc.binding,"plan_hash":calc.hash,"expires_at":expires,"can_commit":can});
        v.as_object_mut()
            .ok_or_else(storage)?
            .append(fields.as_object_mut().ok_or_else(storage)?);
        let text = digest::string(&v)?;
        size(text.len() + 256, MAX_BYTES)?;
        let preview = Preview {
            preview_id: id,
            user_id: a.user.clone(),
            account_id: a.id.clone(),
            pair_id: p.pair_id,
            request_id: i.request_id.clone(),
            request_hash: hash,
            slot,
            frozen_input: phone.raw().into(),
            response_json: text,
            expires_at: expires,
        };
        self.sync_insert(PREVIEWS, json!(preview), tx).await?;
        page(v, 0, true)
    }
    async fn calculate_sync(
        &self,
        a: &Account,
        p: &Pair,
        phone: &Phone,
        original: Option<&Value>,
        tx: &mut Tx,
    ) -> Result<(Hub, Calculation)> {
        let hub = self.hub(a, tx).await?;
        let mut bases = vec![];
        let mut bytes = 0;
        let mut cur = self
            .rows(BASES)
            .find(doc! {"pairId":&p.pair_id})
            .limit(42002)
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        while let Some(row) = cur.next(&mut *tx).await {
            let b: Base = from_row(BASES, row.map_err(mongo)?)?;
            bytes += b.common_json.len();
            size(bytes, MAX_BYTES)?;
            if bases.len() >= 42001 {
                return Err(invalid("共同基线超过对象上限"));
            }
            bases.push(b)
        }
        bases.sort_by(|a, b| {
            a.object_type
                .encode_utf16()
                .cmp(b.object_type.encode_utf16())
                .then_with(|| a.object_key.encode_utf16().cmp(b.object_key.encode_utf16()))
        });
        let directory = self.recruit_directory(tx, false).await?;
        let calc = Context {
            pair: p,
            phone,
            hub: &hub.doc,
            bases: &bases,
            enabled: &self.sync_actions,
            archive: &hub.archive,
        }
        .calculate(directory, original)?;
        Ok((hub, calc))
    }
    async fn sync_commit(
        &self,
        a: &Account,
        user: &Principal,
        auth: &dyn SyncAuthorization<Tx>,
        i: Commit,
        tx: &mut Tx,
    ) -> Result<(Value, Option<i64>)> {
        let mut p = self
            .owned_pair(a, user, &i.pair_id, &i.binding_epoch, tx)
            .await?;
        if let Some(r) = self
            .current_ticket(&p, &i.request_id, Some((user, auth)), tx)
            .await?
        {
            if r.request_hash != digest::sync(&i)? {
                return Err(request_conflict());
            }
            return Ok((r.response(&p), None));
        }
        let (stored, v) = self.preview_by_id(&p, &i.preview_id, tx).await?;
        if self
            .rows(TICKETS)
            .find_one(doc! {"previewId":&i.preview_id})
            .projection(doc! {"_id":1})
            .session(&mut *tx)
            .await
            .map_err(mongo)?
            .is_some()
        {
            return Err(err(
                409,
                "sync_preview_claimed",
                "该预览已提交，请查询原请求",
            ));
        }
        let dir = s(&v["direction"]);
        if dir == "upload" {
            require_upload(auth, user, &p, tx).await?
        }
        self.available_pair(&mut p, tx).await?;
        let phone = i.rebuild(&p, &stored, &v)?;
        let (hub, calc) = self.calculate_sync(a, &p, &phone, Some(&v), tx).await?;
        if calc.hash != i.plan_hash || hub.doc.archive_revision != i.expected_hub_revision {
            return Err(plan_mismatch());
        }
        if dir != "upload" {
            return Ok((self.start_download(&p, &i, dir, calc, tx).await?, None));
        }
        self.sync_fence(a, false, tx).await?;
        let t = now();
        let result = calc.apply(&p, &i, t)?;
        self.persist_sync(a, &hub, &result.after, t, tx).await?;
        self.record_upload(&p, &result, tx).await?;
        let revision = result.after.archive_revision;
        Ok((
            result.ticket.response(&p),
            (revision != hub.doc.archive_revision).then_some(revision),
        ))
    }
}
