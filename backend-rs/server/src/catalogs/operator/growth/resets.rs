use super::*;
use writes::Movement;

fn baselines(row: &Document) -> Result<reset::Baselines> {
    let d = row.get_document("inventoryBaselines").map_err(discard)?;
    d.keys()
        .map(|id| Ok((id.clone(), optional_time(d, id)?.ok_or_else(storage)?)))
        .collect()
}
impl Catalogs {
    async fn reset_receipt(&self, c: &Command, game: &str, tx: &mut Tx) -> Result<Document> {
        let mut q = scoped(c, game);
        q.insert("_id", &c.id);
        self.rows(RESETS)
            .find_one(q)
            .session(tx)
            .await
            .map_err(mongo)?
            .ok_or_else(reset::missing)
    }
    async fn reset_history(&self, c: &Command, game: &str, tx: &mut Tx) -> Result<Value> {
        let cat = self
            .in_tx(CATALOG, doc! {"operatorId":&c.id}, tx)
            .await?
            .unwrap_or_default();
        let mut q = scoped(c, game);
        q.extend(doc!{"operatorId":cat["sp_of"].as_str().unwrap_or(&c.id),"_id":{"$lt":c.body["cursor"].as_str().unwrap_or("~")}});
        let mut cursor = self
            .rows(RESETS)
            .find(q)
            .sort(doc! {"_id":-1})
            .limit(21)
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        let mut items: Vec<Value> = vec![];
        let mut next = Value::Null;
        while let Some(r) = cursor.next(&mut *tx).await {
            let row = r.map_err(mongo)?;
            if items.len() == 20 {
                next = items[19]["id"].clone();
                break;
            }
            items.push(reset_response(&row)?);
        }
        Ok(json!({"items":items,"next_cursor":next}))
    }
    pub(in crate::catalogs::operator) async fn reset_in_session(
        &self,
        c: &Command,
        tx: &mut Tx,
    ) -> Result<GrowthResult> {
        let (u, a) = (&c.user, &c.account);
        let game = c.game.as_deref().ok_or_else(storage)?;
        if c.op == ResetHistory {
            return Ok(GrowthResult::read(self.reset_history(c, game, tx).await?));
        }
        if matches!(c.op, ResetPreview | ResetUndoPreview) {
            let receipt = if c.op == ResetUndoPreview {
                Some(self.reset_receipt(c, game, tx).await?)
            } else {
                None
            };
            let id = if let Some(row) = &receipt {
                row.get_str("operatorId").map_err(discard)?
            } else {
                s(&c.body["operator_id"])
            };
            let view = self.growth_state(c, game, id, tx).await?;
            let before = reset::group(&view.entries, view.full)?;
            let rev = self.revision(u, a, tx).await.map_err(inventory_error)?;
            let stock = self
                .load_stock(u, a, "item", tx)
                .await
                .map_err(inventory_error)?;
            let mut plan = if let Some(row) = &receipt {
                reset::Plan::undo(
                    read_group(row, "after")?,
                    amounts(row)?,
                    &baselines(row)?,
                    undone(row)?,
                    &before,
                    &stock,
                )?
            } else {
                reset::Plan::estimate(&c.body, &view.subject, &view.base, &view.entries, before)?
            };
            let token = format!("reset_preview_{}", Uuid::new_v4());
            let now = Utc::now();
            let (v, baselines) = plan.preview(&stock, rev, now, &token)?;
            let binding = ResetBinding {
                operator: if receipt.is_some() {
                    id.to_owned()
                } else {
                    view.members.first().ok_or_else(storage)?.clone()
                },
                before: plan.before,
                refunds: plan.refunds,
                baselines,
                undo_id: receipt.map(|_| c.id.clone()),
            };
            self.operators
                .previews
                .store(c, token, rev, now, Some(binding), !plan.blockers.is_empty())
                .await;
            return Ok(GrowthResult::read(v));
        }
        if !matches!(c.op, ResetUndo | ResetExecute) {
            return Err(storage());
        }
        let preview = self.operators.previews.find(c).await?;
        let bind = preview.reset.ok_or_else(reset::expired)?;
        let original = if c.op == ResetUndo {
            let row = self.reset_receipt(c, game, tx).await?;
            if undone(&row)? {
                return Ok(GrowthResult::read(reset_response(&row)?));
            }
            if row.get_str("operatorId").map_err(discard)? != bind.operator
                || read_group(&row, "after")? != bind.before
                || baselines(&row)? != bind.baselines
                || amounts(&row)?
                    .into_iter()
                    .any(|(k, n)| bind.refunds.get(&k).copied() != n.checked_neg())
            {
                return Err(reset::conflict());
            }
            Some(read_group(&row, "before")?)
        } else {
            None
        };
        self.fence(&owner(c), game, tx).await?;
        let mut view = self.growth_state(c, game, &bind.operator, tx).await?;
        if reset::group(&view.entries, view.full)? != bind.before || bind.before.is_empty() {
            return Err(reset::conflict());
        }
        if self.revision(u, a, tx).await.map_err(inventory_error)? != preview.revision {
            return Err(reset::stock_conflict());
        }
        let stock = self
            .load_stock(u, a, "item", tx)
            .await
            .map_err(inventory_error)?;
        if stock.updated.is_none() {
            return Err(err(409, "reset_inventory_unknown", "请先盘点相关库存"));
        }
        if bind
            .baselines
            .iter()
            .any(|(id, t)| stock.baseline("item", id) != Some(*t) || Utc::now() <= *t)
        {
            return Err(err(
                409,
                "reset_inventory_conflict",
                "相关库存已被盘点覆盖，请重新核对",
            ));
        }
        let now = time();
        let undo = c.op == ResetUndo;
        let id = if undo {
            c.id.clone()
        } else {
            format!("reset_{}_{}", now.timestamp_millis(), Uuid::new_v4())
        };
        reset::update(&mut view.entries, original.as_ref(), now)?;
        self.cas_growth(c, game, &view.raw, &view.encode_growth(None)?, now, tx)
            .await?;
        for member in bind.before.keys() {
            let correction = format!("{id}{}:growth:{member}", if undo { ":undo" } else { "" });
            self.correction(c, &correction, member, &view.entries[member], now, tx)
                .await?;
        }
        let revision = self
            .bump(u, a, Some(preview.revision), tx)
            .await
            .map_err(inventory_error)?;
        let name = view.subject["name"].as_str().unwrap_or(&bind.operator);
        let channel = format!(
            "{name} · {}",
            if undo {
                "撤销密探重置"
            } else {
                "密探重置返还"
            }
        );
        self.save_movement(
            c,
            stock,
            Movement {
                transaction: &id,
                entity: "item",
                amounts: bind.refunds.clone(),
                revision,
                now,
                channel,
            },
            tx,
        )
        .await?;
        let receipt = if undo {
            self.mark_undone(c, now, tx).await?
        } else {
            let mut refunds = Document::new();
            let mut at = Document::new();
            for (k, n) in bind.refunds {
                refunds.insert(k, n);
            }
            for (k, t) in bind.baselines {
                at.insert(k, date(t));
            }
            let row = doc! {"_id":&id,"userId":u,"accountId":a,"game":game,"operatorId":bind.operator,
            "idempotencyKey":key(c)?,"requestIdentity":identity(c),"before":group_doc(&bind.before)?,
            "after":group_doc(&reset::group(&view.entries,view.full)?)?,"refunds":refunds,
            "inventoryBaselines":at,"createdAt":date(now),"_class":"com.lhs.share.hub.repository.entity.OperatorResetTransaction"};
            self.rows(RESETS)
                .insert_one(&row)
                .session(tx)
                .await
                .map_err(mongo)?;
            row
        };
        Ok(GrowthResult {
            data: reset_response(&receipt)?,
            event: Some(("operator_reset", json!({"transaction_id":id}))),
        })
    }
}
