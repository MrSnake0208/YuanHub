use super::*;
use upgrade::Consumed;
use writes::{Movement, restore_entries};
fn milestone_conflict() -> Error {
    upgrade::undo_conflict("里程碑日期已修改，无法撤销这次升级")
}
fn milestone_scope(c: &Command, game: &str, id: &str) -> Document {
    let mut q = scoped(c, game);
    q.extend(doc! {"_id":profiles::key(&[&c.user,&c.account,game,id]),"operatorId":id});
    q
}
fn snapshot_conflict() -> Error {
    upgrade::undo_conflict("该密探或共享养成的密探已有修改，无法撤销这次升级")
}
impl Catalogs {
    pub(in crate::catalogs::operator) async fn upgrade_in_session(
        &self,
        c: &Command,
        tx: &mut Tx,
    ) -> Result<GrowthResult> {
        let (u, a, b) = (&c.user, &c.account, &c.body);
        if matches!(c.op, UpgradeUndoPreview | UpgradeUndo) {
            return self.undo_upgrade(c, tx).await;
        }
        if !matches!(c.op, UpgradePreview | UpgradeExecute) {
            return Err(storage());
        }
        if c.op == UpgradeExecute {
            self.operators.previews.find(c).await?;
        }
        let game = self.account(u, a, Some(tx)).await?;
        if b["game"] != game {
            return Err(upgrade::target_error("game must match the subaccount game"));
        }
        let id = s(&b["operator_id"]);
        let mut view = self.growth_state(c, &game, id, tx).await?;
        let items = self
            .load_stock(u, a, "item", tx)
            .await
            .map_err(inventory_error)?;
        let agents = self
            .load_stock(u, a, "agent", tx)
            .await
            .map_err(inventory_error)?;
        let rev = self.revision(u, a, tx).await.map_err(inventory_error)?;
        let calc = upgrade::calculate(
            b,
            &view.subject,
            &view.base,
            &view.entries,
            &items,
            &agents,
            rev,
        )?;
        if c.op == UpgradePreview {
            let token = format!("upgrade_preview_{}", Uuid::new_v4().simple());
            let expires = self
                .operators
                .previews
                .store(c, token.clone(), rev, Utc::now(), None, false)
                .await;
            let mut data = calc.preview;
            data["preview_token"] = json!(token);
            data["expires_at"] = json!(expires);
            return Ok(GrowthResult::read(data));
        }
        if b["expected_inventory_revision"] != rev {
            return Err(upgrade::stale_stock());
        }
        let now = time();
        let from = calc.from;
        let consumed = calc.apply(b, &mut view.entries, &view.members, now)?;
        let after = view.encode_growth(Some(id))?;
        let transaction = format!("upgrade_{}", Uuid::new_v4().simple());
        self.fence(&owner(c), &game, tx).await?;
        self.cas_growth(c, &game, &view.raw, &after, now, tx)
            .await?;
        let e = &view.entries[id];
        self.correction(c, &transaction, id, e, now, tx).await?;
        let mut snapshot =
            doc! {"game":&game,"before":&view.raw,"after":after,"addedMilestones":[]};
        if let Some(full) = view.full {
            snapshot.insert("fullBaselineAt", date(full));
        }
        if matches!(s(&b["dimension"]), "huaji" | "awakening") {
            let q = milestone_scope(c, &game, id);
            let prior = self
                .in_tx(MILESTONES, q.clone(), tx)
                .await?
                .unwrap_or_default();
            let mut dates = prior.get("dates").cloned().unwrap_or_else(|| json!({}));
            if !dates.is_object() {
                return Err(storage());
            }
            let today = (now + Duration::hours(8)).date_naive().to_string();
            let added = upgrade::mark_dates(
                &mut dates,
                &view.subject,
                s(&b["dimension"]),
                from,
                b["target"].as_i64().ok_or_else(storage)?,
                &today,
            );
            if !added.is_empty() {
                let mut d = Document::new();
                for (k, v) in dates.as_object().ok_or_else(storage)? {
                    d.insert(k, v.as_str().ok_or_else(storage)?);
                }
                let saved = self
                    .replace_profile(
                        MILESTONES,
                        q,
                        profile::revision(&prior)?,
                        doc! {"dates":d},
                        tx,
                    )
                    .await?;
                snapshot.insert("addedMilestones", added);
                snapshot.insert("milestoneRevision", profile::revision(&saved)?);
            }
        }
        // Revision read and increment share this transaction, including zero-cost upgrades.
        let next = self.bump(u, a, None, tx).await.map_err(inventory_error)?;
        if rev.checked_add(1) != Some(next) {
            return Err(upgrade::stale_stock());
        }
        for (entity, stock) in [("item", items), ("agent", agents)] {
            let amounts = amounts_for(&consumed, entity, &stock, false)?;
            if !amounts.is_empty() {
                self.save_movement(
                    c,
                    stock,
                    Movement {
                        transaction: &transaction,
                        entity,
                        amounts,
                        revision: next,
                        now,
                        channel: "密探养成".into(),
                    },
                    tx,
                )
                .await?;
            }
        }
        let mut row = write(
            &json!({"operator_id":id,"dimension":b["dimension"],"from":from,"to":b["target"],"operator_level":e["level"],"operator_elite":e["elite"],"operator_star_level":e["star_level"],"operator_huaji":e["huaji"],"operator_level_breakthrough_stage":e["level_breakthrough_stage"]}),
            "OperatorUpgradeTransaction",
        )?;
        let costs=consumed.iter().map(|r|doc!{"entityType":&r.entity_type,"_id":&r.id,"count":r.count,"balanceAfter":r.balance_after}).collect::<Vec<_>>();
        row.extend(doc!{"_id":&transaction,"userId":u,"accountId":a,"idempotencyKey":key(c)?,"requestIdentity":identity(c),"operatorRevision":profile::revision(e)?,"inventoryRevision":next,"consumed":costs,"undoSnapshot":snapshot,"createdAt":date(now)});
        self.rows(UPGRADES)
            .insert_one(&row)
            .session(tx)
            .await
            .map_err(mongo)?;
        let event = json!({"account_id":a,"transaction_id":transaction,"operator_id":id,"dimension":b["dimension"],"from":from,"to":b["target"],"consumed":consumed,"operator_revision":e["revision"],"inventory_revision":next,"occurred_at":now});
        Ok(GrowthResult {
            data: upgrade_response(&row)?,
            event: Some(("operator-upgrade", event)),
        })
    }
    async fn undo_upgrade(&self, c: &Command, tx: &mut Tx) -> Result<GrowthResult> {
        let (u, a) = (&c.user, &c.account);
        let game = self
            .account(u, a, Some(tx))
            .await
            .map_err(|e| account_error(c, e))?;
        let mut q = owner(c);
        q.insert("_id", &c.id);
        let row = self
            .rows(UPGRADES)
            .find_one(q.clone())
            .session(&mut *tx)
            .await
            .map_err(mongo)?
            .ok_or_else(upgrade_missing)?;
        verify_game(&row, false, &game)?;
        if undone(&row)? {
            return Ok(GrowthResult::read(self.undo_response(&row, tx).await?));
        }
        let snap = row
            .get_document("undoSnapshot")
            .map_err(|_| upgrade::undo_conflict("这笔历史升级没有保存升级前的状态，无法撤销"))?;
        let id = row.get_str("operatorId").map_err(discard)?;
        let view = self.growth_state(c, &game, id, tx).await?;
        let after = snap.get_document("after").map_err(discard)?;
        if !after.contains_key(id)
            || view.raw != *after
            || view.full != optional_time(snap, "fullBaselineAt")?
        {
            return Err(snapshot_conflict());
        }
        let rev = row.get_i64("inventoryRevision").map_err(discard)?;
        if self.revision(u, a, tx).await.map_err(inventory_error)? != rev {
            return Err(upgrade::inventory_changed());
        }
        let milestone = if !matches!(snap.get("milestoneRevision"), None | Some(Bson::Null)) {
            let expected = snap.get_i64("milestoneRevision").map_err(discard)?;
            let filter = milestone_scope(c, &game, id);
            let old = self
                .rows(MILESTONES)
                .find_one(filter.clone())
                .session(&mut *tx)
                .await
                .map_err(mongo)?
                .ok_or_else(milestone_conflict)?;
            if old.get_i64("revision").ok() != Some(expected) {
                return Err(milestone_conflict());
            }
            let mut dates = old.get_document("dates").map_err(discard)?.clone();
            for k in snap.get_array("addedMilestones").map_err(discard)? {
                dates.remove(k.as_str().ok_or_else(storage)?);
            }
            Some((filter, expected, dates))
        } else {
            None
        };
        if c.op == UpgradeUndoPreview {
            return Ok(GrowthResult::read(self.undo_response(&row, tx).await?));
        }
        self.fence(&owner(c), &game, tx).await?;
        let now = time();
        let before = snap.get_document("before").map_err(discard)?;
        if !before.contains_key(id) {
            return Err(snapshot_conflict());
        }
        let restored = restore_entries(before, after, now)?;
        self.cas_growth(c, &game, after, &restored, now, tx).await?;
        let next = self
            .bump(u, a, Some(rev), tx)
            .await
            .map_err(inventory_error)?;
        let costs = consumed(&row)?;
        for entity in ["item", "agent"] {
            if costs.iter().all(|r| r.entity_type != entity) {
                continue;
            }
            let stock = self
                .load_stock(u, a, entity, tx)
                .await
                .map_err(inventory_error)?;
            let amounts = amounts_for(&costs, entity, &stock, true)?;
            self.save_movement(
                c,
                stock,
                Movement {
                    transaction: &c.id,
                    entity,
                    amounts,
                    revision: next,
                    now,
                    channel: "撤销密探升级".into(),
                },
                tx,
            )
            .await?;
        }
        self.rows(CORRECTIONS)
            .delete_one(q)
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        if let Some((filter, expected, dates)) = milestone {
            self.replace_profile(MILESTONES, filter, expected, doc! {"dates":dates}, tx)
                .await
                .map_err(|e| if e.0 == 409 { milestone_conflict() } else { e })?;
        }
        let saved = self.mark_undone(c, now, tx).await?;
        Ok(GrowthResult {
            data: self.undo_response(&saved, tx).await?,
            event: Some(("operator-upgrade-undone", json!({"transaction_id":c.id}))),
        })
    }
}
fn amounts_for(rows: &[Consumed], entity: &str, stock: &Stock, undo: bool) -> Result<Amounts> {
    let mut amounts = Amounts::new();
    for r in rows.iter().filter(|r| r.entity_type == entity) {
        let current = stock.entries.get(&r.id).map(|e| e.count);
        if undo {
            if current != Some(r.balance_after) || r.balance_after.checked_add(r.count).is_none() {
                return Err(upgrade::inventory_changed());
            }
        } else if current.and_then(|n| n.checked_sub(r.count)) != Some(r.balance_after)
            || r.balance_after < 0
        {
            return Err(err(
                409,
                "insufficient_inventory",
                "Inventory is insufficient",
            ));
        }
        amounts.insert(r.id.clone(), r.count);
    }
    Ok(amounts)
}
