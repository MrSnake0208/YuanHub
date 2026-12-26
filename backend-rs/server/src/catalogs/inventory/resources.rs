use super::*;
use draw::{DrawRequest, bad};
fn stale() -> Error {
    err(409, "inventory_state_stale", "库存已变更，请重新读取并核对")
}
fn existing(d: &Document, identity: &str) -> Result<Value> {
    if d.get_str("resourceRequestIdentity").ok() != Some(identity) {
        return Err(err(
            409,
            "record_conflict",
            "操作编号已用于其他内容，请核对操作历史",
        ));
    }
    dto(d, None, None)
}
impl Catalogs {
    async fn agent_name(&self, id: &str, game: &str, tx: &mut Tx) -> Result<String> {
        let ag = self
            .agent(id, tx)
            .await?
            .ok_or_else(|| bad(format!("密探 {id} 不在当前图鉴中")))?;
        if !ag.supports(game) {
            return Err(bad(format!("{}不适用于当前游戏", ag.name)));
        }
        Ok(ag.name)
    }
    async fn cutoff(&self, q: &Document, id: &str, baseline: Time, tx: &mut Tx) -> Result<Time> {
        let mut filter = q.clone();
        filter.extend(doc! {"entries.id":id,"effectiveAt":{"$gt":date(baseline)}});
        let d = self
            .rows(LOG)
            .find_one(filter)
            .projection(doc! {"effectiveAt":1})
            .sort(doc! {"effectiveAt":-1})
            .session(tx)
            .await
            .map_err(failure)?;
        d.as_ref()
            .map(|d| time(d, "effectiveAt"))
            .transpose()
            .map(|v| v.unwrap_or(baseline))
    }
    pub(super) async fn resources(&self, c: &Command) -> Result<Value> {
        let u = &c.user;
        if c.op == DrawContext {
            let a = c.account()?;
            let mut tx = self.begin().await.map_err(discard)?;
            let game = self.game(u, a, Some(&mut tx)).await.map_err(|e| {
                if e.status == 404 {
                    err(404, "account_not_found", "游戏账号不存在")
                } else {
                    e
                }
            })?;
            let (entity, ids) = if let Some(v) = c.param("agent_ids") {
                let ids: Vec<_> = v.split(',').collect();
                let mut seen = HashSet::new();
                if ids.len() > 100
                    || ids
                        .iter()
                        .any(|id| !valid_text(id, 128) || !seen.insert(id))
                {
                    return Err(bad("请选择 1–100 位不重复的密探"));
                }
                for id in &ids {
                    self.agent_name(id, &game, &mut tx).await?;
                }
                ("agent", ids)
            } else {
                ("item", draw::ITEMS.iter().map(|(id, _)| *id).collect())
            };
            let stock = self.load_stock(u, a, entity, &mut tx).await?;
            let revision = self.revision(u, a, &mut tx).await?;
            let mut balances = json!({});
            let mut cutoffs = json!({});
            let q = scoped(u, a, doc! {"entityType":entity});
            for id in ids {
                if let Some(t) = stock.baseline(entity, id) {
                    balances[id] = json!(stock.entries.get(id).map_or(0, |b| b.count));
                    cutoffs[id] = json!(self.cutoff(&q, id, t, &mut tx).await?);
                } else {
                    balances[id] = Value::Null;
                    cutoffs[id] = Value::Null;
                }
            }
            tx.commit_transaction().await.map_err(failure)?;
            return Ok(
                json!({"account_id":a,"game":game,"inventory_revision":revision,"balances":balances,"earliest_backfill_at":cutoffs}),
            );
        }
        let req = DrawRequest::parse(c.body.clone(), Utc::now())?;
        let a = &req.account_id;
        self.game(u, a, None).await?;
        let id = format!("yuanhub:draw:{}", req.operation_id);
        let identity = serde_json::to_string(&req).map_err(discard)?;
        let q = scoped(u, a, doc! {"recordId":&id});
        if let Some(d) = self.rows(LOG).find_one(q.clone()).await.map_err(failure)? {
            return existing(&d, &identity);
        }
        match self.draw_command(u, &req, &id, &identity, &q).await {
            Err(e) if matches!(e.code, "duplicate" | "inventory_busy" | "commit_unknown") => {
                if let Some(d) = self.rows(LOG).find_one(q).await.map_err(failure)? {
                    return existing(&d, &identity);
                }
                Err(if e.code == "commit_unknown" {
                    err(
                        503,
                        "draw_resource_result_unknown",
                        "结果尚未确认，请原样重试",
                    )
                } else {
                    stale()
                })
            }
            result => result,
        }
    }
    async fn draw_command(
        &self,
        u: &str,
        req: &DrawRequest,
        id: &str,
        identity: &str,
        q: &Document,
    ) -> Result<Value> {
        let mut tx = self.begin().await.map_err(discard)?;
        let a = &req.account_id;
        let game = self.game(u, a, Some(&mut tx)).await?;
        if let Some(d) = self
            .rows(LOG)
            .find_one(q.clone())
            .session(&mut tx)
            .await
            .map_err(failure)?
        {
            return existing(&d, identity);
        }
        if game != req.game {
            return Err(err(
                409,
                "account_state_stale",
                "游戏版本已变更，请重新读取",
            ));
        }
        let entity = req.entity_type.as_deref().unwrap_or("item");
        let (channel, entries) = if let Some(entries) = &req.entries {
            if req.action != "use" {
                return Err(bad("密探心纸仅支持记录使用"));
            }
            if !valid_text(req.channel.trim(), 64) {
                return Err(bad("请填写 1–64 字的心纸用途"));
            }
            let mut out = vec![];
            for e in entries {
                let name = self.agent_name(&e.id, &game, &mut tx).await?;
                if !(1..=MAX).contains(&e.quantity) {
                    return Err(bad(format!("{name}心纸数量必须为有效正整数")));
                }
                out.push(Entry {
                    id: e.id.clone(),
                    count: -e.quantity,
                    name: Some(name),
                    original: None,
                });
            }
            (format!("心纸使用 · {}", req.channel.trim()), out)
        } else {
            req.item_changes()?
        };
        self.fence(&owner_filter(u, a), &game, &mut tx)
            .await
            .map_err(|e| {
                if e.0 == 409 {
                    err(409, "account_state_stale", "游戏账号已变更，请重新读取")
                } else {
                    storage()
                }
            })?;
        if self
            .rows(TRASH)
            .find_one(q.clone())
            .session(&mut tx)
            .await
            .map_err(failure)?
            .is_some()
        {
            return Err(err(
                409,
                "draw_resource_operation_deleted",
                "这笔操作已删除，请到操作历史恢复",
            ));
        }
        let mut s = self.load_stock(u, a, entity, &mut tx).await?;
        let received = now();
        let label = |e: &Entry| {
            format!(
                "{}{}",
                e.name.as_deref().unwrap_or_default(),
                if entity == "agent" { "心纸" } else { "" }
            )
        };
        let baseline = |s: &Stock, e: &Entry| {
            s.baseline(entity, &e.id).ok_or_else(|| {
                err(
                    409,
                    "draw_resource_inventory_unknown",
                    format!("请先盘点{}库存", label(e)),
                )
            })
        };
        if let Some(at) = req.occurred_at {
            if at > received {
                return Err(bad("发生时间不能晚于现在"));
            }
            let mut latest = None;
            let q = scoped(u, a, doc! {"entityType":entity});
            for e in &entries {
                let cutoff = self.cutoff(&q, &e.id, baseline(&s, e)?, &mut tx).await?;
                if latest.is_none_or(|(t, _)| cutoff > t) {
                    latest = Some((cutoff, e));
                }
            }
            if let Some((t, e)) = latest
                && at <= t
            {
                return Err(err(
                    409,
                    "draw_resource_backfill_too_early",
                    format!(
                        "{}的发生时间须晚于 {}（最近一次盘点或变动）",
                        label(e),
                        t.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)
                    ),
                ));
            }
        }
        for e in &entries {
            if received <= baseline(&s, e)? {
                return Err(err(
                    409,
                    "draw_resource_baseline_ahead",
                    format!(
                        "{}库存盘点时间尚未过去，请核对后重试",
                        if entity == "agent" {
                            label(e)
                        } else {
                            String::new()
                        }
                    ),
                ));
            }
            let b = s.entries.entry(e.id.clone()).or_default();
            b.count = b.count.checked_add(e.count).ok_or_else(storage)?;
            if b.count < 0 {
                return Err(err(
                    409,
                    "insufficient_inventory",
                    format!("{}库存不足", label(e)),
                ));
            }
            if b.count > MAX {
                return Err(bad(format!("{}库存超过支持上限", label(e))));
            }
        }
        let revision = self
            .bump(u, a, Some(req.expected_inventory_revision), &mut tx)
            .await?;
        s.updated = Some(received);
        self.save_stock(u, a, entity, &s, &mut tx).await?;
        let r = Record {
            account_id: a.clone(),
            record_id: id.into(),
            record_type: if req.action == "gain" {
                REWARD
            } else {
                "resource_delta"
            }
            .into(),
            entity_type: entity.into(),
            acquisition_channel: Some(channel),
            stamina_cost: None,
            dispatch_hours: None,
            effective_at: req.occurred_at.unwrap_or(received),
            snapshot_scope: None,
            entries,
        };
        let mut d = record_doc(
            u,
            &r,
            &Producer {
                platform: "yuanhub".into(),
                version: None,
            },
            APPLIED,
            received,
        );
        d.insert("resourceRevision", revision);
        d.insert("resourceRequestIdentity", identity);
        self.rows(LOG)
            .insert_one(&d)
            .session(&mut tx)
            .await
            .map_err(failure)?;
        tx.commit_transaction().await.map_err(failure)?;
        self.changed(u, a, "inventory_changed").await;
        dto(&d, None, None)
    }
}
