use super::*;
use Manage::*;
use chrono::Utc;
use uuid::Uuid;
fn changed() -> Error {
    business(409, "连接权限已变化，请刷新后重新确认")
}
fn codes(names: &[String]) -> Result<Vec<i32>> {
    names
        .iter()
        .map(|n| code(n).ok_or_else(|| business(400, format!("未知 scope: {n}"))))
        .collect()
}
impl Token {
    fn version(&self, store: &Catalogs, a: Option<&Account>) -> String {
        self.auth.version(
            [
                &self.user,
                &self.account,
                &self.id,
                a.map_or("null", |x| &x.game),
                &a.map(|x| x.created.timestamp_millis().to_string())
                    .unwrap_or_else(|| "null".into()),
                &a.and_then(|x| x.game_changed)
                    .map(|v| v.timestamp_millis().to_string())
                    .unwrap_or_else(|| "null".into()),
            ],
            &store.accounts.system.features.release.full_revision,
            store.tokens.policy,
        )
    }
    fn secret(&self, store: &Catalogs) -> Option<String> {
        store
            .tokens
            .cipher
            .read(&self.hash, self.encrypted.as_deref(), &self.id, &self.user)
    }
    fn response(
        &self,
        store: &Catalogs,
        a: Option<&Account>,
        access: &Access,
        secret: Option<&str>,
    ) -> Value {
        let mut v = json!({"token_id":self.id});
        if let Some(secret) = secret {
            v["token"] = json!(secret)
        }
        v["account_id"] = json!(self.account);
        v["account_name"] = json!(a.map_or("已删除账号", |x| x.name.as_str()));
        v["remark"] = json!(self.auth.remark);
        v["scopes"] = json!(keys(&access.effective));
        v["created_at"] = json!(self.created);
        if secret.is_none() {
            v["token_hint"] = json!(self.secret(store).map(|s| {
                s.chars()
                    .skip(s.chars().count().saturating_sub(4))
                    .collect::<String>()
            }))
        }
        v["preset_kind"] = json!(self.auth.preset_kind);
        v["version"] = json!(self.version(store, a));
        v["authorization_version"] = json!(self.auth.authorization_version.unwrap_or_default());
        v["granted_scopes"] = json!(keys(&access.ceiling));
        v["stored_scopes"] = json!(keys(&self.auth.scope));
        v
    }
}
impl Catalogs {
    fn grant_features(&self, scopes: &[i32]) -> Result<()> {
        for c in scopes {
            match c {
                20006 => self.feature("taskExecution")?,
                10002 | 20002 => {
                    self.feature("dataSync")?;
                    if !self.explicit_sync() {
                        self.feature("syncDownload")?
                    }
                }
                20004 | 30005 | 30003 | 50002 | 50004 | 60001 => {
                    self.feature("dataSync")?;
                    self.feature("syncDownload")?
                }
                _ => self.feature("syncDownload")?,
            }
        }
        Ok(())
    }
    async fn preview_grant(&self, u: &str, add: &[i32], old: &[i32]) -> Result<()> {
        if add.contains(&20006) && !old.contains(&20006) && !self.training_allowed(u).await? {
            return Err(business(403, PREVIEW));
        }
        Ok(())
    }
    pub(super) async fn management(&self, u: &str, op: Manage) -> Result<Value> {
        let mut tx = self.db.client().start_session().await.map_err(storage)?;
        if matches!(op, Create(_) | Update(..) | Delete(..)) {
            tx.start_transaction().await.map_err(storage)?
        }
        match op {
            List => {
                let mut rows = self
                    .rows(TOKENS)
                    .find(doc! {"userId":u})
                    .sort(doc! {"createTime":-1})
                    .session(&mut tx)
                    .await
                    .map_err(storage)?;
                let mut out = vec![];
                while let Some(row) = rows.next(&mut tx).await {
                    let t = Token::read(row.map_err(storage)?)?;
                    if t.user != u {
                        return Err(Error::Storage);
                    }
                    let a = self.token_account(u, &t.account, &mut tx).await?;
                    let access = self.access(&t, a.as_ref(), None, &mut tx).await?;
                    out.push(t.response(self, a.as_ref(), &access, None))
                }
                Ok(Value::Array(out))
            }
            Create(input) => {
                let scopes = codes(&input.scopes)?;
                if scopes.is_empty() {
                    return Err(business(400, "scopes 不能为空"));
                }
                if scopes.iter().any(|c| SYNC.contains(c)) {
                    return Err(business(403, "招募同步权限由 YuanAssist 预设自动授予"));
                }
                if union(&scopes, &[]).len() != scopes.len() {
                    return Err(business(400, "scopes 不得重复"));
                }
                self.beta_access(u).await?;
                self.tools(u).await?;
                self.preview_grant(u, &scopes, &[]).await?;
                let a = self
                    .token_account(u, &input.account_id, &mut tx)
                    .await?
                    .ok_or_else(missing)?;
                let q = owner_filter(u, &a.account);
                if self
                    .rows(TOKENS)
                    .count_documents(q.clone())
                    .session(&mut tx)
                    .await
                    .map_err(storage)?
                    >= 5
                {
                    return Err(business(
                        429,
                        "该子账号的第三方API Token已达上限（最多5个）",
                    ));
                }
                let ceiling = match input.preset_kind.as_deref() {
                    None => scopes.clone(),
                    Some(PRESET) if contains_all(&scopes, BASE) => union(&scopes, EXTRA),
                    _ => return Err(business(400, "连接预设或基础权限无效")),
                };
                if (input.preset_kind.is_some() || input.confirmed_scopes.is_some())
                    && !confirmed(input.confirmed_scopes.as_deref(), &ceiling, true)
                {
                    return Err(business(409, "请确认全部连接权限"));
                }
                self.grant_features(&ceiling)?;
                let id = Uuid::new_v4().to_string();
                let secret = Uuid::new_v4().simple().to_string();
                let now = Utc::now();
                let mut row = doc! {"_id":&id,"userId":u,"accountId":&a.account,"token":digest(&secret),"encryptedSecret":self.tokens.cipher.seal(&secret,&id,u)?,"scope":scopes,"authorizationVersion":1_i64,"grantedScopes":ceiling,"grantEvidence":"confirmed-v1","createTime":DateTime::from_millis(now.timestamp_millis()),"_class":"com.lhs.share.hub.repository.entity.OpenApiToken"};
                if let Some(s) = input.preset_kind {
                    row.insert("presetKind", s);
                    row.insert("presetRevision", PRESET_REVISION);
                }
                if let Some(s) = input.remark {
                    row.insert("remark", s);
                }
                let mut t = Token::read(row.clone())?;
                t.created = now;
                self.fence(&q, &a.game, &mut tx).await.map_err(|e| {
                    if e.0 == 409 {
                        business(409, "游戏账号已变化，请刷新后重试")
                    } else {
                        Error::Storage
                    }
                })?;
                self.rows(TOKENS)
                    .insert_one(row)
                    .session(&mut tx)
                    .await
                    .map_err(storage)?;
                tx.commit_transaction().await.map_err(storage)?;
                Ok(t.response(
                    self,
                    Some(&a),
                    &t.auth.access(self.tokens.policy, &[]),
                    Some(&secret),
                ))
            }
            Secret(ref id) | First(ref id) => {
                self.tools(u).await?;
                self.beta_access(u).await?;
                let t = self
                    .owned_token(u, id, &mut tx)
                    .await?
                    .ok_or_else(|| business(404, "token 不存在"))?;
                self.token_account(u, &t.account, &mut tx)
                    .await?
                    .ok_or_else(missing)?;
                if matches!(op, Secret(_)) {
                    return Ok(json!({"token":t.secret(self).ok_or(Error::Storage)?}));
                }
                let mut q = owner_filter(u, &t.account);
                q.extend(doc! {"sourceConnectionId":id,"stockEffect":"applied"});
                let first = self
                    .rows("inventory_records")
                    .find_one(q)
                    .sort(doc! {"receivedAt":1})
                    .session(&mut tx)
                    .await
                    .map_err(storage)?;
                Ok(
                    json!({"connection_id":id,"account_id":t.account,"synced":first.is_some(),"record_id":first.as_ref().map(|r|r.get_str("recordId")).transpose().map_err(storage)?,"received_at":first.as_ref().map(|r|time(r,"receivedAt")).transpose()?,"data_type":"inventory"}),
                )
            }
            Delete(ref id, ref version) | Update(ref id, ref version, _) => {
                let change = if let Update(_, _, ref input) = op {
                    self.beta_access(u).await?;
                    if input.scopes.is_some() || version.is_none() {
                        return Err(changed());
                    }
                    let bad = || business(400, "请明确选择要增加或撤销的权限");
                    let add = codes(&input.grant_scopes).map_err(|_| bad())?;
                    let remove = codes(&input.revoke_scopes).map_err(|_| bad())?;
                    let n = add.len() + remove.len();
                    if n == 0 || union(&add, &remove).len() != n {
                        return Err(bad());
                    }
                    Some((input, add, remove))
                } else {
                    None
                };
                let mut t = self
                    .owned_token(u, id, &mut tx)
                    .await?
                    .ok_or_else(|| business(404, "token 不存在"))?;
                let a = self.token_account(u, &t.account, &mut tx).await?;
                if a.is_none() && change.is_some() {
                    return Err(missing());
                }
                if version.as_deref() != Some(&t.version(self, a.as_ref())) {
                    return Err(changed());
                }
                let q = doc! {"_id":user_id(id),"userId":u,"accountId":&t.account,"scope":&t.auth.scope,"authorizationVersion":t.auth.authorization_version};
                let response = if let Some((input, add, remove)) = change {
                    let before = self.access(&t, a.as_ref(), None, &mut tx).await?;
                    if !contains_all(&before.ceiling, &remove) {
                        return Err(changed());
                    }
                    if add.iter().any(|c| SYNC.contains(c)) {
                        return Err(business(403, "招募同步只能通过预设授权"));
                    }
                    let old = t.auth.clone();
                    let derived = if old.preset_kind.as_deref() == Some(PRESET) {
                        EXTRA
                    } else {
                        &[]
                    };
                    let keep = |values: &[i32], excluded: &[i32]| {
                        values
                            .iter()
                            .copied()
                            .filter(|c| !excluded.contains(c))
                            .collect::<Vec<_>>()
                    };
                    t.auth.scope = union(&keep(&old.scope, &remove), &keep(&add, derived));
                    if t.auth.scope.is_empty() {
                        return Err(business(400, "请直接停用连接"));
                    }
                    t.auth.granted_scopes = Some(union(&keep(&before.ceiling, &remove), &add));
                    t.auth.authorization_version = Some(
                        old.authorization_version
                            .unwrap_or_default()
                            .checked_add(1)
                            .ok_or(Error::Storage)?,
                    );
                    t.auth.grant_evidence = Some(
                        if old.legacy() {
                            "legacy-sync-v1"
                        } else {
                            "confirmed-v1"
                        }
                        .into(),
                    );
                    t.auth.preset_kind = old.identify().map(str::to_owned);
                    t.auth.preset_revision = Some(PRESET_REVISION);
                    let after = self.access(&t, a.as_ref(), None, &mut tx).await?;
                    let gained = keep(&after.effective, &before.effective);
                    if !add.is_empty()
                        || !gained.is_empty()
                        || !contains_all(&old.scope, &t.auth.scope)
                    {
                        self.tools(u).await?;
                        self.grant_features(&union(&add, &gained))?;
                        if !contains_all(&add, &gained)
                            && !confirmed(
                                input.confirmed_scopes.as_deref(),
                                t.auth.granted_scopes.as_deref().unwrap_or_default(),
                                false,
                            )
                        {
                            return Err(changed());
                        }
                        self.preview_grant(u, &add, &old.scope).await?;
                    }
                    let set = doc! {"scope":&t.auth.scope,"grantedScopes":t.auth.granted_scopes.clone(),"authorizationVersion":t.auth.authorization_version,"grantEvidence":t.auth.grant_evidence.clone(),"presetKind":t.auth.preset_kind.clone(),"presetRevision":t.auth.preset_revision};
                    if self
                        .rows(TOKENS)
                        .update_one(q, doc! {"$set":set})
                        .session(&mut tx)
                        .await
                        .map_err(storage)?
                        .modified_count
                        != 1
                    {
                        return Err(changed());
                    }
                    t.response(self, a.as_ref(), &after, None)
                } else {
                    if self
                        .rows(TOKENS)
                        .delete_one(q)
                        .session(&mut tx)
                        .await
                        .map_err(storage)?
                        .deleted_count
                        != 1
                    {
                        return Err(changed());
                    }
                    json!({})
                };
                tx.commit_transaction().await.map_err(storage)?;
                Ok(response)
            }
        }
    }
}
