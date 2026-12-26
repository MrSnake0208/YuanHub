use super::*;
use regex::Regex;
use std::collections::BTreeSet;
impl Catalogs {
    pub(super) async fn favorite(&self, c: &Command, a: &str) -> Result<Value> {
        let u = &c.user;
        if c.op == Favorites {
            let mut ids = BTreeSet::new();
            let mut cur = self
                .rows(FAV)
                .find(owner_filter(u, a))
                .sort(doc! {"agentId":1})
                .await
                .map_err(failure)?;
            while cur.advance().await.map_err(failure)? {
                let d: Document = cur.deserialize_current().map_err(discard)?;
                ids.insert(text(&d, "agentId")?.to_owned());
            }
            return Ok(json!({"account_id":a,"agent_ids":ids}));
        }
        let id = &c.id;
        let error = |code, msg| {
            let mut e = err(422, code, msg);
            e.entry = Some(id.clone());
            e
        };
        if !Regex::new("^char_[0-9]+_[a-z0-9_]+$")
            .map_err(discard)?
            .is_match(id)
        {
            return Err(error("invalid_agent_id", format!("Invalid agent id: {id}")));
        }
        let add = c.op == AddFavorite;
        if add {
            self.ensure_operators().await.map_err(discard)?;
        }
        let result = json!({"account_id":a,"agent_id":id,"favorite":add});
        let q = scoped(u, a, doc! {"agentId":id});
        for attempt in 0..5 {
            let mut tx = self.begin().await.map_err(discard)?;
            self.game(u, a, Some(&mut tx)).await?;
            let write = async {
                if add {
                    if self.agent(id, &mut tx).await?.is_none() {
                        return Err(error("unknown_agent", format!("Unknown agent id: {id}")));
                    }
                    if self
                        .rows(FAV)
                        .find_one(q.clone())
                        .session(&mut tx)
                        .await
                        .map_err(failure)?
                        .is_some()
                    {
                        return Ok(false);
                    }
                    let favorite = doc! {
                        "userId":u, "accountId":a, "agentId":id,
                        "createdAt":DateTime::now(), "_class":class("InventoryAgentFavorite")
                    };
                    self.rows(FAV)
                        .insert_one(favorite)
                        .session(&mut tx)
                        .await
                        .map_err(failure)?;
                } else {
                    self.rows(FAV)
                        .delete_many(q.clone())
                        .session(&mut tx)
                        .await
                        .map_err(failure)?;
                }
                tx.commit_transaction().await.map_err(failure)?;
                Ok(true)
            }
            .await;
            match write {
                Ok(changed) => {
                    if changed {
                        self.changed(u, a, "operator_favorites").await;
                    }
                    return Ok(result);
                }
                Err(e) if add && matches!(e.code, "duplicate" | "inventory_busy") => {
                    if self
                        .rows(FAV)
                        .find_one(q.clone())
                        .await
                        .map_err(failure)?
                        .is_some()
                    {
                        return Ok(result);
                    }
                    if attempt == 4 || e.code == "duplicate" {
                        return Err(busy());
                    }
                }
                Err(e) => return Err(e),
            }
        }
        Err(busy())
    }
    pub(super) async fn edit_history(&self, c: &Command) -> Result<Value> {
        let u = &c.user;
        let a = c.account()?;
        let id = &c.id;
        if !self.operators_ready() {
            let (table, field) = if c.op == Restore {
                (TRASH, "record.entityType")
            } else {
                (LOG, "entityType")
            };
            if self
                .rows(table)
                .find_one(scoped(u, a, doc! {"recordId":id,(field):"agent"}))
                .projection(doc! {"_id":1})
                .await
                .map_err(failure)?
                .is_some()
            {
                self.game(u, a, None).await?;
                self.ensure_operators().await.map_err(discard)?;
            }
        }
        let mut tx = self.begin().await.map_err(discard)?;
        let game = self.game(u, a, Some(&mut tx)).await?;
        let correction = matches!(c.op, Correct | CorrectRewards | Undo);
        let q = scoped(u, a, doc! {"recordId":id});
        if correction {
            self.fence(&owner_filter(u, a), &game, &mut tx)
                .await
                .map_err(|e| if e.0 == 409 { busy() } else { storage() })?;
        }
        let rows = self.rows(LOG);
        let trash = self.rows(TRASH);
        let old = rows
            .find_one(q.clone())
            .session(&mut tx)
            .await
            .map_err(failure)?;
        let mut response = json!(true);
        let entity = if c.op == Restore {
            let backup = trash
                .find_one(q.clone())
                .session(&mut tx)
                .await
                .map_err(failure)?
                .ok_or_else(|| {
                    err(404, "deleted_record_not_found", "Deleted record not found").at(id, None)
                })?;
            let mut d = backup.get_document("record").map_err(discard)?.clone();
            if text(&d, "userId")? != u
                || text(&d, "accountId")? != a
                || text(&d, "recordId")? != id
            {
                return Err(storage());
            }
            deletable(&d, id, true)?;
            if old.is_some() {
                return Err(err(409, "record_already_exists", "Record already exists").at(id, None));
            }
            d.insert("_class", class("InventoryRecord"));
            let entity = text(&d, "entityType")?.to_owned();
            rows.insert_one(d).session(&mut tx).await.map_err(failure)?;
            if trash
                .delete_one(q)
                .session(&mut tx)
                .await
                .map_err(failure)?
                .deleted_count
                != 1
            {
                return Err(busy());
            }
            entity
        } else {
            let mut d = old.ok_or_else(|| {
                err(
                    404,
                    "record_not_found",
                    if correction {
                        "找不到这条库存记录"
                    } else {
                        "Record not found"
                    },
                )
                .at(id, None)
            })?;
            let mut r = record(&d)?;
            if correction {
                let (changed, result) = if c.op == CorrectRewards {
                    if r.record_type != REWARD {
                        return Err(schema("只可修改获得记录的数量").at(id, None));
                    }
                    if r.acquisition_channel.as_deref() == Some("邮件领取")
                        || mail::Mailbox::new(self, u, a, &mut tx)
                            .exists(MAIL_HISTORY, doc! {"recordId":id,"kind":"claim"})
                            .await?
                    {
                        return Err(err(
                            409,
                            "mail_claim_not_editable",
                            "领取数量随邮件储备变化，不能单独修改",
                        )
                        .at(id, None));
                    }
                    let changed = r.correct_rewards(&c.body)?;
                    let entries: Vec<_> = r.entries.iter().map(|e| e.dto(None)).collect();
                    (changed, json!({"entries":entries}))
                } else {
                    let eid = &c.entry;
                    let at = |e: Error| e.at(id, Some(eid));
                    let integer = |k: &str| {
                        c.body[k]
                            .as_i64()
                            .ok_or_else(|| schema(format!("{k} 必须为整数")))
                    };
                    let (expected, count) = if c.op == Correct {
                        (integer("expected_count")?, Some(integer("count")?))
                    } else {
                        (
                            c.require("expected_count")?
                                .parse::<i64>()
                                .map_err(discard_query)?,
                            None,
                        )
                    };
                    if !(0..=MAX).contains(&expected) || count.is_some_and(|v| !(0..=MAX).contains(&v))
                    {
                        return Err(at(schema("数量必须在 0 到 2147483647 之间")));
                    }
                    if r.entity_type != "agent" || r.record_type != SNAPSHOT {
                        return Err(at(schema("只可修正心纸库存快照")));
                    }
                    let entry = r
                        .entries
                        .iter_mut()
                        .find(|e| &e.id == eid)
                        .ok_or_else(|| at(err(404, "entry_not_found", "快照中没有这位密探")))?;
                    if entry.count != expected {
                        return Err(at(err(
                            409,
                            "entry_count_changed",
                            "持有数已变化，请重新核对后再改",
                        )));
                    }
                    let original = entry.original.unwrap_or(entry.count);
                    let value = count.unwrap_or(original);
                    let changed = value != entry.count;
                    if changed && value != original
                        && value > 0
                        && !self
                            .agent(eid, &mut tx)
                            .await?
                            .is_some_and(|v| v.supports(&game))
                    {
                        return Err(at(schema("这位密探不属于当前游戏，不能填写非零持有数")));
                    }
                    if changed {
                        entry.correct(value);
                    }
                    (changed, json!({"entry":entry.dto(None)}))
                };
                response = result;
                if !changed {
                    response["inventory_revision"] = json!(self.revision(u, a, &mut tx).await?);
                    tx.commit_transaction().await.map_err(failure)?;
                    return Ok(response);
                }
                if rows
                    .update_one(q, doc! {"$set":{"entries":entries_doc(&r.entries)}})
                    .session(&mut tx)
                    .await
                    .map_err(failure)?
                    .matched_count
                    != 1
                {
                    return Err(busy());
                }
            } else {
                deletable(&d, id, false)?;
                d.remove("_class");
                let mut backup = doc! {"userId":u,"accountId":a,"recordId":id,"record":d,"deletedAt":DateTime::now(),"_class":class("InventoryDeletedRecord")};
                if let Some(previous) = trash
                    .find_one(q.clone())
                    .session(&mut tx)
                    .await
                    .map_err(failure)?
                {
                    backup.insert("_id", previous.get("_id").ok_or_else(storage)?.clone());
                    if trash
                        .replace_one(q.clone(), backup)
                        .session(&mut tx)
                        .await
                        .map_err(failure)?
                        .matched_count
                        != 1
                    {
                        return Err(busy());
                    }
                } else {
                    trash
                        .insert_one(backup)
                        .session(&mut tx)
                        .await
                        .map_err(failure)?;
                }
                if rows
                    .delete_one(q)
                    .session(&mut tx)
                    .await
                    .map_err(failure)?
                    .deleted_count
                    != 1
                {
                    return Err(busy());
                }
            }
            r.entity_type
        };
        self.rebuild(u, a, &game, &entity, &mut tx)
            .await
            .map_err(|e| {
                if c.op == CorrectRewards
                    && matches!(e.code, "consumption_replay" | "resource_replay_conflict")
                {
                    err(
                        409,
                        "entry_replay_conflict",
                        "后面的升级或使用已经用到这些数量，不能改这么少",
                    )
                    .at(id, None)
                } else if correction && e.code == "consumption_replay" {
                    err(
                        409,
                        "entry_replay_conflict",
                        "后续库存操作依赖这次持有数，无法保存",
                    )
                    .at(id, Some(&c.entry))
                } else if e.code == "consumption_replay" {
                    storage()
                } else {
                    e
                }
            })?;
        let rev = self.bump(u, a, None, &mut tx).await?;
        tx.commit_transaction().await.map_err(failure)?;
        self.changed(u, a, "inventory_changed").await;
        if correction {
            response["inventory_revision"] = json!(rev);
        }
        Ok(response)
    }
    async fn rebuild(&self, u: &str, a: &str, game: &str, entity: &str, tx: &mut Tx) -> Result<()> {
        if !matches!(entity, "agent" | "item") {
            return Err(storage());
        }
        let q = scoped(u, a, doc! {"entityType":entity});
        let mut undo = q.clone();
        undo.extend(doc! {"recordType":"resource_delta","transactionId":{"$regex":"^upgrade_"}});
        let rows = self.rows(LOG);
        let mut ids = HashSet::new();
        let mut cursor = rows
            .find(undo)
            .projection(doc! {"transactionId":1})
            .session(&mut *tx)
            .await
            .map_err(failure)?;
        while let Some(row) = cursor.next(&mut *tx).await {
            ids.insert(text(&row.map_err(failure)?, "transactionId")?.to_owned());
        }
        let pipeline = vec![
            doc! {"$match":&q},
            doc! {"$project":{"effectiveAt":1,"resourceRevision":1,"rank":{"$switch":{"branches":[
            {"case":{"$in":["$recordType",[REWARD,"resource_delta"]]},"then":0},
            {"case":{"$eq":["$recordType",SNAPSHOT]},"then":1}],"default":2}}}},
            doc! {"$sort":{"effectiveAt":1,"rank":1,"resourceRevision":1,"_id":1}},
            doc! {"$lookup":{"from":LOG,"localField":"_id","foreignField":"_id","as":"record"}},
            doc! {"$unwind":"$record"},
            doc! {"$replaceRoot":{"newRoot":"$record"}},
        ];
        let mut cursor = rows
            .aggregate(pipeline)
            .allow_disk_use(true)
            .batch_size(32)
            .session(&mut *tx)
            .await
            .map_err(failure)?;
        let mut s = Stock::default();
        let mut supported = HashMap::new();
        while let Some(row) = cursor.next(&mut *tx).await {
            let d = row.map_err(failure)?;
            if text(&d, "userId")? != u
                || text(&d, "accountId")? != a
                || text(&d, "entityType")? != entity
            {
                return Err(storage());
            }
            if string(&d, "transactionId")?.is_some_and(|t| ids.contains(&t)) {
                continue;
            }
            let r = record(&d)?;
            let mut ignored = HashSet::new();
            if entity == "agent" && r.record_type == SNAPSHOT {
                for e in r.entries.iter().filter(|e| e.count == 0) {
                    if !supported.contains_key(&e.id) {
                        supported.insert(
                            e.id.clone(),
                            self.agent(&e.id, tx)
                                .await?
                                .is_some_and(|ag| ag.supports(game)),
                        );
                    }
                    if !supported[&e.id] {
                        ignored.insert(e.id.clone());
                    }
                }
            }
            let effect = s.apply(&r, &ignored, false, now()).map_err(|e| {
                if r.record_type == "consumption_delta" {
                    err(500, "consumption_replay", "Consumption replay failed")
                } else {
                    e
                }
            })?;
            if d.get_str("stockEffect").ok() != Some(effect) {
                let mut filter = q.clone();
                filter.insert("_id", d.get("_id").ok_or_else(storage)?.clone());
                if rows
                    .update_one(filter, doc! {"$set":{"stockEffect":effect}})
                    .session(&mut *tx)
                    .await
                    .map_err(failure)?
                    .matched_count
                    != 1
                {
                    return Err(busy());
                }
            }
        }
        if s.updated.is_some() {
            self.save_stock(u, a, entity, &s, tx).await?
        } else {
            self.rows(STOCK)
                .delete_one(q)
                .session(tx)
                .await
                .map_err(failure)?;
        }
        Ok(())
    }
}
fn discard_query<T>(_: T) -> Error {
    schema("Invalid request parameter")
}
fn deletable(d: &Document, id: &str, restore: bool) -> Result<()> {
    let t = string(d, "transactionId")?.unwrap_or_default();
    if t.starts_with("reset_") {
        return Err(err(
            409,
            "reset_record_delete_forbidden",
            if restore {
                "密探重置流水必须随整笔操作处理"
            } else {
                "请到密探的重置记录中整笔撤销，不能单独删除库存流水"
            },
        )
        .at(id, None));
    }
    if t.starts_with("upgrade_") || text(d, "recordType")? == "consumption_delta" {
        return Err(err(409,"consumption_record_delete_forbidden",if restore{"升级流水必须随整笔操作处理"}else{"Consumption records cannot be deleted without rolling back their business operation"}).at(id,None));
    }
    Ok(())
}
