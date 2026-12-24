use super::*;
use directory::RecordCatalog;
use exchange::{ANNOTATION, export, objective};
use yuanhub_application::catalogs::instant;
fn audit_doc(c: &Command, r: &Value, items: &[Value], producer: &Value) -> Result<Document> {
    let mut revisions = Document::new();
    let mut statuses = Document::new();
    for item in items {
        let id = s(&item["operator_id"]);
        records::path(id)?;
        if let Some(rev) = item["revision"].as_i64() {
            revisions.insert(id, rev);
        }
        statuses.insert(id, s(&item["status"]));
    }
    let mut row = doc! {"userId":&c.user,"accountId":&c.account,"sourceAccountId":s(&r["account_id"]),"recordId":s(&r["record_id"]),"game":c.game.as_deref().ok_or_else(storage)?,"sourceKind":s(&r["source_kind"]),"snapshotScope":s(&r["snapshot_scope"]),"payload":r.to_string(),"revisions":revisions,"statuses":statuses,"importedAt":DateTime::now(),"channel":"web","producerName":s(&producer["platform"]).trim().chars().take(64).collect::<String>(),"producerVersion":s(&producer["version"]).trim().chars().take(64).collect::<String>(),"_class":"com.lhs.share.hub.repository.entity.OperatorV3ImportRecord"};
    if let Some(agent) = &c.user_agent {
        row.insert("userAgent", agent);
    }
    Ok(row)
}
fn prior_items(a: &str, r: &Value, prior: Document) -> Result<Vec<Value>> {
    let payload: Value =
        serde_json::from_str(prior.get_str("payload").map_err(discard)?).map_err(discard)?;
    let same = payload == *r;
    let revisions = prior.get_document("revisions").map_err(discard)?;
    let mut out = vec![];
    for e in array(&r["entries"]) {
        let id = s(&e["operator_id"]);
        let mut item = exchange::item(a, id, r);
        if same {
            if prior
                .get_document("statuses")
                .ok()
                .and_then(|d| d.get_str(id).ok())
                == Some("review")
            {
                item["status"] = json!("review")
            }
            item["warnings"] = json!([exchange::issue(
                "duplicate_record",
                "record_id was already committed",
                None
            )]);
        } else {
            exchange::reject(
                &mut item,
                err(
                    422,
                    "idempotency_conflict",
                    "record_id was already used with different content",
                ),
            )
        }
        if let Ok(n) = revisions.get_i64(id) {
            item["target_revision"] = json!(n);
            item["revision"] = json!(n)
        }
        out.push(item)
    }
    Ok(out)
}
fn scope_error(e: Error) -> Error {
    if e.0 == 404 {
        err(
            403,
            "account_scope_mismatch",
            "Target account is not owned by the current user",
        )
    } else {
        e
    }
}
impl Catalogs {
    pub(super) async fn exchange_event(&self, u: &str, a: &str, kind: &str, mut payload: Value) {
        payload["account_id"] = json!(a);
        self.accounts
            .publish(u, a, kind, &Uuid::new_v4().to_string(), payload)
            .await;
    }
    pub(super) async fn reviews(&self, c: &Command) -> Result<Value> {
        let (u, a) = (&c.user, &c.account);
        let mut tx = self.begin().await?;
        self.account(u, a, Some(&mut tx))
            .await
            .map_err(scope_error)?;
        let mut q = owner_filter(u, a);
        if c.op == CloseReview {
            q.insert("operatorId", &c.id);
        }
        let mut cursor = self
            .rows(REVIEWS)
            .find(q.clone())
            .sort(doc! {"updatedAt":-1})
            .session(&mut tx)
            .await
            .map_err(mongo)?;
        let mut seen = HashSet::new();
        let mut out = vec![];
        let mut ids = vec![];
        while let Some(d) = cursor.next(&mut tx).await {
            let v = read(d.map_err(mongo)?)?;
            if c.op == CloseReview {
                if !ids.is_empty() || v["record_id"] == c.body["record_id"] {
                    ids.push(v["record_id"].as_str().ok_or_else(storage)?.to_owned())
                }
            } else if seen.insert(s(&v["operator_id"]).to_owned()) {
                let mut row = fields(
                    &v,
                    "account_id record_id operator_id status document warnings blocking_errors updated_at",
                );
                row["document"] = serde_json::from_str(s(&v["document"])).map_err(discard)?;
                for key in ["warnings", "blocking_errors"] {
                    for issue in row[key].as_array_mut().ok_or_else(storage)? {
                        *issue = fields(issue, "code message field");
                    }
                }
                out.push(row)
            }
        }
        if !ids.is_empty() {
            q.insert("recordId", doc! {"$in":ids});
            self.rows(REVIEWS)
                .delete_many(q)
                .session(&mut tx)
                .await
                .map_err(mongo)?;
        }
        tx.commit_transaction().await.map_err(mongo)?;
        Ok(if c.op == CloseReview {
            json!(true)
        } else {
            Value::Array(out)
        })
    }
    pub(super) async fn current_rows(
        &self,
        u: &str,
        a: &str,
        game: Option<&str>,
        tx: &mut Tx,
    ) -> Result<Vec<Value>> {
        let mut q = owner_filter(u, a);
        if let Some(g) = game {
            q.insert("game", doc! {"$in":[g,"*","universal"]});
        }
        let mut cursor = self
            .rows(CURRENT)
            .find(q)
            .sort(doc! {"updatedAt":-1})
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        let mut rows = vec![];
        while let Some(d) = cursor.next(&mut *tx).await {
            rows.push(records::document(d.map_err(mongo)?)?)
        }
        Ok(rows)
    }
    pub(super) async fn import_operators(&self, c: &Command) -> Result<Value> {
        self.import_with_source(c, None).await
    }
    pub(in crate::catalogs) async fn import_with_source(
        &self,
        c: &Command,
        connection: Option<&str>,
    ) -> Result<Value> {
        let preview = c.op == ImportPreview;
        let doc = c.body.get("document").unwrap_or(&c.body);
        if connection.is_none() && !preview && !matches!(doc["version"].as_i64(), Some(3..=5)) {
            return self.import_v2(c).await;
        }
        let wrapped;
        let body = if connection.is_some() {
            wrapped = exchange::scan_command(&c.body, &c.account, preview)?;
            &wrapped
        } else {
            &c.body
        };
        let plan = exchange::parse(body, preview)?;
        let mut all = vec![];
        for r in array(&plan.document["records"]) {
            // A full annotation record can add resets for subjects omitted by the producer.
            let remaining = preview.then(|| exchange::PREVIEW_LIMIT.saturating_sub(all.len()));
            if remaining.is_some_and(|n| array(&r["entries"]).len() > n) {
                return Err(exchange::preview_limit_error());
            }
            let a = plan.mapping[s(&r["account_id"])];
            let _guard = if preview {
                None
            } else {
                Some(super::super::receipt_guard((IMPORTS, &c.user, a, s(&r["record_id"]))).await)
            };
            if !preview && !self.operators_ready() && !array(&r["entries"]).is_empty() {
                self.account(&c.user, a, None).await.map_err(scope_error)?;
                self.ensure_operators().await?;
            }
            let mut tx = self.begin().await?;
            let game = self
                .account(&c.user, a, Some(&mut tx))
                .await
                .map_err(scope_error)?;
            if r["game"] != "universal" && r["game"] != game {
                return Err(exchange::record_error(
                    err(
                        422,
                        "account_game_mismatch",
                        "Record game must match the target account game",
                    ),
                    r,
                ));
            }
            let command = Command {
                op: c.op,
                user: c.user.clone(),
                account: a.into(),
                game: Some(game),
                id: String::new(),
                file: None,
                body: Value::Null,
                idempotency_key: None,
                user_agent: c.user_agent.clone(),
            };
            let mut q = owner_filter(&c.user, a);
            q.insert("recordId", s(&r["record_id"]));
            if let Some(existing) = self
                .rows(IMPORTS)
                .find_one(q)
                .session(&mut tx)
                .await
                .map_err(mongo)?
            {
                let items = prior_items(a, r, existing)?;
                tx.commit_transaction().await.map_err(mongo)?;
                if connection.is_some() && !preview {
                    self.scan_events(&command, &items).await;
                }
                all.extend(items);
                continue;
            }
            let entries = array(&r["entries"]);
            let ids = entries
                .iter()
                .map(|x| s(&x["operator_id"]).to_owned())
                .collect::<Vec<_>>();
            let mut cache = RecordCatalog::default();
            cache.load(self, &mut tx, &ids).await?;
            let annotation = r["record_type"] == ANNOTATION;
            let (items, changed) = if annotation {
                (
                    self.import_subjects(&command, r, &cache, remaining, &mut tx)
                        .await?,
                    false,
                )
            } else {
                self.import_objective(
                    &command,
                    r,
                    &mut cache,
                    plan.confirm,
                    connection.is_some(),
                    &mut tx,
                )
                .await?
            };
            let accepted = !items.iter().any(|x| x["status"] == "rejected");
            let full = r["snapshot_scope"] == "full";
            if !preview && accepted && (annotation || !items.is_empty() || full) {
                let mut audit = audit_doc(&command, r, &items, &plan.document["producer"])?;
                if let Some(id) = connection {
                    audit.insert("channel", "openapi");
                    audit.insert("connectionId", id);
                }
                self.rows(IMPORTS)
                    .insert_one(audit)
                    .session(&mut tx)
                    .await
                    .map_err(mongo)?;
            }
            if !preview && let Some(id) = connection {
                self.queue_scan(&command, id, plan.document, r, &items, &mut tx)
                    .await?;
            }
            tx.commit_transaction().await.map_err(mongo)?;
            if !preview && connection.is_some() {
                self.scan_events(&command, &items).await
            }
            if !preview && changed && (connection.is_none() || items.is_empty()) {
                self.operator_event(&command, "operator_current_changed", json!({}))
                    .await
            }
            if !preview && accepted && annotation {
                for x in full
                    .then_some(json!({}))
                    .into_iter()
                    .chain(entries.iter().map(|x| fields(x, "operator_id")))
                {
                    for kind in [
                        "operator_annotation",
                        "operator_growth_target",
                        "operator_favorites",
                    ] {
                        self.operator_event(&command, kind, x.clone()).await
                    }
                }
            }
            all.extend(items);
        }
        Ok(exchange::summary(all, preview))
    }
    async fn import_objective(
        &self,
        c: &Command,
        r: &Value,
        cache: &mut RecordCatalog,
        confirm: bool,
        scanning: bool,
        tx: &mut Tx,
    ) -> Result<(Vec<Value>, bool)> {
        let (u, a) = (&c.user, &c.account);
        let game = c.game.as_deref().ok_or_else(storage)?;
        // This view is for preparation only. Writes and final receipts must observe prior form updates.
        let rows = self.current_rows(u, a, Some(game), tx).await?;
        let find = |g: &str| rows.iter().find(|x| x["game"] == g).map(|x| &x["entries"]);
        let legacy = find("*").unwrap_or(&Value::Null);
        let view = objective::View {
            account: a,
            game,
            specific: find(game).unwrap_or(&Value::Null),
            generic: find("universal").unwrap_or(legacy),
            legacy,
            confirm,
        };
        let mut prepared = vec![];
        for entry in array(&r["entries"]) {
            let id = s(&entry["operator_id"]);
            let members = if cache.entries[id].is_null() {
                vec![]
            } else {
                cache.members(self, tx, id).await?
            };
            let mut item = view.prepare(r, entry, &cache.entries[id], &members)?;
            if scanning {
                item.restrict_scan(entry);
            }
            prepared.push(item)
        }
        objective::shared_conflicts(&mut prepared);
        if c.op == ImportPreview {
            return Ok((prepared.into_iter().map(|x| x.response).collect(), false));
        }
        let full = r["snapshot_scope"] == "full"
            && prepared
                .iter()
                .all(|x| !matches!(s(&x.response["status"]), "review" | "rejected"));
        let changed = full || prepared.iter().any(|x| x.patch.is_some());
        if changed {
            self.fence(&owner_filter(u, a), game, tx).await?
        }
        let mut written = HashSet::new();
        let mut items = vec![];
        for item in prepared {
            if let Some(mut patch) = item.patch {
                let id = s(&item.response["operator_id"]);
                if !written.insert(item.base) {
                    let fresh = records::select(
                        self.current_rows(u, a, Some(game), tx).await?,
                        Some(game),
                    )?;
                    patch["expected_revision"] = json!(
                        fresh
                            .first()
                            .and_then(|v| v["entries"][id]["revision"].as_i64())
                            .unwrap_or(0)
                    );
                }
                let command = Command {
                    op: Patch,
                    id: id.into(),
                    body: patch,
                    ..c.clone()
                };
                self.records_in_session(&command, tx, cache).await?;
            }
            items.push(item.response)
        }
        if full {
            let mut q = owner_filter(u, a);
            q.insert("game", game);
            if let Some(d) = self
                .rows(CURRENT)
                .find_one(q)
                .session(&mut *tx)
                .await
                .map_err(mongo)?
            {
                let mut state = records::document(d)?;
                let ids = array(&r["entries"])
                    .iter()
                    .map(|x| s(&x["operator_id"]).to_owned())
                    .collect::<Vec<_>>();
                let keep: HashSet<&str> = ids.iter().map(String::as_str).collect();
                state["entries"]
                    .as_object_mut()
                    .ok_or_else(storage)?
                    .retain(|key, _| keep.contains(key.as_str()));
                let mut dir = current::replay::Directory::default();
                for id in &ids {
                    dir.groups
                        .insert(id.clone(), cache.members(self, tx, id).await?);
                }
                let now = timestamp();
                dir.forms(&mut state["entries"], &ids, &now)?;
                state["updated_at"] = now;
                state["full_baseline_at"] = json!(instant(&r["effective_at"])?);
                self.save_current(u, a, game, &state, tx).await?;
                self.prune_star(u, a, tx).await?;
            }
        }
        let request = Command {
            op: Current,
            ..c.clone()
        };
        let (final_rows, _) = self.records_in_session(&request, tx, cache).await?;
        for v in &mut items {
            if v["status"] == "rejected" {
                continue;
            }
            let entry = &final_rows[0]["entries"][s(&v["operator_id"])];
            let rev = entry["revision"].as_i64().unwrap_or(0);
            v["revision"] = json!(rev);
            v["target_revision"] = json!(rev);
            v["observed_status"] = entry["combat_stats"]["observed_status"].clone()
        }
        Ok((items, changed))
    }
    pub(super) async fn export_operators(&self, c: &Command) -> Result<Value> {
        let version = c.body["version"]
            .as_i64()
            .filter(|n| (2..=5).contains(n))
            .ok_or_else(|| {
                err(
                    422,
                    "unsupported_exchange_version",
                    "Export version must be 2, 3, 4 or 5",
                )
            })?;
        let u = &c.user;
        let account = c.body["account_id"].as_str();
        let q = match (account, c.body["scope"].as_str()) {
            (Some(id), None) => owner_filter(u, id),
            (None, Some("all")) => doc! {"userId":u,"$expr":{"$eq":["$userId",{"$literal":u}]}},
            _ => return Err(invalid("Specify account_id or scope=all")),
        };
        let catalog = self.public_operators().await?;
        let mut tx = self.begin().await?;
        let mut cursor = self
            .rows("sub_accounts")
            .find(q)
            .projection(doc! {"accountId":1,"name":1,"game":1})
            .sort(doc! {"createdAt":1})
            .session(&mut tx)
            .await
            .map_err(mongo)?;
        let mut accounts = vec![];
        let mut records = vec![];
        let now = timestamp();
        let uuid = Uuid::new_v4().simple();
        while let Some(row) = cursor.next(&mut tx).await {
            let d = row.map_err(mongo)?;
            let a = d.get_str("accountId").map_err(discard)?;
            let game = d.get_str("game").unwrap_or("代号鸢");
            let mut entry = json!({"id":a,"name":d.get_str("name").map_err(discard)?});
            if version >= 3 {
                entry["game_scope"] = json!(game)
            }
            accounts.push(entry);
            let prefix = format!("myshare:export:{uuid}:{a}");
            let rows = self.current_rows(u, a, None, &mut tx).await?;
            if version == 2 {
                for row in rows {
                    let mut record = export::legacy(a, &prefix, &row)?;
                    if let Some(bound) = &c.game {
                        if record["game"].is_null() || record["game"] == "universal" {
                            let entries = record["entries"].as_array_mut().ok_or_else(storage)?;
                            entries.retain(|e| {
                                array(&catalog["operators"]).iter().any(|item| {
                                    item["id"] == e["id"]
                                        && array(&item["games"]).contains(&json!(bound))
                                })
                            });
                            if entries.is_empty() {
                                continue;
                            }
                        } else if record["game"] != *bound {
                            continue;
                        }
                    }
                    records.push(record)
                }
                continue;
            }
            let mut merged = std::collections::BTreeMap::new();
            for row in rows
                .iter()
                .filter(|x| matches!(s(&x["game"]), "*" | "universal"))
                .chain(rows.iter().filter(|x| x["game"] == game))
            {
                merged.extend(row["entries"].as_object().ok_or_else(storage)?.clone());
            }
            let mut cache = RecordCatalog::default();
            cache
                .load(self, &mut tx, &merged.keys().cloned().collect::<Vec<_>>())
                .await?;
            let objective = Value::Array(
                merged
                    .iter()
                    .map(|(id, x)| export::objective(id, x, &cache.entries[id], version))
                    .collect(),
            );
            let annotations = export::annotations(&self.subjects(u, a, &mut tx).await?, version);
            for (suffix, kind, entries) in [
                ("objective", "operator_snapshot", objective),
                ("annotations", ANNOTATION, annotations),
            ] {
                records.push(json!({"account_id":a,"record_id":format!("{prefix}:{suffix}"),"record_type":kind,"game":game,"effective_at":now,"snapshot_scope":"full","source_kind":"backup","entries":entries}))
            }
        }
        if account.is_some() && accounts.is_empty() {
            return Err(err(404, "account_not_found", "Account not found"));
        }
        tx.commit_transaction().await.map_err(mongo)?;
        Ok(
            json!({"format":"myshare-operator-exchange","version":version,"exported_at":now,"catalog_version":catalog["catalog_version"],"producer":{"platform":"myshare","version":if version==2{"5"}else{"6"}},"accounts":accounts,"records":records}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audit_preserves_source_and_case_sensitive_revision_keys() {
        let c = Command {
            user: "u".into(),
            account: "a".into(),
            game: Some("如鸢".into()),
            op: Import,
            id: String::new(),
            body: Value::Null,
            file: None,
            idempotency_key: None,
            user_agent: None,
        };
        let mut r = json!({"account_id":"src","record_id":"r","source_kind":"scan","snapshot_scope":"listed","entries":[{"operator_id":"char_A","level":10}]});
        let items = [json!({"operator_id":"char_A","status":"review","revision":6})];
        let row = audit_doc(&c, &r, &items, &json!({"platform":"p","version":"1"})).unwrap();
        let duplicate = prior_items("a", &r, row.clone()).unwrap();
        assert_eq!(duplicate[0]["status"], "review");
        assert_eq!(duplicate[0]["revision"], 6);
        r["entries"][0]["level"] = json!(11);
        let conflict = prior_items("a", &r, row).unwrap();
        assert_eq!(
            conflict[0]["blocking_errors"][0]["code"],
            "idempotency_conflict"
        );
    }
}
