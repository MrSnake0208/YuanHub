use super::*;
use base64::{
    Engine,
    engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD},
};
use current::replay::{Directory, replay_key};
use directory::RecordCatalog;
use exchange::v2;
use yuanhub_application::catalogs::instant;

fn record_doc(user: &str, r: &Value, producer: &Value, effect: &str) -> Result<Document> {
    let mut v = r.clone();
    v["effective_at_precision"] = json!(instant(&v["effective_at"])?);
    v["received_at"] = timestamp();
    v["producer"] = fields(producer, "platform version");
    v["snapshot_effect"] = json!(effect);
    v["user_id"] = json!(user);
    let mut d = write(&v, "OperatorRecord")?;
    // @Field("id") on record items, unlike loadout._id.
    for entry in d.get_array_mut("entries").map_err(discard)? {
        let x = entry.as_document_mut().ok_or_else(storage)?;
        let id = x.remove("_id").ok_or_else(storage)?;
        x.insert("id", id);
    }
    Ok(d)
}
fn row_scope(u: &str, a: &str, g: &str) -> Document {
    let mut q = owner_filter(u, a);
    q.insert("game", g);
    q
}
fn record_scope(u: &str, a: &str, id: &str) -> Document {
    let mut q = owner_filter(u, a);
    q.insert("recordId", id);
    q
}
fn from_cursor(x: &str) -> Result<(DateTime, String)> {
    let bad = || invalid("Invalid cursor");
    let data = URL_SAFE_NO_PAD
        .decode(x)
        .or_else(|_| URL_SAFE.decode(x))
        .map_err(|_| bad())?;
    let text = String::from_utf8(data).map_err(|_| bad())?;
    let (at, id) = text.split_once('|').ok_or_else(bad)?;
    let t = instant(&json!(at)).map_err(|_| bad())?;
    if id.trim().is_empty() || !t.timestamp_subsec_nanos().is_multiple_of(1_000_000) {
        return Err(bad());
    }
    Ok((DateTime::from_millis(t.timestamp_millis()), id.into()))
}
fn page_filter(c: &Command) -> Result<Document> {
    let mut q = owner_filter(&c.user, &c.account);
    if let Some(game) = &c.game {
        q.insert("game", game);
    }
    let mut time = Document::new();
    for (k, bound) in [("from", "$gte"), ("to", "$lt")] {
        if !s(&c.body[k]).is_empty() {
            let t = instant(&c.body[k])?;
            let ms = t.timestamp_millis()
                + i64::from(!t.timestamp_subsec_nanos().is_multiple_of(1_000_000));
            time.insert(bound, DateTime::from_millis(ms));
        }
    }
    if let Some(x) = c.body["cursor"].as_str() {
        let (at, id) = from_cursor(x)?;
        time.insert("$lte", at);
        q.insert(
            "$or",
            vec![
                doc! {"effectiveAt":{"$lt":at}},
                doc! {"effectiveAt":at,"recordId":{"$lt":id}},
            ],
        );
    }
    if !time.is_empty() {
        q.insert("effectiveAt", time);
    }
    Ok(q)
}
impl Catalogs {
    pub(super) async fn record_page(&self, c: &Command) -> Result<Value> {
        let limit = c.body["limit"]
            .as_i64()
            .filter(|n| (1..=100).contains(n))
            .ok_or_else(|| invalid("limit must be 1..100"))?;
        let mut cursor = self
            .rows(RECORDS)
            .find(page_filter(c)?)
            .sort(doc! {"effectiveAt":-1,"recordId":-1})
            .limit(limit + 1)
            .await
            .map_err(mongo)?;
        let mut items = vec![];
        let mut next = None;
        while cursor.advance().await.map_err(mongo)? {
            if items.len() == limit as usize {
                let v: &Value = items.last().ok_or_else(storage)?;
                next = Some(URL_SAFE_NO_PAD.encode(format!(
                    "{}|{}",
                    s(&v["effective_at"]),
                    s(&v["record_id"])
                )));
                break;
            }
            let r = read(cursor.deserialize_current().map_err(discard)?)?;
            let mut item = fields(
                &r,
                "account_id record_id record_type game snapshot_scope effective_at received_at snapshot_effect entries",
            );
            item["entries"] = v2::stored_entries(&r)?;
            if r.get("snapshot_effect").is_none() {
                item["snapshot_effect"] = json!("applied")
            }
            items.push(item)
        }
        Ok(json!({"items":items,"next_cursor":next}))
    }
    pub(super) async fn history_directory(
        &self,
        ids: Vec<String>,
        tx: &mut Tx,
    ) -> Result<Directory> {
        let mut cache = RecordCatalog::default();
        cache.load(self, tx, &ids).await?;
        let mut groups = HashMap::new();
        for id in ids {
            let members = if cache.entries[&id].is_null() {
                vec![id.clone()]
            } else {
                cache.members(self, tx, &id).await?
            };
            groups.insert(id, members);
        }
        Ok(Directory {
            rows: cache.entries,
            groups,
        })
    }
    pub(super) async fn save_current(
        &self,
        u: &str,
        a: &str,
        g: &str,
        state: &Value,
        tx: &mut Tx,
    ) -> Result<()> {
        let mut entries = Document::new();
        for (key, x) in state["entries"].as_object().ok_or_else(storage)? {
            records::path(key)?;
            let mut d = records::encoded(x, "OperatorEntry")?;
            // Spring saves the whole map, including defaults on untouched legacy loadouts.
            if let Some(loadouts) = d.get_mut("discLoadouts") {
                for loadout in loadouts.as_array_mut().ok_or_else(storage)? {
                    let row = loadout.as_document_mut().ok_or_else(storage)?;
                    if !row.contains_key("status") {
                        row.insert("status", "unmarked");
                    }
                    if !row.contains_key("targetDiscs") {
                        row.insert("targetDiscs", Bson::Array(vec![]));
                    }
                }
            }
            d.remove("_class");
            entries.insert(key, d);
        }
        let mut set = write(
            &fields(state, "full_baseline_at updated_at"),
            "OperatorCurrent",
        )?;
        set.insert("entries", entries);
        let mut update = doc! {"$set":set,"$setOnInsert":{"_id":format!("{u}:{a}:{g}"),"userId":u,"accountId":a,"game":g}};
        if state["full_baseline_at"].is_null() {
            update.insert("$unset", doc! {"fullBaselineAt":""});
        }
        // $expr is not permitted on upsert. Retain exact owner checks on updates.
        let q = row_scope(u, a, g);
        let col = self.rows(CURRENT);
        let result = col
            .update_one(q, update.clone())
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        if result.matched_count == 0 {
            let mut row = update
                .remove("$set")
                .and_then(|v| v.as_document().cloned())
                .ok_or_else(storage)?;
            row.extend(
                update
                    .get_document("$setOnInsert")
                    .map_err(discard)?
                    .clone(),
            );
            col.insert_one(row).session(tx).await.map_err(mongo)?;
        }
        Ok(())
    }
    pub(super) async fn import_v2(&self, c: &Command) -> Result<Value> {
        let ordered = v2::parse_v2(&c.body)?;
        // One atomic V2 batch may span several accounts and overlap another batch.
        let _guard = super::super::receipt_guard((RECORDS, &c.user)).await;
        if ordered.iter().any(|r| !array(&r["entries"]).is_empty()) {
            self.ensure_operators().await?
        }
        let attempt: Result<_> = async {
            let mut tx = self.begin().await?;
            let out = self.operator_batch(&c.user, &c.body, &ordered, &mut tx, false).await?;
            tx.commit_transaction().await.map_err(mongo)?;
            Ok(out)
        }.await;
        let (result, changed) = match attempt {
            Err(e) if matches!(s(&e.1["code"]), "conflict" | "duplicate") => {
                for ms in [0, 10, 30, 60] {
                    if ms > 0 { tokio::time::sleep(std::time::Duration::from_millis(ms)).await; }
                    let mut read = self.begin().await?;
                    match self.operator_batch(&c.user, &c.body, &ordered, &mut read, true).await {
                        Err(e) if e.1["code"] == "conflict" => continue,
                        result => return result.map(|(response, _)| response),
                    }
                }
                return Err(e);
            }
            other => other?,
        };
        for a in changed {
            self.exchange_event(&c.user, &a, "operator_current_changed", json!({}))
                .await
        }
        Ok(result)
    }
    pub(in crate::catalogs) async fn operator_batch(
        &self,
        user: &str,
        body: &Value,
        ordered: &[Value],
        tx: &mut Tx,
        replay_only: bool,
    ) -> Result<(Value, Vec<String>)> {
        let mut accounts = HashMap::new();
        for row in ordered {
            let a = s(&row["account_id"]);
            if !accounts.contains_key(a) {
                let g = self.account(user, a, Some(&mut *tx)).await.map_err(|e| {
                    if e.0 == 404 {
                        err(
                            422,
                            "unknown_account_id",
                            format!("Unknown account_id: {a}"),
                        )
                    } else {
                        e
                    }
                })?;
                accounts.insert(a, g);
            }
        }
        let ids = ordered
            .iter()
            .flat_map(|r| array(&r["entries"]))
            .map(|x| s(&x["id"]).to_owned())
            .collect::<HashSet<_>>();
        let directory = self
            .history_directory(ids.into_iter().collect(), &mut *tx)
            .await?;
        let mut warnings = vec![];
        for r in ordered {
            v2::validate(
                r,
                &accounts[s(&r["account_id"])],
                &directory.rows,
                &mut warnings,
            )?
        }
        let mut seen = HashMap::new();
        let mut pending = vec![];
        for r in ordered {
            let (a, id) = (s(&r["account_id"]), s(&r["record_id"]));
            if let Some(prior) = seen.insert((a, id), r) {
                if prior != r {
                    return Err(v2::conflict(r));
                }
            } else if let Some(old) = self
                .in_tx(RECORDS, record_scope(user, a, id), &mut *tx)
                .await?
            {
                if !v2::same_body(&old, r)? {
                    return Err(v2::conflict(r));
                }
            } else {
                pending.push(r)
            }
        }
        if replay_only && !pending.is_empty() {
            return Err(err(409, "conflict", "记录正在修改"));
        }
        let accepted = pending.len();
        let mut superseded = 0;
        let mut changed = vec![];
        for group in pending.chunk_by(|x, y| x["account_id"] == y["account_id"]) {
            let a = s(&group[0]["account_id"]);
            let g = &accounts[a];
            self.fence(&owner_filter(user, a), g, &mut *tx).await?;
            let mut state = self
                .rows(CURRENT)
                .find_one(row_scope(user, a, g))
                .session(&mut *tx)
                .await
                .map_err(mongo)?
                .map(records::document)
                .transpose()?
                .unwrap_or_default();
            let mut applied = false;
            for r in group {
                let effect = directory.snapshot(&mut state, r, &timestamp())?;
                if effect == "superseded" {
                    superseded += 1
                } else {
                    applied = true
                }
                self.rows(RECORDS)
                    .insert_one(record_doc(user, r, &body["producer"], effect)?)
                    .session(&mut *tx)
                    .await
                    .map_err(mongo)?;
                // The next snapshot sees BSON millisecond baselines.
                if effect == "applied" {
                    self.save_current(user, a, g, &state, &mut *tx).await?;
                    state = self
                        .rows(CURRENT)
                        .find_one(row_scope(user, a, g))
                        .session(&mut *tx)
                        .await
                        .map_err(mongo)?
                        .map(records::document)
                        .transpose()?
                        .ok_or_else(storage)?;
                }
            }
            self.prune_star(user, a, &mut *tx).await?;
            if applied {
                changed.push(a.to_owned())
            }
        }
        Ok((
            json!({"accepted":accepted,"duplicates":ordered.len()-accepted,"superseded":superseded,"warnings":warnings}),
            changed,
        ))
    }
    pub(super) async fn delete_record(&self, c: &Command) -> Result<Value> {
        let (u, a) = (&c.user, &c.account);
        let mut tx = self.begin().await?;
        let q = record_scope(u, a, &c.id);
        let target = self
            .in_tx(RECORDS, q.clone(), &mut tx)
            .await?
            .ok_or_else(|| err(404, "record_not_found", "Record not found"))?;
        let actual = self.account(u, a, Some(&mut tx)).await?;
        self.fence(&owner_filter(u, a), &actual, &mut tx).await?;
        let g = target["game"].as_str().unwrap_or("*");
        let mut events = vec![];
        let mut ids = HashSet::new();
        if self
            .rows(RECORDS)
            .delete_one(q)
            .session(&mut tx)
            .await
            .map_err(mongo)?
            .deleted_count
            != 1
        {
            return Err(storage());
        }
        let mut scope = owner_filter(u, a);
        scope.insert("game", target["game"].as_str());
        for (table, filter) in [(RECORDS, scope), (CORRECTIONS, row_scope(u, a, g))] {
            let mut cursor = self
                .rows(table)
                .find(filter)
                .session(&mut tx)
                .await
                .map_err(mongo)?;
            while let Some(row) = cursor.next(&mut tx).await {
                let mut v = read(row.map_err(mongo)?)?;
                if table == RECORDS {
                    v["entries"] = v2::stored_entries(&v)?;
                    ids.extend(array(&v["entries"]).iter().map(|x| s(&x["id"]).to_owned()));
                } else {
                    ids.insert(s(&v["operator_id"]).to_owned());
                }
                events.push((replay_key(&v)?, v));
            }
        }
        if !ids.is_empty()
            && !self.operators_ready()
            && self
                .rows(CATALOG)
                .find_one(doc! {})
                .session(&mut tx)
                .await
                .map_err(mongo)?
                .is_none()
        {
            return Err(storage());
        }
        let dir = self
            .history_directory(ids.into_iter().collect(), &mut tx)
            .await?;
        events.sort_by(|a, b| a.0.cmp(&b.0));
        let mut state = Value::Null;
        for (_, v) in events {
            if let Some(id) = v["record_id"].as_str() {
                let effect = dir.snapshot(&mut state, &v, &timestamp())?;
                if v["snapshot_effect"] != effect
                    && self
                        .rows(RECORDS)
                        .update_one(
                            record_scope(u, a, id),
                            doc! {"$set":{"snapshotEffect":effect}},
                        )
                        .session(&mut tx)
                        .await
                        .map_err(mongo)?
                        .matched_count
                        != 1
                {
                    return Err(storage());
                }
            } else {
                dir.correction(&mut state, &v)?
            }
        }
        if state.is_null() {
            self.rows(CURRENT)
                .delete_one(row_scope(u, a, g))
                .session(&mut tx)
                .await
                .map_err(mongo)?;
        } else {
            self.save_current(u, a, g, &state, &mut tx).await?
        }
        self.prune_star(u, a, &mut tx).await?;
        tx.commit_transaction().await.map_err(mongo)?;
        self.operator_event(c, "operator_current_changed", json!({}))
            .await;
        Ok(json!(true))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn v2_id_and_precision() {
        let r = json!({"record_id":"r","effective_at":"2026-01-01T00:00:00.000001Z","entries":[{"id":"char_a","star_level":3,"level":7,"elite":1,"discs":[],"star_stones":[]}]});
        let d = record_doc("u", &r, &json!({"platform":"p"}), "applied").unwrap();
        assert_eq!(
            d.get_array("entries").unwrap()[0]
                .as_document()
                .unwrap()
                .get_str("id")
                .unwrap(),
            "char_a"
        );
        let v = read(d).unwrap();
        assert_ne!(v["effective_at"], v["effective_at_precision"]);
        assert_eq!(v["effective_at_precision"], r["effective_at"]);
        assert_eq!(
            from_cursor(&URL_SAFE_NO_PAD.encode("2026-01-01T00:00:00Z|a|b"))
                .unwrap()
                .1,
            "a|b"
        );
    }
}
