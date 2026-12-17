use super::*;
fn receipt(v: &Value) -> Value {
    json!({"scan_id":v["scan_id"],"status":"synced","account_id":v["account_id"],"generation":v["generation"],"revision":v["revision"],"recovery_point_id":v["recovery_point_id"],"inheritance_pending":v["inheritance_pending"]})
}
fn payload(v: &Value) -> Result<Value> {
    serde_json::from_str(s(&v["payload"])).map_err(|_| storage())
}
fn without_id(mut v: Value) -> Result<Value> {
    let m = v.as_object_mut().ok_or_else(storage)?;
    m.remove("scan_id");
    m.remove("scanId");
    Ok(v)
}
fn resolution(item: &Value) -> Value {
    let r = &item["resolution"];
    json!({"operation_id":r["operation_id"],"source_recovery_point_id":item["source_recovery_point_id"],"target_generation":item["target_generation"],"revision":r["revision"],"action":r["action"]})
}
impl Catalogs {
    async fn scan_receipt(
        &self,
        c: &Command,
        request: &Value,
        tx: &mut Tx,
    ) -> Result<Option<Value>> {
        let owner = owner_filter(&c.user, &c.account);
        let mut q = owner.clone();
        q.insert("scanId", s(&request["scan_id"]));
        if let Some(v) = self.in_tx(SYNCS, q, tx).await? {
            if payload(&v)? != *request {
                return Err(err(
                    409,
                    "star_sync_scan_conflict",
                    "同一扫描批次已保存不同内容",
                ));
            }
            return Ok(Some(receipt(&v)));
        }
        if c.op != Import && c.op != Preview || c.body["source_format"] != "local-ocr" {
            return Ok(None);
        }
        let comparison = without_id(request.clone())?;
        let mut rows = self
            .rows(SYNCS)
            .find(owner)
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        while rows.advance(&mut *tx).await.map_err(mongo)? {
            let v = read(rows.deserialize_current().map_err(mongo)?)?;
            if without_id(payload(&v)?)? == comparison {
                return Ok(Some(receipt(&v)));
            }
        }
        Ok(None)
    }
    pub(super) async fn star_scan(&self, c: &Command, game: &str) -> Result<Value> {
        let (u, a) = (&c.user, &c.account);
        let owner = owner_filter(u, a);
        if c.op == Status {
            let mut q = owner;
            q.insert("scanId", &c.id);
            return self
                .one(SYNCS, q)
                .await?
                .as_ref()
                .map(receipt)
                .ok_or_else(|| {
                    err(
                        404,
                        "star_sync_not_found",
                        "扫描批次尚未成功保存，可安全重试原批次",
                    )
                });
        }
        if c.op == Pending {
            let Some(item) = self
                .one(PENDING, owner.clone())
                .await?
                .filter(|v| v["resolution"].is_null())
            else {
                return Ok(Value::Null);
            };
            let id = item["source_recovery_point_id"]
                .as_str()
                .ok_or_else(storage)?;
            let mut q = owner;
            q.insert("recoveryPointId", id);
            let point = self.one(POINTS, q).await?.ok_or_else(storage)?;
            let mut source = snapshot(&point["state"]);
            source["plan_targets"] = json!(active(&source));
            return Ok(
                json!({"account_id":a,"source_recovery_point_id":id,"source_generation":point["source_generation"],"target_generation":item["target_generation"],"source_state":source}),
            );
        }
        let manual = matches!(c.op, Import | Preview);
        let body = &c.body;
        let request = if manual {
            sync::manual(body, c.op == Preview)?;
            sync::wire(&body["document"])?
        } else {
            sync::wire(body)?
        };
        if request.get("scope").is_some() && c.op != Scoped {
            return Err(err(
                422,
                "star_sync_invalid",
                if manual {
                    "网页补传需要完整的星石背包"
                } else {
                    "自定义扫描请使用范围同步接口"
                },
            ));
        }
        if request.get("scope").is_none() && c.op == Scoped {
            return Err(err(422, "star_sync_invalid", "请指定自定义扫描范围"));
        }
        if manual && body["game"] != game {
            return Err(err(
                409,
                "star_sync_account_changed",
                "目标账号游戏版本已变化，请重新选择文件",
            ));
        }
        sync::validate(&request, game)?;
        let mut session = self.db.client().start_session().await.map_err(mongo)?;
        let existing = self.scan_receipt(c, &request, &mut session).await?;
        if c.op == Preview {
            if existing.is_none()
                && self
                    .one(PENDING, owner.clone())
                    .await?
                    .is_some_and(|p| p["resolution"].is_null())
            {
                return Err(err(
                    409,
                    "star_plan_inheritance_pending",
                    "旧养成计划仍待继承，请先在养成计划中确认继承或放弃，再重新导入",
                ));
            }
            let before = self.one(STATE, owner).await?.unwrap_or_default();
            return Ok(
                json!({"account_id":a,"game":game,"generation":epoch(&before)?,"revision":rev(&before)?,"already_synced":existing.is_some()}),
            );
        }
        if let Some(v) = existing {
            return Ok(v);
        }
        let before = self.one(STATE, owner).await?.unwrap_or_default();
        if manual && check(&before, body).is_err() {
            return Err(err(
                409,
                "star_state_revision_conflict",
                "预览后云端背包已变化，请重新选择文件并确认",
            ));
        }
        let mut tx = self.begin().await?;
        let mut w = Work::new(self, u, a, &mut tx);
        let result = w.commit_scan(c, game, &request, &before).await;
        match w.finish(result).await {
            Err(e) if e.0 == 409 => {
                if let Some(v) = self.scan_receipt(c, &request, &mut session).await? {
                    return Ok(v);
                }
                Err(if transient(&e) {
                    err(
                        409,
                        "star_state_revision_conflict",
                        "背包或账号已变化，请重新读取后再同步",
                    )
                } else {
                    e
                })
            }
            r => r,
        }
    }
}
impl Work<'_> {
    async fn protect(&mut self, id: &str, flag: bool) -> Result<()> {
        let q = self.owner(doc! {"recoveryPointId":id});
        let result = self
            .db
            .rows(POINTS)
            .update_one(q, doc! {"$set":{"inheritanceProtected":flag}})
            .session(&mut *self.tx)
            .await
            .map_err(mongo)?;
        if result.matched_count != 1 {
            return Err(storage());
        }
        Ok(())
    }
    async fn commit_scan(
        &mut self,
        c: &Command,
        game: &str,
        r: &Value,
        before: &Value,
    ) -> Result<Value> {
        if let Some(v) = self.db.scan_receipt(c, r, self.tx).await? {
            return Ok(v);
        }
        self.lifecycle(
            game,
            "star_sync_account_changed",
            "绑定账号已变化，请重新连接",
        )
        .await?;
        let pending = self.get(PENDING, doc! {}).await?;
        if !pending.is_null() && pending["resolution"].is_null() {
            return Err(err(
                409,
                "star_plan_inheritance_pending",
                "旧养成计划仍待继承，暂不能用新扫描覆盖；旧计划来源已安全保留",
            ));
        }
        let mut entries = array(&r["inventory"]).to_vec();
        for e in &mut entries {
            e["instance_id"] = json!(Uuid::new_v4().to_string())
        }
        let bag=r.get("bag").cloned().unwrap_or_else(||json!({"current_count":r["scope"].is_null().then_some(entries.len()),"capacity":null}));
        let experience = r
            .get("experience")
            .cloned()
            .unwrap_or_else(|| fields(&before["experience"], "orange purple white"));
        let b = json!({"expected_generation":epoch(before)?,"expected_revision":rev(before)?,"inventory":entries,"plan_targets":{},"experience":experience,"bag":bag,"reason":"pre_ocr_rebuild"});
        let state = self.get(STATE, doc! {}).await?;
        let account = self.get("sub_accounts", doc! {}).await?;
        let out = self.rebuild(&b, &account, &state, None).await?;
        let source = out["recovery_point"]["recovery_point_id"].as_str();
        let unfinished = source.is_some() && !active(&state).is_empty();
        let g = epoch(&out["state"])?;
        let scan = s(&r["scan_id"]);
        if unfinished {
            let id = source.ok_or_else(storage)?;
            self.protect(id, true).await?;
            let d = doc! {"_id":self.key(),"userId":self.u,"accountId":self.a,"sourceRecoveryPointId":id,"targetGeneration":g,"scanId":scan,"createdAt":self.now,"_class":class("StarPlanInheritancePending")};
            let q = doc! {"_id":self.key(),"userId":self.u,"accountId":self.a};
            self.db
                .rows(PENDING)
                .replace_one(q, d)
                .upsert(true)
                .session(&mut *self.tx)
                .await
                .map_err(mongo)?;
        }
        let mut row = doc! {"_id":format!("{}:{scan}",self.key()),"userId":self.u,"accountId":self.a,"scanId":scan,"payload":r.to_string(),"generation":g,"revision":rev(&out["state"])?,"inheritancePending":unfinished,"createdAt":self.now,"_class":class("StarInventorySync")};
        if let Some(id) = source {
            row.insert("recoveryPointId", id);
        }
        self.db
            .rows(SYNCS)
            .insert_one(&row)
            .session(&mut *self.tx)
            .await
            .map_err(mongo)?;
        self.events.push((
            "star_inventory_synced",
            json!({"scan_id":scan,"generation":g,"inheritance_pending":unfinished}),
        ));
        Ok(receipt(&read(row)?))
    }
    pub(super) async fn resolve(
        &mut self,
        c: &Command,
        state: &Value,
        game: &str,
    ) -> Result<Value> {
        let confirm = c.op == Confirm;
        let action = if confirm { "confirm" } else { "discard" };
        let b = sync::resolution(&c.body, confirm)?;
        self.lifecycle(
            game,
            "star_sync_account_changed",
            "绑定账号已变化，请重新加载",
        )
        .await?;
        let mut item = self.get(PENDING, doc! {}).await?;
        if item.is_null() {
            return Err(err(
                409,
                "star_plan_inheritance_not_pending",
                "这份旧计划已处理或不存在，请重新加载",
            ));
        }
        let id = s(&b["source_recovery_point_id"]);
        let g = epoch(state)?;
        if item["source_recovery_point_id"] != id
            || item["target_generation"] != b["expected_generation"]
            || item["target_generation"] != g
        {
            return Err(err(
                409,
                "star_generation_changed",
                "背包或旧计划来源已变化，本次处理未保存",
            ));
        }
        let prior = &item["resolution"];
        if !prior.is_null() {
            if prior["operation_id"] != b["operation_id"]
                || prior["action"] != action
                || payload(prior)? != b
            {
                return Err(err(
                    409,
                    "star_plan_inheritance_resolved",
                    "这份旧计划已在其他窗口处理，请重新加载",
                ));
            }
            return Ok(resolution(&item));
        }
        check(state, &b)?;
        self.fence(state).await?;
        let source = self.get(POINTS, doc! {"recoveryPointId":id}).await?;
        if source.is_null() {
            return Err(err(
                409,
                "star_plan_inheritance_source_missing",
                "旧计划恢复点未找到，待办仍保留，请联系维护者",
            ));
        }
        if source["inheritance_protected"] != true {
            return Err(err(
                409,
                "star_plan_inheritance_source_changed",
                "旧计划来源状态已变化，请重新读取",
            ));
        }
        if confirm && !active(state).is_empty() {
            return Err(err(
                409,
                "star_plan_inheritance_plan_exists",
                "当前已有养成计划，不能覆盖；请先处理当前计划",
            ));
        }
        let mut revision = rev(state)?;
        if confirm && b["plan_targets"] != json!({}) {
            let mut patch = snapshot(state);
            for entry in patch["inventory"].as_array_mut().ok_or_else(storage)? {
                entry
                    .as_object_mut()
                    .ok_or_else(storage)?
                    .remove("breakthrough_stage");
            }
            for k in ["expected_generation", "expected_revision", "plan_targets"] {
                patch[k] = b[k].clone()
            }
            let account = self.get("sub_accounts", doc! {}).await?;
            revision = rev(&self.patch(&patch, &account, state, false).await?["state"])?;
        }
        let resolved = doc! {"operationId":s(&b["operation_id"]),"action":action,"payload":b.to_string(),"revision":revision};
        let q=self.owner(doc!{"_id":self.key(),"resolution":null,"sourceRecoveryPointId":id,"targetGeneration":g});
        let result = self
            .db
            .rows(PENDING)
            .update_one(q, doc! {"$set":{"resolution":&resolved}})
            .session(&mut *self.tx)
            .await
            .map_err(mongo)?;
        if result.matched_count != 1 {
            return Err(err(
                409,
                "star_plan_inheritance_conflict",
                "账号、背包或待继承计划已变化，请重新读取",
            ));
        }
        self.protect(id, false).await?;
        self.prune_points().await?;
        self.events.push((
            "star_plan_inheritance_resolved",
            json!({"source_recovery_point_id":id,"generation":g}),
        ));
        item["resolution"] = read(resolved)?;
        Ok(resolution(&item))
    }
}
