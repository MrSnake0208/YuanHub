use super::directory::RecordCatalog;
use super::*;
use serde_json::Map;

pub(super) const ENTRY_CLASS: &str = "com.lhs.share.hub.repository.entity.OperatorEntry";

pub(super) fn document(mut row: Document) -> Result<Value> {
    // Map keys are business identifiers, never camel-case property names.
    let mut entries = Map::new();
    match row.remove("entries") {
        Some(Bson::Document(d)) => {
            for (id, v) in d {
                let Bson::Document(x) = v else {
                    return Err(storage());
                };
                entries.insert(id, read(x)?);
            }
        }
        None => {}
        _ => return Err(storage()),
    }
    let mut out = fields(
        &read(row)?,
        "user_id account_id game full_baseline_at entries updated_at",
    );
    out["entries"] = Value::Object(entries);
    Ok(out)
}
pub(super) fn select(mut rows: Vec<Value>, game: Option<&str>) -> Result<Vec<Value>> {
    let Some(game) = game else { return Ok(rows) };
    let mut entries = Map::new();
    for g in ["*", "universal", game] {
        if let Some(v) = rows.iter().find(|x| x["game"] == g) {
            entries.extend(v["entries"].as_object().ok_or_else(storage)?.clone());
        }
    }
    if let Some(index) = [game, "universal", "*"]
        .iter()
        .find_map(|g| rows.iter().position(|r| r["game"] == *g))
    {
        let mut row = rows.swap_remove(index);
        row["entries"] = Value::Object(entries);
        Ok(vec![row])
    } else {
        Ok(vec![])
    }
}
pub(super) fn encoded(v: &Value, class: &str) -> Result<Document> {
    let mut copy = v.clone();
    let mut stats = copy
        .get_mut("combat_stats")
        .map(Value::take)
        .unwrap_or_default();
    let mut d = write(&copy, class)?;
    if stats.is_object() {
        let mut longs = Document::new();
        for k in [
            "observed_attack",
            "observed_hp",
            "manual_attack",
            "manual_hp",
        ] {
            if !stats[k].is_null() {
                longs.insert(
                    super::super::camel(k),
                    stats[k].as_i64().ok_or_else(storage)?,
                );
                stats[k] = Value::Null;
            }
        }
        let mut st = write(&stats, "OperatorCombatStats")?;
        st.remove("_class");
        st.extend(longs);
        d.insert("combatStats", st);
    }
    Ok(d)
}
pub(super) fn path(id: &str) -> Result<String> {
    if id.is_empty() || id.contains(['.', '$', '\0']) {
        return Err(invalid("Invalid operator id"));
    }
    Ok(format!("entries.{id}"))
}
pub(super) fn check_revision(key: &str, rev: i64) -> Document {
    let k = format!("{key}.revision");
    if rev == 0 {
        doc! {"$or":[{(&k):0_i64},{(&k):{"$exists":false}}]}
    } else {
        doc! {(k):rev}
    }
}
impl Catalogs {
    pub(super) async fn operator_records(&self, c: &Command) -> Result<Value> {
        if c.op == Patch {
            current::expected(&c.id, &c.body)?;
        }
        if !self.operators_ready() {
            if c.op != Current {
                self.account(&c.user, &c.account, None).await?;
                self.ensure_operators().await?;
            } else {
                let mut q = owner_filter(&c.user, &c.account);
                q.insert("entries", doc! {"$type":"object","$ne":{}});
                if let Some(game) = &c.game {
                    q.insert("game", doc! {"$in":[game,"universal","*"]});
                }
                if self
                    .rows(CURRENT)
                    .find_one(q)
                    .projection(doc! {"_id":1})
                    .await
                    .map_err(mongo)?
                    .is_some()
                {
                    self.ensure_operators().await?;
                }
            }
        }
        // Read current entries and catalog at the same snapshot without a
        // commit. Imports still pass their own transaction to records_in_session.
        let mut session = if c.op == Current {
            self.db.client().start_session().snapshot(true).await.map_err(mongo)?
        } else {
            self.begin().await?
        };
        let mut cache = RecordCatalog::default();
        let (value, changed) = self
            .records_in_session(c, &mut session, &mut cache)
            .await
            .map_err(|e| {
                if c.op == Patch && e.0 == 409 {
                    current::conflict(&c.id)
                } else {
                    e
                }
            })?;
        if c.op != Current {
            session.commit_transaction().await.map_err(mongo)?;
        }
        if changed {
            self.operator_event(c, "operator_current_changed", json!({}))
                .await;
        }
        Ok(value)
    }
    pub(super) async fn records_in_session(
        &self,
        c: &Command,
        tx: &mut Tx,
        cache: &mut RecordCatalog,
    ) -> Result<(Value, bool)> {
        let (u, a, id) = (&c.user, &c.account, &c.id);
        let owner = owner_filter(u, a);
        let game = c.game.as_deref();
        if c.op != Current {
            let actual = self.account(u, a, Some(tx)).await?;
            if c.op == Patch {
                if !game.is_some_and(game_ok) {
                    return Err(err(422, "invalid_game", "Unsupported game"));
                }
                if game != Some(actual.as_str()) {
                    return Err(err(
                        422,
                        "account_game_mismatch",
                        "game must match the account game",
                    ));
                }
            }
        }
        if c.op != Current {
            cache.load(self, tx, std::slice::from_ref(id)).await?;
        }
        let mut query = owner.clone();
        if let Some(game) = game {
            query.insert("game", doc! {"$in":[game,"universal","*"]});
        }
        let mut cursor = self
            .rows(CURRENT)
            .find(query)
            .sort(doc! {"updatedAt":-1})
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        let mut rows = vec![];
        while let Some(row) = cursor.next(&mut *tx).await {
            rows.push(document(row.map_err(mongo)?)?);
        }
        if c.op == Current {
            let mut selected = select(rows, game)?;
            let ids = selected
                .iter()
                .filter_map(|r| r["entries"].as_object())
                .flat_map(|m| m.keys().cloned())
                .collect::<HashSet<_>>();
            cache
                .load(self, tx, &ids.into_iter().collect::<Vec<_>>())
                .await?;
            for row in &mut selected {
                for (k, v) in row["entries"].as_object_mut().ok_or_else(storage)? {
                    *v = current::display(v, &cache.entries[k], true);
                }
            }
            return Ok((Value::Array(selected), false));
        }
        if c.op == Orphan {
            if !cache.entries[id].is_null() {
                return Err(err(
                    409,
                    "operator_still_in_catalog",
                    "Operator is still in the public catalog",
                ));
            }
            let mut changed = false;
            for row in rows {
                let Some(e) = row["entries"].get(id) else {
                    continue;
                };
                let mut q = owner.clone();
                let g = row["game"].as_str().ok_or_else(storage)?;
                q.insert("game", g);
                let now = timestamp();
                let mut audit = fields(e, "level elite star_level star_stones combat_stats");
                audit["star_stones"] = json!(array(&e["star_stones"]));
                audit["disc_loadouts"] =
                    current::normalize(e, &Value::Null)["disc_loadouts"].clone();
                audit["operator_id"] = json!(id);
                audit["reason"] = json!("catalog_removed");
                audit["fields"] = json!([]);
                audit["created_at"] = now;
                let mut d = encoded(&audit, "OperatorCorrectionRecord")?;
                d.extend(doc! {"userId":u,"accountId":a,"game":g});
                let update = doc! {"$unset":{(path(id)?):""},"$set":{"updatedAt":*d.get_datetime("createdAt").map_err(discard)?}};
                if self
                    .rows(CURRENT)
                    .update_one(q, update)
                    .session(&mut *tx)
                    .await
                    .map_err(mongo)?
                    .matched_count
                    != 1
                {
                    return Err(current::conflict(id));
                }
                self.rows(CORRECTIONS)
                    .insert_one(d)
                    .session(&mut *tx)
                    .await
                    .map_err(mongo)?;
                changed = true;
            }
            return Ok((json!(true), changed));
        }
        let game = game.ok_or_else(storage)?;
        if cache.entries[id].is_null() {
            return Err(located(
                err(
                    422,
                    "unknown_operator_id",
                    format!("Unknown operator id: {id}"),
                ),
                Some(id),
                None,
            ));
        }
        if !array(&cache.entries[id]["games"]).iter().any(|g| g == game) {
            return Err(located(
                err(422, "invalid_game", "Operator is not available in game"),
                Some(id),
                None,
            ));
        }
        let members = cache.members(self, tx, id).await?;
        let catalog = &cache.entries[id];
        let find = |g: &str| rows.iter().find(|r| r["game"] == g).map(|r| &r["entries"]);
        let specific = find(game);
        let generic = find("universal")
            .or_else(|| find("*"))
            .unwrap_or(&Value::Null);
        let changes = current::Patch {
            id,
            body: &c.body,
            catalog,
            specific: specific.unwrap_or(&Value::Null),
            generic,
            members: &members,
            now: timestamp(),
        }
        .prepare()?;
        let result = current::display(&changes.entry, catalog, false);
        if changes.updates.is_empty() {
            return Ok((result, false));
        }
        let mut audit = encoded(&changes.correction, "OperatorCorrectionRecord")?;
        audit.extend(doc! {"userId":u,"accountId":a,"game":game});
        let now = *audit.get_datetime("createdAt").map_err(discard)?;
        let mut scope = owner;
        scope.insert("game", game);
        let mut checks = vec![scope];
        let mut set = doc! {"updatedAt":now};
        let mut entries = Document::new();
        for (k, entry) in changes.updates {
            let p = path(&k)?;
            let d = encoded(&entry, "OperatorEntry")?;
            // A generic row is read-only. Its revision was checked against the snapshot,
            // but the materialized game row must still be absent at the time of writing.
            if specific.is_some_and(|m| m.get(&k).is_some()) {
                checks.push(check_revision(
                    &p,
                    d.get_i64("revision").map_err(discard)? - 1,
                ));
            } else {
                checks.push(doc! {(&p):{"$exists":false}});
            }
            if specific.is_some() {
                set.insert(p, d);
            } else {
                entries.insert(k, d);
            }
        }
        if specific.is_none() {
            let d = doc! {"_id":format!("{u}:{a}:{game}"),"userId":u,"accountId":a,"game":game,"entries":entries,"updatedAt":now,"_class":"com.lhs.share.hub.repository.entity.OperatorCurrent"};
            self.rows(CURRENT)
                .insert_one(d)
                .session(&mut *tx)
                .await
                .map_err(mongo)?;
        } else if self
            .rows(CURRENT)
            .update_one(doc! {"$and":checks}, doc! {"$set":set})
            .session(&mut *tx)
            .await
            .map_err(mongo)?
            .matched_count
            != 1
        {
            return Err(current::conflict(id));
        }
        self.rows(CORRECTIONS)
            .insert_one(audit)
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        Ok((result, true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_ids_dates_and_longs() {
        let v = json!({"revision":1,"level":1,"updated_at":"2026-01-01T00:00:00Z","disc_loadouts":[{"id":"one"}],"combat_stats":{"manual_attack":99,"observed_hp":3000000000_i64}});
        let d = encoded(&v, "OperatorEntry").unwrap();
        assert_eq!(d.get_i64("revision").unwrap(), 1);
        assert!(d.get_datetime("updatedAt").is_ok());
        assert_eq!(
            d.get_document("combatStats")
                .unwrap()
                .get_i64("manualAttack")
                .unwrap(),
            99
        );
        assert_eq!(
            d.get_array("discLoadouts").unwrap()[0]
                .as_document()
                .unwrap()
                .get_str("_id")
                .unwrap(),
            "one"
        );
        let row = document(doc! {"entries":{"char_A":d}}).unwrap();
        assert_eq!(row["entries"]["char_A"], v);
        assert!(path("a.b").is_err());
    }
    #[test]
    fn game_precedence() {
        let rows = vec![
            json!({"game":"*","entries":{"a":1,"b":1}}),
            json!({"game":"universal","entries":{"a":2,"c":2}}),
            json!({"game":"如鸢","entries":{"a":3}}),
        ];
        assert_eq!(
            select(rows, Some("如鸢")).unwrap()[0]["entries"],
            json!({"a":3,"b":1,"c":2})
        );
    }
}
