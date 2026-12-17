//! Original restricted append and download plans used when extended actions are disabled.
use super::*;
use merge::{need, reject, snapshot};
#[derive(Serialize)]
pub struct Upload {
    pub remote: Backup,
    pub pools: Vec<Pool>,
    pub additions: Vec<Event>,
    pub changes: Vec<Change>,
    pub bases: Vec<Base>,
}
impl Context<'_> {
    pub(super) fn append(&self, plan: &Plan, d: &Catalog) -> Result<Option<Upload>> {
        let mut pools: IndexMap<_, _> = self
            .archive
            .pools
            .iter()
            .map(|p| (p.pool_id.clone(), p.clone()))
            .collect();
        let mut changes = vec![];
        let mut additions = vec![];
        let mut n = self.archive.next_event_order.max(
            self.hub
                .events
                .iter()
                .map(|e| e.sort_order)
                .max()
                .unwrap_or(0)
                + 1,
        );
        let groups: Vec<_> = plan.groups.iter().filter(|g| g.selected()).collect();
        reject!(groups.is_empty());
        for g in &groups {
            reject!(
                !matches!(g.selection(), Some("apply" | "use_local"))
                    || g.rows.iter().any(|r| !matches!(
                        r.kind.as_str(),
                        "event" | "order" | "progress"
                    ) || r.local.is_none())
            );
            let cat = need!(g.catalog_pool_id.as_ref());
            let def = need!(d.pools.get(cat));
            let pid = need!(g.hub_pool_id.as_ref());
            let prev = pools.get(pid);
            reject!(
                def.hidden
                    || !def.enabled
                    || def.game != self.pair.game
                    || prev.is_some_and(|p| p.snapshot.catalog_pool_id.as_ref() != Some(cat))
            );
            let rows: HashMap<_, _> = g
                .rows
                .iter()
                .filter(|r| r.kind == "event")
                .map(|r| (&r.key, r))
                .collect();
            reject!(
                rows.is_empty()
                    || rows.values().any(|r| r.status != "local_only"
                        || r.hub.is_some()
                        || r.base.is_some()
                        || r.local_key.as_ref() != Some(&r.key)
                        || r.local.as_ref().is_none_or(|f| f.rarity != Some(5)
                            || f.deleted != Some(false)
                            || f.batch_id.is_some()
                            || f.catalog_pool_id.as_ref() != Some(cat)))
            );
            let order = need!(g.rows.iter().find(|r| r.kind == "order"));
            let progress = need!(g.rows.iter().find(|r| r.kind == "progress"));
            reject!(
                [order, progress]
                    .iter()
                    .any(|r| r.base.is_some() && r.base != r.hub)
            );
            let old = order
                .hub
                .as_ref()
                .and_then(|f| f.ids.as_deref())
                .unwrap_or_default();
            let ids = need!(order.local.as_ref().and_then(|f| f.ids.as_ref()));
            let suffix = need!(ids.strip_prefix(old));
            let tail = need!(progress.local.as_ref());
            reject!(
                suffix.len() != rows.len()
                    || suffix.iter().any(|k| !rows.contains_key(k))
                    || tail.last_gold_id.as_ref() != suffix.last()
            );
            let prior = prev.and_then(|p| p.progress);
            reject!(prior.is_some_and(|n| {
                tail.count.is_none()
                    || n > 0
                        && rows[&suffix[0]]
                            .local
                            .as_ref()
                            .and_then(|v| v.pull_span)
                            .unwrap_or(0)
                            <= n
            }));
            let snap = snapshot(d, def, prev);
            let mut p = prev
                .cloned()
                .unwrap_or_else(|| Pool::new(pid.clone(), snap.clone(), None));
            p.progress = tail.count;
            let created_pool = prev.is_none();
            pools.insert(pid.clone(), p);
            for id in suffix {
                let f = need!(rows[id].local.as_ref());
                let aid = need!(f.agent_id.as_ref());
                let slot = snap.up_agents.iter().find(|s| s.id == *aid);
                let op = d.agents.get(aid);
                reject!(
                    slot.is_some_and(|s| !s.active)
                        || slot.is_none() && !op.is_some_and(|o| o.rarity == 5)
                );
                let name = need!(slot.map(|s| &s.name).or_else(|| op.map(|o| &o.name)));
                let agent = Agent {
                    agent_id: aid.clone(),
                    name: name.clone(),
                    temporary: false,
                    catalog_revision: snap.catalog_revision.clone(),
                    rarity: 5,
                };
                additions.push(Event {
                    event_id: id.clone(),
                    pool_id: pid.clone(),
                    pool_snapshot: snap.clone(),
                    agent_snapshot: agent,
                    pull_span: f.pull_span,
                    sort_order: n,
                    up_status: need!(f.up_status.clone()),
                    acquired_date: f.acquired_date.clone(),
                    note: f.note.clone(),
                    source: "yuanassist".into(),
                    batch_id: None,
                    created_at: epoch(),
                    updated_at: epoch(),
                    deleted_at: None,
                    deleted_revision: None,
                    import_batch_id: None,
                    imported_at: None,
                    batch_count_deducted: false,
                });
                n = n.checked_add(1).ok_or_else(stale)?;
            }
            changes.push(Change {
                group_id: g.group_id.clone(),
                pool_id: pid.clone(),
                catalog_pool_id: cat.clone(),
                created_pool,
                previous_progress: prior,
                progress: tail.count,
                event_ids: suffix.to_vec(),
                selection: need!(g.selection()).into(),
                batch_ids: vec![],
                actions: vec![],
            })
        }
        let mut next = self.hub.clone();
        next.pools = pools.into_values().collect();
        next.events.extend_from_slice(&additions);
        next.archive_revision += 1;
        next.validate()?;
        size(digest::byte_size(&next)?, MAX_BYTES)?;
        if next.total() != plan.after {
            return Err(invalid("上传总抽与计划不符"));
        }
        let facts = Facts::new(&next, d, &HashMap::new())?;
        let mut bases = vec![];
        for r in groups.iter().flat_map(|g| &g.rows) {
            let k = r.id();
            let f = need!(facts.values.get(&k));
            reject!(
                Some(f) != r.local.as_ref()
                    || f.catalog_pool_id
                        .as_ref()
                        .is_some_and(|id| facts.blocked.contains_key(id))
            );
            bases.push(self.base(&k, need!(r.local_key.as_ref()), f)?)
        }
        check_delta(self.bases, &bases)?;
        Ok(Some(Upload {
            remote: self.hub.clone(),
            pools: next.pools,
            additions,
            changes,
            bases,
        }))
    }
    pub(super) fn download(&self, plan: &Plan, d: &Catalog) -> Result<Option<Candidate>> {
        let groups: Vec<_> = plan
            .groups
            .iter()
            .filter(|g| g.selected())
            .cloned()
            .collect();
        reject!(groups.is_empty());
        let ids = groups.iter().map(|g| g.group_id.clone()).collect();
        if let Some(doc) = &plan.normalized_document {
            let document = digest::string(doc)?;
            if Backup::read(tree(document.as_bytes())?)? != *doc {
                return Err(invalid("转换结果无法完整保存"));
            }
            return Ok(Some(Candidate {
                document,
                bases: vec![],
                ids,
            }));
        }
        reject!(groups.iter().any(|g| !matches!(
            g.selection(),
            Some("apply" | "use_hub" | "keep_both")
        ) || g.risks.iter().any(|x| matches!(
            *x,
            "delete" | "restore" | "delete_conflict" | "unknown_progress"
        )) || g.risks.contains(&"possible_duplicate")
            && g.selection() != Some("keep_both")));
        let local = &self.phone.doc;
        if local.archive_revision >= i64::MAX - 1 {
            return Err(invalid("本机招募版本超限"));
        }
        let mut out = tree(self.phone.raw().as_bytes())?;
        out["archive_revision"] = json!(local.archive_revision + 1);
        let mut pools: HashMap<_, _> = local
            .pools
            .iter()
            .enumerate()
            .map(|(i, p)| (p.pool_id.clone(), i))
            .collect();
        let events: HashMap<_, _> = local
            .events
            .iter()
            .enumerate()
            .map(|(i, e)| (&e.event_id, i))
            .collect();
        let batches: HashMap<_, _> = local
            .batches
            .iter()
            .enumerate()
            .map(|(i, b)| (&b.batch_id, i))
            .collect();
        let remote: HashMap<_, _> = self.hub.batches.iter().map(|b| (&b.batch_id, b)).collect();
        let mut left = HashMap::new();
        let mut right = HashMap::new();
        for b in self
            .bases
            .iter()
            .filter(|b| matches!(b.object_type.as_str(), "event" | "batch"))
        {
            left.insert(base_key(b), b.local_key.clone());
            right.insert(key(&b.object_type, &b.local_key), b.object_key.clone());
        }
        let mut approved = IndexMap::new();
        let mut targets = HashMap::new();
        for g in &groups {
            if let Some(pid) = &g.local_pool_id {
                let cat = need!(g.catalog_pool_id.as_ref());
                let hub = need!(
                    self.hub
                        .pools
                        .iter()
                        .find(|p| Some(&p.pool_id) == g.hub_pool_id.as_ref())
                );
                reject!(hub.view().catalog_pool_id.as_ref() != Some(cat));
                targets.insert(cat, pid);
                if !pools.contains_key(pid) {
                    let mut p = hub.clone();
                    p.pool_id = pid.clone();
                    p.progress = None;
                    p.wish_agent_ids.clear();
                    p.select(vec![]);
                    pools.insert(pid.clone(), pools.len());
                    out["pools"]
                        .as_array_mut()
                        .ok_or_else(storage)?
                        .push(json!(p));
                }
            }
            for r in &g.rows {
                let Some(v) = &r.hub else { continue };
                approved.insert(r.id(), r);
                if r.kind == "baseline" {
                    out["baseline"] = json!(need!(v.count));
                    continue;
                }
                let pid = need!(g.local_pool_id.as_ref());
                let n = need!(pools.get(pid));
                match r.kind.as_str() {
                    "progress" => out["pools"][*n]["progress"] = json!(v.count),
                    "wish" => out["pools"][*n]["wish_agent_ids"] = json!(v.ids),
                    "choice" => {
                        out["pools"][*n]["cumulative_choice_agent_id"] =
                            json!(v.ids.as_ref().and_then(|a| a.first()));
                        out["pools"][*n]["cumulative_choice_agent_ids"] = json!(v.ids)
                    }
                    "batch" => {
                        let from = *need!(remote.get(&r.key));
                        let id = left.get(&r.id()).unwrap_or(&r.key);
                        if let Some(pos) = batches.get(id) {
                            reject!(
                                r.local_key.as_ref() != Some(id)
                                    || out["batches"][*pos]["pool_id"] != *pid
                            );
                            out["batches"][*pos]["total_pull_count"] = json!(from.total_pull_count)
                        } else {
                            reject!(from.deleted_at.is_some());
                            let mut b = from.clone();
                            b.batch_id = id.clone();
                            b.pool_id = pid.clone();
                            out["batches"]
                                .as_array_mut()
                                .ok_or_else(storage)?
                                .push(json!(b))
                        }
                    }
                    "event" | "order" => {}
                    _ => return Ok(None),
                }
            }
        }
        let mut order = local.events.iter().map(|e| e.sort_order).max().unwrap_or(0);
        for e in &self.hub.events {
            let k = key("event", &e.event_id);
            let Some(r) = approved.get(&k) else { continue };
            let id = left.get(&k).unwrap_or(&e.event_id);
            let pid = *need!(
                r.hub
                    .as_ref()
                    .and_then(|v| v.catalog_pool_id.as_ref())
                    .and_then(|cat| targets.get(cat))
            );
            let batch = e
                .batch_id
                .as_ref()
                .map(|b| left.get(&key("batch", b)).unwrap_or(b).clone());
            reject!(e.deleted_at.is_some());
            if let Some(pos) = events.get(id) {
                let x = &mut out["events"][*pos];
                reject!(r.local_key.as_ref() != Some(id) || x["pool_id"] != *pid);
                x["pull_span"] = json!(e.pull_span);
                x["up_status"] = json!(e.up_status);
                x["note"] = json!(e.note);
                x["acquired_date"] = json!(e.acquired_date);
                x["batch_id"] = json!(batch);
                x["agent_snapshot"] = json!(e.agent_snapshot)
            } else {
                order += 1;
                let mut x = e.clone();
                x.event_id = id.clone();
                x.pool_id = pid.clone();
                x.batch_id = batch;
                x.sort_order = order;
                out["events"]
                    .as_array_mut()
                    .ok_or_else(storage)?
                    .push(json!(x))
            }
        }
        let document = digest::string(&out)?;
        size(document.len(), MAX_BYTES)?;
        let next = Backup::read(tree(document.as_bytes())?)?;
        if next.total() != plan.after {
            return Err(invalid("候选总抽与确认计划不符"));
        }
        let facts = Facts::new(&next, d, &right)?;
        let mut bases = vec![];
        for (k, r) in approved {
            let actual = need!(facts.values.get(&k));
            reject!(
                actual
                    .catalog_pool_id
                    .as_ref()
                    .is_some_and(|p| facts.blocked.contains_key(p))
            );
            if Some(actual) != r.hub.as_ref() {
                reject!(k.0 != "order");
                let ids = need!(r.hub.as_ref().and_then(|x| x.ids.as_ref()));
                let shared: HashSet<_> = ids.iter().collect();
                reject!(
                    actual
                        .ids
                        .iter()
                        .flatten()
                        .filter(|i| shared.contains(i))
                        .ne(ids.iter())
                );
                continue;
            }
            bases.push(self.base(&k, &facts.actual[&k], actual)?)
        }
        reject!(bases.is_empty());
        self.phone.verify(&out, &groups)?;
        check_delta(self.bases, &bases)?;
        Ok(Some(Candidate {
            document,
            bases,
            ids,
        }))
    }
}
