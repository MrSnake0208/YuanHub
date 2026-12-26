use super::*;

// Leave unrelated BSON (including dynamic combat keys) intact.
impl StateView {
    pub(super) fn encode_growth(&self, source: Option<&str>) -> Result<Document> {
        let mut out = Document::new();
        for (id, e) in self.entries.as_object().ok_or_else(storage)? {
            records::path(id)?;
            let mut d = self.raw.get_document(id).cloned().unwrap_or_else(
                |_| doc! {"starLevel":0,"discs":[],"starStones":[],"discLoadouts":[]},
            );
            if self.raw.contains_key(id) && e["revision"].as_i64().unwrap_or(0) == revision(&d)? {
                out.insert(id, d);
                continue;
            }
            let mut change = fields(
                e,
                "level elite level_breakthrough_stage revision updated_at",
            );
            if source == Some(id.as_str()) {
                for k in [
                    "star_level",
                    "huaji",
                    "discs",
                    "star_stones",
                    "disc_loadouts",
                ] {
                    change[k] = e[k].clone();
                }
            }
            let mut delta = write(&change, "OperatorEntry")?;
            delta.remove("_class");
            if change["level_breakthrough_stage"].is_null() {
                d.remove("levelBreakthroughStage");
            }
            d.extend(delta);
            if e["combat_stats"]["observed_status"] == "stale" {
                d.get_document_mut("combatStats")
                    .map_err(discard)?
                    .insert("observedStatus", "stale");
            }
            out.insert(id, d);
        }
        Ok(out)
    }
}
// Alias normalization is local to the operator. A real loadout change needs star coordination.
fn loadout(row: &Document, id: &str) -> Result<Value> {
    let Some(value) = row.get(id) else {
        return Ok(json!([]));
    };
    let entry = value.as_document().ok_or_else(storage)?;
    if !entry.contains_key("starStones") {
        return Ok(json!([]));
    }
    let stones = entry.get_array("starStones").map_err(discard)?;
    if stones.iter().any(|v| v.as_document().is_none()) {
        return Err(storage());
    }
    let view = read(doc! {"starStones":stones.clone()})?;
    Ok(current::normalize(&view, &Value::Null)["star_stones"].take())
}
fn revision(d: &Document) -> Result<i64> {
    match d.get("revision") {
        None => Ok(0),
        Some(Bson::Int64(n)) if *n >= 0 => Ok(*n),
        Some(Bson::Int32(n)) if *n >= 0 => Ok(i64::from(*n)),
        _ => Err(storage()),
    }
}
pub(super) fn restore_entries(before: &Document, after: &Document, now: Time) -> Result<Document> {
    if before.keys().any(|k| !after.contains_key(k)) {
        return Err(storage());
    }
    let mut restored = before.clone();
    for (id, v) in before {
        let old = v.as_document().ok_or_else(storage)?;
        let current = after.get_document(id).map_err(discard)?;
        if old != current {
            let d = restored.get_document_mut(id).map_err(discard)?;
            d.insert(
                "revision",
                revision(current)?.checked_add(1).ok_or_else(storage)?,
            );
            d.insert("updatedAt", date(now));
        }
    }
    Ok(restored)
}
pub(super) struct Movement<'a> {
    pub transaction: &'a str,
    pub entity: &'a str,
    pub amounts: Amounts,
    pub revision: i64,
    pub now: Time,
    pub channel: String,
}
impl Movement<'_> {
    fn record(&self, c: &Command) -> Document {
        let consume = c.op == UpgradeExecute;
        let id = self.transaction;
        let t = self.entity;
        let key = match c.op {
            UpgradeExecute => format!("upgrade:{id}:{t}"),
            UpgradeUndo => format!("upgrade:{id}:undo:{t}"),
            ResetUndo => format!("yuanhub:{id}:undo"),
            _ => format!("yuanhub:{id}"),
        };
        let r = inv::Record {
            account_id: c.account.clone(),
            record_id: key,
            record_type: if consume {
                "consumption_delta"
            } else {
                "resource_delta"
            }
            .into(),
            entity_type: t.into(),
            acquisition_channel: Some(self.channel.clone()),
            stamina_cost: None,
            dispatch_hours: None,
            effective_at: self.now,
            snapshot_scope: None,
            entries: self
                .amounts
                .iter()
                .map(|(id, &count)| inv::Entry {
                    id: id.clone(),
                    count,
                    name: None,
                    original: None,
                })
                .collect(),
        };
        let p = inv::Producer {
            platform: if consume { "myshare" } else { "yuanhub" }.into(),
            version: consume.then(|| "upgrade-v1".into()),
        };
        let mut row = inventory::record_doc(&c.user, &r, &p, inv::APPLIED, self.now);
        row.insert("transactionId", id);
        if !consume {
            row.insert("resourceRevision", self.revision);
        }
        row
    }
}
impl Catalogs {
    pub(super) async fn cas_growth(
        &self,
        c: &Command,
        game: &str,
        before: &Document,
        after: &Document,
        now: Time,
        tx: &mut Tx,
    ) -> Result<()> {
        let mut reconcile = false;
        for id in before
            .keys()
            .chain(after.keys().filter(|k| !before.contains_key(*k)))
        {
            if !after.contains_key(id) || loadout(before, id)? != loadout(after, id)? {
                reconcile = true;
                break;
            }
        }
        let mut set = doc! {"updatedAt":date(now)};
        let mut unset = Document::new();
        let mut guards = vec![scoped(c, game)];
        for (id, v) in after {
            if before.get(id) == Some(v) {
                continue;
            }
            let path = records::path(id)?;
            let rev = if before.contains_key(id) {
                revision(before.get_document(id).map_err(discard)?)?
            } else {
                0
            };
            if revision(v.as_document().ok_or_else(storage)?)?
                != rev.checked_add(1).ok_or_else(storage)?
            {
                return Err(storage());
            }
            guards.push(records::check_revision(&path, rev));
            let mut entry = v.as_document().ok_or_else(storage)?.clone();
            // Undo saves a typed OperatorCurrent. Only dynamic entry updates
            // carry a Spring type hint on the individual map value.
            if c.op != UpgradeUndo {
                entry.insert("_class", records::ENTRY_CLASS);
            }
            set.insert(path, entry);
        }
        for id in before.keys().filter(|k| !after.contains_key(*k)) {
            if c.op != UpgradeUndo {
                return Err(storage());
            }
            let path = records::path(id)?;
            guards.push(records::check_revision(
                &path,
                revision(before.get_document(id).map_err(discard)?)?,
            ));
            unset.insert(path, "");
        }
        let mut update = doc! {"$set":set};
        if !unset.is_empty() {
            update.insert("$unset", unset);
        }
        if guards.len() == 1 {
            return Err(storage());
        }
        let matched = self
            .rows(CURRENT)
            .update_one(doc! {"$and":guards}, update)
            .session(&mut *tx)
            .await
            .map_err(mongo)?
            .matched_count;
        if matched != 1 {
            return Err(if c.op.reset() {
                reset::conflict()
            } else {
                upgrade::stale()
            });
        }
        if reconcile {
            inv::LinkedWrites::star(self, &c.user, &c.account, tx)
                .await
                .map_err(inventory_error)?;
        }
        Ok(())
    }
    pub(super) async fn correction(
        &self,
        c: &Command,
        transaction: &str,
        id: &str,
        e: &Value,
        now: Time,
        tx: &mut Tx,
    ) -> Result<()> {
        let mut v = fields(e, "level elite level_breakthrough_stage");
        let (reason, keys) = if c.op.reset() {
            (
                "operator_reset",
                vec!["level", "elite", "level_breakthrough_stage"],
            )
        } else {
            for k in ["star_level", "huaji", "huaji_legacy"] {
                v[k] = e[k].clone()
            }
            (
                "quick_upgrade",
                if c.body["dimension"] == "awakening" {
                    vec!["huaji"]
                } else {
                    vec!["level", "elite", "star_level", "level_breakthrough_stage"]
                },
            )
        };
        let mut row = write(&v, "OperatorCorrectionRecord")?;
        row.extend(doc!{"_id":transaction,"userId":&c.user,"accountId":&c.account,"game":c.game.as_deref().ok_or_else(storage)?,"operatorId":id,"reason":reason,"fields":keys,"createdAt":date(now)});
        self.rows(CORRECTIONS)
            .insert_one(row)
            .session(tx)
            .await
            .map_err(mongo)?;
        Ok(())
    }
    pub(super) async fn save_movement(
        &self,
        c: &Command,
        mut stock: Stock,
        m: Movement<'_>,
        tx: &mut Tx,
    ) -> Result<()> {
        if stock.updated.is_none() {
            return Err(storage());
        }
        for (id, &n) in &m.amounts {
            let value = stock.entries.entry(id.clone()).or_default();
            let delta = if c.op == UpgradeExecute { -n } else { n };
            value.count = value
                .count
                .checked_add(delta)
                .filter(|x| *x >= 0 && (!c.op.reset() || *x <= inv::MAX))
                .ok_or_else(|| {
                    if c.op.reset() {
                        err(
                            409,
                            "reset_insufficient_inventory",
                            format!("材料 {id} 无法完整加回或扣回"),
                        )
                    } else {
                        upgrade::stale_stock()
                    }
                })?;
        }
        stock.updated = Some(m.now);
        self.save_stock(&c.user, &c.account, m.entity, &stock, tx)
            .await
            .map_err(inventory_error)?;
        if !m.amounts.is_empty() {
            self.rows(inventory::LOG)
                .insert_one(m.record(c))
                .session(tx)
                .await
                .map_err(mongo)?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn movements_keep_sign_type_and_transaction_link() {
        let mut c = super::super::tests::command();
        let mut movement = Movement {
            transaction: "upgrade_a",
            entity: "agent",
            amounts: Amounts::from([("a".into(), 10)]),
            revision: 2,
            now: time(),
            channel: "密探养成".into(),
        };
        let record = movement.record(&c);
        assert_eq!(record.get_str("recordType").unwrap(), "consumption_delta");
        assert!(!record.contains_key("resourceRevision"));
        c.op = UpgradeUndo;
        let refund = movement.record(&c);
        assert_eq!(
            refund.get_str("recordId").unwrap(),
            "upgrade:upgrade_a:undo:agent"
        );
        assert_eq!(refund.get_str("recordType").unwrap(), "resource_delta");
        assert_eq!(refund.get_i64("resourceRevision").unwrap(), 2);
        assert_eq!(refund.get("entries"), record.get("entries"));
        c.op = ResetUndo;
        movement.transaction = "reset_x";
        movement.entity = "item";
        movement.amounts.insert("a".into(), -10);
        let reversal = movement.record(&c);
        assert_eq!(reversal.get_str("transactionId").unwrap(), "reset_x");
        assert_eq!(
            reversal.get_str("recordId").unwrap(),
            "yuanhub:reset_x:undo"
        );
        assert_eq!(
            reversal.get_array("entries").unwrap()[0]
                .as_document()
                .unwrap(),
            &doc! {"id":"a","count":-10_i64}
        );
    }
    #[test]
    fn normalized_slots_require_no_external_write() {
        let a = doc! {"a":{"starStones":[{"type":"main","level":1}]}};
        let b = doc! {"a":{"starStones":[{"type":"main1","level":1}]}};
        assert_eq!(loadout(&a, "a").unwrap(), loadout(&b, "a").unwrap());
        assert_ne!(loadout(&a, "a").unwrap(), loadout(&b, "other").unwrap());
    }
    #[test]
    fn undo_removes_generated_member_and_advances_only_modified_entries() {
        let before = doc! {"a":{"level":9,"revision":7_i64,"combatStats":{"oddities":{"Key_A":{"current":1.5}}}},"b":{"level":9,"revision":4_i64}};
        let after = doc! {"a":{"level":10,"revision":8_i64},"b":{"level":9,"revision":4_i64},"sp":{"level":10,"revision":1_i64}};
        let restored = restore_entries(&before, &after, time()).unwrap();
        assert!(!restored.contains_key("sp"));
        assert_eq!(restored.get("b"), before.get("b"));
        let a = restored.get_document("a").unwrap();
        assert_eq!(a.get_i64("revision").unwrap(), 9);
        assert_eq!(
            a.get("combatStats"),
            before.get_document("a").unwrap().get("combatStats")
        );
    }
}
