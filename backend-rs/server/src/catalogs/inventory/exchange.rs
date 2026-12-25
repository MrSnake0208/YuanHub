use super::*;
use indexmap::IndexSet;
use std::collections::BTreeMap;

fn stale() -> Error {
    err(
        409,
        "inventory_state_stale",
        "库存盘点已变化，请回到盘点核对，再重新预览补记",
    )
}
fn unknown() -> Error {
    err(
        503,
        "annotation_result_unknown",
        "补记结果尚未确认，请原样重试",
    )
}
struct Prepared<'a> {
    record: &'a Record,
    duplicate: bool,
    existing: bool,
    ignored: HashSet<String>,
}
pub(in crate::catalogs) enum Change {
    Inventory(String),
    Mailbox(String, i64),
}
impl Catalogs {
    pub(in crate::catalogs) async fn publish_changes(&self, u: &str, events: Vec<Change>) {
        for event in events {
            match event {
                Change::Inventory(a) => self.changed(u, &a, "inventory_changed").await,
                Change::Mailbox(a, version) => {
                    self.accounts
                        .publish(
                            u,
                            &a,
                            "mailbox_changed",
                            &Uuid::new_v4().to_string(),
                            json!({"version":version,"account_id":a}),
                        )
                        .await
                }
            }
        }
    }
    pub(in crate::catalogs) async fn inventory_exchange(
        &self,
        u: &str,
        batch: Exchange,
        mode: Mode,
    ) -> Result<Value> {
        let mut games = BTreeMap::new();
        let mut need_seed = false;
        let mut need_agents = false;
        for r in &batch.records {
            if !games.contains_key(&r.account_id) {
                let game = self.game(u, &r.account_id, None).await.map_err(|e| {
                    if e.status == 404 {
                        err(
                            422,
                            "unknown_account_id",
                            format!("Unknown account_id: {}", r.account_id),
                        )
                    } else {
                        e
                    }
                })?;
                games.insert(r.account_id.clone(), game);
            }
            let needed = if r.entity_type == "agent" {
                &mut need_agents
            } else {
                &mut need_seed
            };
            if mode != Mode::Preview
                && !*needed
                && !r.entries.is_empty()
                && (r.entity_type != "agent" || !self.operators_ready())
            {
                *needed = self
                    .rows(LOG)
                    .find_one(scoped(u, &r.account_id, doc! {"recordId":&r.record_id}))
                    .projection(doc! {"_id":1})
                    .await
                    .map_err(failure)?
                    .is_none();
            }
        }
        if need_agents {
            self.ensure_operators().await.map_err(discard)?;
        }
        if need_seed {
            self.ensure_items().await?;
        }
        for attempt in 0..3 {
            match self.import_attempt(u, &batch, mode, &games).await {
                Err(e) if e.code == "commit_unknown" && matches!(mode, Mode::Annotate(_)) => {
                    return Err(unknown());
                }
                Err(e) if matches!(e.code, "inventory_busy" | "duplicate") => {
                    if let Mode::Annotate(expected) = mode {
                        if e.code == "duplicate" && attempt < 2 {
                            continue;
                        }
                        let a = &batch.records[0].account_id;
                        let mut tx = self.begin().await.map_err(discard)?;
                        let game = self.game(u, a, Some(&mut tx)).await?;
                        let rev = self.revision(u, a, &mut tx).await?;
                        let mut duplicates = true;
                        for r in &batch.records {
                            if let Some(old) = self
                                .rows(LOG)
                                .find_one(scoped(u, a, doc! {"recordId":&r.record_id}))
                                .session(&mut tx)
                                .await
                                .map_err(failure)?
                            {
                                check_existing(r, &old, true)?;
                            } else {
                                duplicates = false;
                            }
                        }
                        if duplicates {
                            return Ok(receipt(0, batch.records.len(), 0, 0, &IndexSet::new()));
                        }
                        return Err(if rev != expected || games[a] != game {
                            stale()
                        } else {
                            unknown()
                        });
                    }
                    if attempt == 2 {
                        return Err(if e.code == "duplicate" {
                            storage()
                        } else {
                            busy()
                        });
                    }
                }
                result => return result,
            }
        }
        Err(busy())
    }
    async fn import_attempt(
        &self,
        u: &str,
        batch: &Exchange,
        mode: Mode,
        games: &BTreeMap<String, String>,
    ) -> Result<Value> {
        let mut tx = self.begin().await.map_err(discard)?;
        let mut events = vec![];
        let result = self
            .import_in_session(u, batch, mode, games, &mut tx, &mut events)
            .await?;
        tx.commit_transaction().await.map_err(failure)?;
        self.publish_changes(u, events).await;
        Ok(result)
    }
    pub(in crate::catalogs) async fn import_in_session(
        &self,
        u: &str,
        batch: &Exchange,
        mode: Mode,
        games: &BTreeMap<String, String>,
        tx: &mut Tx,
        events: &mut Vec<Change>,
    ) -> Result<Value> {
        for (a, g) in games {
            if &self.game(u, a, Some(tx)).await? != g {
                return Err(if mode == Mode::Import {
                    busy()
                } else {
                    stale()
                });
            }
        }
        let mut seen = BatchKeys::default();
        let mut persisted = HashSet::new();
        let mut warnings = IndexSet::new();
        let mut prepared = vec![];
        let mut agents = None;
        for r in &batch.records {
            let key = (&r.account_id, &r.record_id);
            let mut ignored = HashSet::new();
            let (duplicate, existing) = if !seen.first(r)? {
                (true, persisted.contains(&key))
            } else {
                let old = self
                    .rows(LOG)
                    .find_one(scoped(u, &r.account_id, doc! {"recordId":&r.record_id}))
                    .session(&mut *tx)
                    .await
                    .map_err(failure)?;
                if let Some(d) = &old {
                    persisted.insert(key);
                    check_existing(r, d, mode != Mode::Import)?
                } else {
                    // 过渡版仅限制新增记录，回退后仍可读取和重放已有流水。
                    if r.record_type == REWARD
                        && r.stamina_cost.is_none()
                        && r.acquisition_channel.as_deref().is_some_and(|s| s.contains("派遣"))
                    {
                        return Err(invalid().at(&r.record_id, None));
                    }
                    let game = &games[&r.account_id];
                    for e in &r.entries {
                        let at = |x: Error| x.at(&r.record_id, Some(&e.id));
                        let unknown = || {
                            at(err(
                                422,
                                "unknown_entity_id",
                                format!("Unknown {} id: {}", r.entity_type, e.id),
                            ))
                        };
                        if r.entity_type == "agent" {
                            if agents.is_none() {
                                agents = Some(self.batch_agents(batch, tx).await?);
                            }
                            let agent = agents
                                .as_ref()
                                .and_then(|m| m.get(&e.id))
                                .ok_or_else(unknown)?;
                            if !agent.supports(game) {
                                if r.record_type != SNAPSHOT || e.count != 0 {
                                    return Err(at(err(
                                        422,
                                        "agent_game_mismatch",
                                        format!("Agent {} is not available in {game}", e.id),
                                    )));
                                }
                                ignored.insert(e.id.clone());
                                warnings.insert(format!(
                                    "已忽略{game}不支持的零值密探：{}",
                                    e.name.as_ref().unwrap_or(&e.id)
                                ));
                            }
                        } else if self
                            .rows(ITEMS)
                            .find_one(doc! {"entityType":"item","entityId":&e.id})
                            .projection(doc! {"_id":1})
                            .session(&mut *tx)
                            .await
                            .map_err(failure)?
                            .is_none()
                        {
                            return Err(unknown());
                        }
                    }
                }
                (old.is_some(), old.is_some())
            };
            prepared.push(Prepared {
                record: r,
                duplicate,
                existing,
                ignored,
            });
        }
        if mode == Mode::Preview {
            let rev = self.revision(u, &batch.records[0].account_id, tx).await?;
            let mut entries = vec![];
            let mut can = true;
            for p in prepared {
                let r = p.record;
                let s = self
                    .load_stock(u, &r.account_id, &r.entity_type, tx)
                    .await?;
                for e in &r.entries {
                    let baseline = s.baseline(&r.entity_type, &e.id);
                    let covered = p.existing || baseline >= Some(r.effective_at);
                    can &= covered;
                    entries.push(json!({"record_id":r.record_id,"entity_type":r.entity_type,"id":e.id,"baseline_at":baseline,"effective_at":r.effective_at,"history_only":covered}));
                }
            }
            return Ok(
                json!({"expected_inventory_revision":rev,"entries":entries,"can_confirm":can}),
            );
        }
        // Claim the same account fences as the Kotlin importer, in sorted account order.
        let mut fenced = HashSet::new();
        for p in prepared.iter().filter(|p| !p.duplicate) {
            let a = p.record.account_id.as_str();
            if (p.record.entity_type == "agent" || mode != Mode::Import) && fenced.insert(a) {
                self.fence(&owner_filter(u, a), &games[a], tx)
                    .await
                    .map_err(|e| if e.0 == 409 { busy() } else { storage() })?;
                if let Mode::Annotate(expected) = mode {
                    self.bump(u, a, Some(expected), tx).await?;
                }
            }
        }
        let mut accepted = IndexSet::new();
        let mut changed = IndexSet::new();
        let mut history = 0;
        let mut superseded = 0;
        let mut duplicates = 0;
        for p in prepared {
            if p.duplicate {
                duplicates += 1;
                continue;
            }
            let r = p.record;
            let a = r.account_id.as_str();
            accepted.insert(a);
            if let Some(version) = self.consume_daily(u, r, tx).await? {
                events.push(Change::Mailbox(a.into(), version));
            }
            let mut s = self.load_stock(u, a, &r.entity_type, tx).await?;
            let received = now();
            let effect = s.apply(r, &p.ignored, mode != Mode::Import, received)?;
            let mut row = record_doc(u, r, &batch.producer, effect, received);
            if let Some(connection) = batch.source() {
                row.insert("sourceConnectionId", connection);
            }
            self.rows(LOG)
                .insert_one(row)
                .session(&mut *tx)
                .await
                .map_err(failure)?;
            match effect {
                APPLIED => {
                    self.save_stock(u, a, &r.entity_type, &s, tx).await?;
                    changed.insert(a);
                }
                HISTORY => history += 1,
                SUPERSEDED => superseded += 1,
                _ => return Err(storage()),
            }
        }
        for a in changed {
            self.bump(u, a, None, tx).await?;
        }
        for a in accepted.into_iter().filter(|_| batch.source().is_none()) {
            events.push(Change::Inventory(a.into()));
        }
        Ok(receipt(
            batch.records.len() - duplicates,
            duplicates,
            history,
            superseded,
            &warnings,
        ))
    }
}
fn check_existing(r: &Record, old: &Document, annotation: bool) -> Result<()> {
    r.duplicate(&record(old)?)?;
    if annotation && old.get_str("stockEffect").ok() != Some(HISTORY) {
        return Err(err(
            409,
            "annotation_would_change_stock",
            "同一记录已影响库存，请核对操作历史，不能当作补记成功",
        )
        .at(&r.record_id, r.entries.first().map(|e| e.id.as_str())));
    }
    Ok(())
}
fn receipt(
    accepted: usize,
    duplicates: usize,
    history: usize,
    superseded: usize,
    warnings: &IndexSet<String>,
) -> Value {
    json!({"accepted":accepted,"duplicates":duplicates,"history_only":history,"superseded":superseded,"warnings":warnings})
}
