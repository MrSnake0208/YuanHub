use super::*;
#[derive(Serialize)]
pub struct Merge {
    pub before: Backup,
    pub after: Backup,
    pub groups: Vec<Group>,
    pub bases: Vec<Base>,
    pub deducted: IndexSet<String>,
}
impl Group {
    pub(super) fn describe(&mut self, up: bool) {
        let selection = self.selection();
        let tail = self.rows.iter().find(|r| r.kind == "progress");
        let order = self.rows.iter().find(|r| r.kind == "order");
        let incoming = order
            .and_then(|r| r.from(up)?.ids.as_deref())
            .unwrap_or_default();
        let previous = order
            .and_then(|r| r.to(up)?.ids.as_deref())
            .unwrap_or_default();
        let src: HashSet<_> = incoming.iter().collect();
        let dest: HashSet<_> = previous.iter().collect();
        let removed: HashSet<_> = self
            .rows
            .iter()
            .filter(|r| r.kind == "event" && r.from(up).and_then(|x| x.deleted) == Some(true))
            .map(|r| &r.key)
            .collect();
        let last = selection == Some("keep_target_last");
        let keep = matches!(selection, Some("same" | "defer"));
        self.result_progress = tail.and_then(|r| r.from(up ^ (keep || last))?.count);
        self.result_order = order.map(|_| {
            if keep {
                return previous.to_vec();
            }
            let retained = previous.iter().filter(|k| !removed.contains(k));
            if last {
                return incoming
                    .iter()
                    .chain(retained.filter(|k| !src.contains(k)))
                    .cloned()
                    .collect();
            }
            let mut it = incoming.iter();
            retained
                .chain(incoming.iter().filter(|k| !dest.contains(k)))
                .map(|k| {
                    if src.contains(k) {
                        it.next().unwrap_or(k)
                    } else {
                        k
                    }
                })
                .cloned()
                .collect()
        });
        let mut actions = IndexSet::new();
        if selection == Some("same") {
            actions.insert("conflict");
        } else {
            for r in &self.rows {
                let Some(f) = r.from(up) else { continue };
                let t = r.to(up);
                if r.kind == "batch"
                    || f.batch_id.is_some()
                    || t.is_some_and(|v| v.batch_id.is_some())
                {
                    actions.insert("batch");
                }
                if r.kind == "event" && f.rarity == Some(4) && t.is_none() {
                    actions.insert("edit");
                }
                if matches!(r.kind.as_str(), "event" | "batch")
                    && let Some(t) = t
                    && f != t
                {
                    if f.deleted != t.deleted {
                        actions.insert(if f.deleted == Some(true) {
                            "delete"
                        } else {
                            "restore"
                        });
                    }
                    if r.kind == "event"
                        && (Fact {
                            deleted: t.deleted,
                            ..f.clone()
                        }) != *t
                    {
                        actions.insert("edit");
                    }
                }
            }
            if tail
                .is_some_and(|r| r.from(up).and_then(|v| v.count) != r.to(up).and_then(|v| v.count))
                && !self.rows.iter().any(|r| {
                    r.kind == "event"
                        && r.from(up).and_then(|v| v.rarity) == Some(5)
                        && r.to(up).is_none()
                })
            {
                actions.insert("progress");
            }
            if last
                || incoming
                    .iter()
                    .filter(|k| dest.contains(k))
                    .ne(previous.iter().filter(|k| src.contains(k)))
                || incoming
                    .iter()
                    .skip_while(|k| dest.contains(k))
                    .any(|k| dest.contains(k))
            {
                actions.insert("order");
            }
            if self.status == "conflict" {
                actions.insert("conflict");
            }
        }
        self.actions = actions.into_iter().map(String::from).collect()
    }
}
fn null<T: ToString>(v: &Option<T>) -> String {
    v.as_ref()
        .map_or_else(|| "null".into(), ToString::to_string)
}
pub(super) fn tombstones(d: &Backup) -> HashMap<Key, String> {
    let mut members = HashMap::<_, Vec<_>>::new();
    for e in &d.events {
        if let Some(id) = &e.batch_id {
            members.entry(id).or_default().push(e)
        }
    }
    let mut deps = HashMap::new();
    let mut out = HashMap::new();
    for b in &d.batches {
        let mut group = members.remove(&b.batch_id).unwrap_or_default();
        group.sort_by_key(|e| e.sort_order);
        let signature = group
            .into_iter()
            .map(|e| {
                format!(
                    "{}/{}/{}/{}",
                    e.event_id,
                    null(&e.pull_span),
                    null(&e.deleted_revision),
                    null(&e.deleted_at)
                )
            })
            .collect::<Vec<_>>()
            .join("|");
        let hash = digest::raw(&format!(
            "{}/{}/{}/{}/{}/{signature}",
            b.batch_id,
            b.pool_id,
            b.total_pull_count,
            null(&b.deleted_revision),
            null(&b.deleted_at)
        ));
        if b.deleted_at.is_some() {
            out.insert(key("batch", &b.batch_id), hash.clone());
        }
        deps.insert(&b.batch_id, hash);
    }
    for e in d.events.iter().filter(|e| e.deleted_at.is_some()) {
        let dep = e
            .batch_id
            .as_ref()
            .and_then(|id| deps.get(id))
            .map_or("null", String::as_str);
        out.insert(
            key("event", &e.event_id),
            digest::raw(&format!(
                "{}/{}/{}/{}/{dep}",
                e.event_id,
                e.pool_id,
                null(&e.deleted_revision),
                null(&e.deleted_at)
            )),
        );
    }
    out
}
pub(super) fn later(a: &str, b: &str) -> Result<String> {
    let parse = |s: &str| s.parse::<DateTime<Utc>>().map_err(|_| storage());
    Ok(if parse(a)? > parse(b)? { a } else { b }.into())
}
pub(super) fn snapshot(d: &Catalog, def: &Definition, p: Option<&Pool>) -> Snapshot {
    let s = def.snapshot(Some(d));
    d.personalize(s.clone(), &s, p.map_or(&[], |p| &p.wish_agent_ids))
}
macro_rules! need {
    ($v:expr) => {
        match $v {
            Some(x) => x,
            None => return Ok(None),
        }
    };
}
macro_rules! reject {
    ($v:expr) => {
        if $v {
            return Ok(None);
        }
    };
}
pub(super) use {need, reject};
impl Context<'_> {
    pub(super) fn merge(
        &self,
        plan: &Plan,
        d: &Catalog,
        deductions: BTreeSet<String>,
    ) -> Result<Option<Merge>> {
        let up = self.phone.upload();
        let (source, target) = if up {
            (&self.phone.doc, self.hub)
        } else {
            (self.hub, &self.phone.doc)
        };
        let groups: Vec<_> = plan
            .groups
            .iter()
            .filter(|g| g.selected())
            .cloned()
            .collect();
        reject!(
            groups.is_empty()
                || groups
                    .iter()
                    .flat_map(|g| &g.actions)
                    .any(|a| !self.enabled.contains(a))
        );
        let existing: HashMap<_, _> = self.bases.iter().map(|b| (base_key(b), b)).collect();
        let mut local = HashMap::new();
        let mut aliases = HashMap::new();
        for b in self
            .bases
            .iter()
            .filter(|b| matches!(b.object_type.as_str(), "event" | "batch"))
        {
            local.insert(base_key(b), b.local_key.clone());
            aliases.insert(key(&b.object_type, &b.local_key), b.object_key.clone());
        }
        let mut approved = IndexSet::new();
        let mut matched = IndexSet::new();
        let markers = tombstones(target);
        let src_events: HashMap<_, _> = source.events.iter().map(|e| (&e.event_id, e)).collect();
        let src_batches: HashMap<_, _> = source.batches.iter().map(|b| (&b.batch_id, b)).collect();
        let mut pools: IndexMap<_, _> = target
            .pools
            .iter()
            .map(|p| (p.pool_id.clone(), p.clone()))
            .collect();
        let mut events: IndexMap<_, _> = target
            .events
            .iter()
            .map(|e| (e.event_id.clone(), e.clone()))
            .collect();
        let mut batches: IndexMap<_, _> = target
            .batches
            .iter()
            .map(|b| (b.batch_id.clone(), b.clone()))
            .collect();
        let mut deducted: IndexSet<_> = if up {
            deductions.into_iter().collect()
        } else {
            self.bases
                .iter()
                .filter(|b| b.object_type == "event" && b.deducted == Some(true))
                .map(|b| b.local_key.clone())
                .collect()
        };
        let mut baseline = target.baseline;
        let mut order = (if up { self.archive.next_event_order } else { 1 }).max(
            target
                .events
                .iter()
                .map(|x| x.sort_order)
                .max()
                .unwrap_or(0)
                + 1,
        );
        let revision = target.archive_revision + 1;
        let mut orders = IndexMap::<String, Vec<String>>::new();
        let mut managed = HashMap::new();
        for g in &groups {
            if g.selection() == Some("same") {
                let left = need!(
                    g.rows
                        .iter()
                        .find(|r| r.kind == "event" && r.local.is_some())
                );
                let right = need!(g.rows.iter().find(|r| r.kind == "event" && r.hub.is_some()));
                reject!(
                    left.candidate_id.as_ref() != Some(&right.key)
                        || right.candidate_id.as_ref() != Some(&left.key)
                        || left.hub.is_some()
                        || right.local.is_some()
                        || need!(left.local.as_ref()).catalog_pool_id
                            != need!(right.hub.as_ref()).catalog_pool_id
                        || need!(left.local.as_ref()).batch_id.is_some()
                        || need!(right.hub.as_ref()).batch_id.is_some()
                );
                let k = right.id();
                let phone = key("event", need!(left.local_key.as_ref()));
                reject!(
                    local.contains_key(&k)
                        || aliases.contains_key(&phone)
                        || existing.contains_key(&k)
                        || existing.contains_key(&phone)
                );
                local.insert(k.clone(), phone.1.clone());
                aliases.insert(phone, k.1.clone());
                matched.insert(k);
                continue;
            }
            reject!(
                g.risks.contains(&"possible_duplicate")
                    && !matches!(g.selection(), Some("keep_both" | "keep_target_last"))
            );
            reject!(
                g.risks.contains(&"unknown_progress")
                    && g.selection() != Some("keep_target_last")
                    && !g
                        .rows
                        .iter()
                        .any(|r| r.kind == "progress" && r.from(up).is_some())
            );
            if g.rows.len() == 1 && g.rows[0].kind == "baseline" {
                reject!(up);
                baseline = need!(g.rows[0].hub.as_ref().and_then(|v| v.count));
                approved.insert(key("baseline", "baseline"));
                continue;
            }
            let resolve = |k: &Key, hub: bool| {
                if hub {
                    k.1.clone()
                } else {
                    local.get(k).unwrap_or(&k.1).clone()
                }
            };
            let pid = need!(if up { &g.hub_pool_id } else { &g.local_pool_id }.as_ref());
            let cat = need!(g.catalog_pool_id.as_ref());
            let def = need!(d.pools.get(cat));
            let from_pool = need!(source.pools.iter().find(|p| Some(&p.pool_id)
                == if up {
                    g.local_pool_id.as_ref()
                } else {
                    g.hub_pool_id.as_ref()
                }));
            let old = pools.get(pid);
            reject!(
                from_pool.view().catalog_pool_id.as_ref() != Some(cat)
                    || def.hidden
                    || !def.enabled
                    || old.is_some_and(|p| p.view().catalog_pool_id.as_ref() != Some(cat))
            );
            let snap = managed
                .entry(pid.clone())
                .or_insert_with(|| snapshot(d, def, old));
            let mut p = old.cloned().unwrap_or_else(|| {
                if up {
                    Pool::new(pid.clone(), snap.clone(), None)
                } else {
                    let mut x = from_pool.clone();
                    x.pool_id = pid.clone();
                    x.progress = None;
                    x.wish_agent_ids.clear();
                    x.select(vec![]);
                    x
                }
            });
            if up && !g.risks.contains(&"both_gold") && p.progress.unwrap_or(0) > 0 {
                let added: HashMap<_, _> = g
                    .rows
                    .iter()
                    .filter(|r| {
                        r.kind == "event"
                            && r.hub.is_none()
                            && r.local.as_ref().is_some_and(|v| v.rarity == Some(5))
                    })
                    .map(|r| (&r.key, r))
                    .collect();
                if !added.is_empty() {
                    let first = need!(
                        g.result_order
                            .iter()
                            .flatten()
                            .find_map(|id| added.get(id)?.local.as_ref())
                    );
                    reject!(
                        first.batch_id.is_none()
                            && first.pull_span.unwrap_or(0) <= p.progress.unwrap_or(0)
                    )
                }
            }
            for r in &g.rows {
                let Some(v) = r.from(up) else { continue };
                let old = r.to(up);
                let k = r.id();
                let id = resolve(&k, up);
                let orig = resolve(&k, !up);
                let base = existing.get(&k);
                if let Some(prev) = old
                    && prev.deleted == Some(true)
                    && v.deleted == Some(false)
                {
                    let marker = need!(markers.get(&key(&r.kind, &id)));
                    let expected = base.and_then(|b| {
                        if up {
                            b.hub_tombstone.as_ref()
                        } else {
                            b.local_tombstone.as_ref()
                        }
                    });
                    let deleted = r.base.as_ref().is_some_and(|v| v.deleted == Some(true));
                    reject!(
                        deleted && (r.base.as_ref() != old || expected != Some(marker))
                            || up
                                && prev.batch_id.is_some()
                                && base
                                    .and_then(|b| b.deducted)
                                    .is_some_and(|v| v != deducted.contains(&id))
                            || !deleted && !matches!(g.selection(), Some("use_local" | "use_hub"))
                            || prev.batch_id != v.batch_id
                    )
                }
                approved.insert(k);
                match r.kind.as_str() {
                    "progress" => p.progress = g.result_progress,
                    "order" => {
                        orders.insert(
                            pid.clone(),
                            need!(g.result_order.as_ref())
                                .iter()
                                .map(|id| resolve(&key("event", id), up))
                                .collect(),
                        );
                    }
                    "wish" if !up => p.wish_agent_ids = v.ids.clone().unwrap_or_default(),
                    "choice" if !up => p.select(v.ids.clone().unwrap_or_default()),
                    "batch" => {
                        let from = *need!(src_batches.get(&orig));
                        let prev = batches.get_mut(&id);
                        reject!(old.is_none() != prev.is_none());
                        if let Some(b) = prev {
                            reject!(b.pool_id != *pid);
                            b.total_pull_count = from.total_pull_count;
                            if let Some(t) = &from.deleted_at {
                                if b.deleted_at.is_none() {
                                    b.deleted_at = Some(later(t, &b.created_at)?);
                                    b.deleted_revision = Some(revision)
                                }
                            } else {
                                b.deleted_at = None;
                                b.deleted_revision = None
                            }
                        } else {
                            reject!(from.deleted_at.is_some());
                            let mut b = from.clone();
                            b.batch_id = id.clone();
                            b.pool_id = pid.clone();
                            if up {
                                b.created_at = epoch();
                                b.import_batch_id = None;
                                b.imported_at = None
                            }
                            batches.insert(id, b);
                        }
                    }
                    "event" => {
                        let from = *need!(src_events.get(&orig));
                        let prev = events.get(&id);
                        reject!(
                            old.is_none() != prev.is_none()
                                || prev.is_some_and(|x| x.pool_id != *pid)
                                || prev.is_none()
                                    && (from.deleted_at.is_some()
                                        || up && p.snapshot.catalog_pool_id.is_none())
                        );
                        let aid = need!(v.agent_id.as_ref());
                        let agent = if !up {
                            from.agent_snapshot.clone()
                        } else {
                            let slot = snap.up_agents.iter().find(|x| x.id == *aid);
                            let op = d.agents.get(aid);
                            reject!(
                                slot.is_some_and(|x| !x.active)
                                    || slot.is_none() && op.map(|x| x.rarity) != v.rarity
                            );
                            Agent {
                                agent_id: aid.clone(),
                                name: need!(slot.map(|x| &x.name).or_else(|| op.map(|x| &x.name)))
                                    .clone(),
                                temporary: false,
                                catalog_revision: snap.catalog_revision.clone(),
                                rarity: need!(v.rarity),
                            }
                        };
                        let mut e = if let Some(x) = prev {
                            x.clone()
                        } else {
                            let mut x = from.clone();
                            x.event_id = id.clone();
                            x.pool_id = pid.clone();
                            x.sort_order = order;
                            order = order.checked_add(1).ok_or_else(stale)?;
                            if up {
                                x.pool_snapshot = snap.clone();
                                x.source = "yuanassist".into();
                                x.created_at = epoch();
                                x.updated_at = epoch();
                                x.import_batch_id = None;
                                x.imported_at = None
                            }
                            x
                        };
                        if prev.is_none_or(|x| {
                            x.agent_snapshot.agent_id != *aid
                                || x.agent_snapshot.rarity != agent.rarity
                        }) {
                            e.agent_snapshot = agent
                        }
                        e.pull_span = from.pull_span;
                        e.up_status.clone_from(&from.up_status);
                        e.acquired_date.clone_from(&from.acquired_date);
                        e.note.clone_from(&from.note);
                        e.batch_id = v.batch_id.as_ref().map(|b| resolve(&key("batch", b), up));
                        if let Some(t) = &from.deleted_at {
                            if e.deleted_at.is_none() {
                                e.deleted_at = Some(later(t, &e.updated_at)?);
                                e.deleted_revision = Some(revision)
                            }
                        } else {
                            e.deleted_at = None;
                            e.deleted_revision = None
                        }
                        e.updated_at =
                            later(&e.updated_at, e.deleted_at.as_deref().unwrap_or(&epoch()))?;
                        events.insert(id, e);
                    }
                    _ => return Ok(None),
                }
            }
            pools.insert(pid.clone(), p);
        }
        reject!(!self.validate_batches(
            target,
            &batches,
            &events,
            &mut deducted,
            &existing,
            &aliases
        )?);
        let mut live = HashMap::<_, Vec<_>>::new();
        for e in events.values().filter(|x| x.deleted_at.is_none()) {
            live.entry(e.pool_id.clone())
                .or_default()
                .push((e.event_id.clone(), e.sort_order))
        }
        for (pid, ids) in orders {
            let members = live.remove(&pid).unwrap_or_default();
            let keys: HashSet<_> = ids.iter().collect();
            if ids.len() > 20000 || keys.len() != ids.len() {
                return Err(invalid("重排ID不能重复，最多20000条"));
            }
            if members.len() != ids.len() || members.iter().any(|(k, _)| !keys.contains(k)) {
                return Err(conflict("排序需要当前卡池完整有效记录，请刷新后重试"));
            }
            let mut slots: Vec<_> = members.into_iter().map(|x| x.1).collect();
            slots.sort_unstable();
            for (id, n) in ids.iter().zip(slots) {
                events[id].sort_order = n
            }
        }
        let after = Backup {
            archive_revision: if !approved.is_empty() || !up {
                revision
            } else {
                target.archive_revision
            },
            baseline,
            pools: pools.into_values().collect(),
            events: events.into_values().collect(),
            batches: batches.into_values().collect(),
            ..target.clone()
        };
        after.validate()?;
        size(digest::byte_size(&after)?, MAX_BYTES)?;
        if after.total() != plan.after {
            return Err(invalid("合并总抽与选中组不符"));
        }
        let (phone, web) = if up {
            (&self.phone.doc, &after)
        } else {
            (&after, self.hub)
        };
        let l = Facts::new(phone, d, &aliases)?;
        let h = Facts::new(web, d, &HashMap::new())?;
        let lm = tombstones(phone);
        let hm = tombstones(web);
        let mut delta = vec![];
        for k in approved.union(&matched) {
            let left = need!(l.values.get(k));
            let right = need!(h.values.get(k));
            reject!(
                left.catalog_pool_id
                    .as_ref()
                    .is_some_and(|p| l.blocked.contains_key(p))
                    || right
                        .catalog_pool_id
                        .as_ref()
                        .is_some_and(|p| h.blocked.contains_key(p))
            );
            if left != right && !matched.contains(k) {
                if k.0 == "order"
                    || k.0 == "progress"
                        && groups.iter().any(|g| {
                            g.catalog_pool_id.as_ref() == Some(&k.1)
                                && g.selection() == Some("keep_target_last")
                        })
                {
                    continue;
                }
                return Ok(None);
            }
            let actual = &l.actual[k];
            let mut b = self.base(k, actual, left)?;
            b.alias_only = left != right;
            b.local_tombstone = lm.get(&key(&k.0, actual)).cloned();
            b.hub_tombstone = hm.get(k).cloned();
            b.deducted = (k.0 == "event" && left.deleted == Some(true))
                .then(|| deducted.contains(if up { &k.1 } else { actual }));
            delta.push(b)
        }
        reject!(delta.is_empty());
        check_delta(self.bases, &delta)?;
        Ok(Some(Merge {
            before: target.clone(),
            after,
            groups,
            bases: delta,
            deducted,
        }))
    }

    pub(super) fn base(&self, k: &Key, actual: &str, f: &Fact) -> Result<Base> {
        let pair = &self.pair.pair_id;
        Ok(Base {
            id: sync_id(&[pair, &k.0, &k.1]),
            pair_id: pair.clone(),
            object_type: k.0.clone(),
            object_key: k.1.clone(),
            local_key: actual.into(),
            common_json: digest::string(f)?,
            alias_only: false,
            local_tombstone: None,
            hub_tombstone: None,
            deducted: None,
        })
    }
    fn validate_batches(
        &self,
        target: &Backup,
        batches: &IndexMap<String, Batch>,
        events: &IndexMap<String, Event>,
        deducted: &mut IndexSet<String>,
        bases: &HashMap<Key, &Base>,
        aliases: &HashMap<Key, String>,
    ) -> Result<bool> {
        let old: HashMap<_, _> = target.batches.iter().map(|b| (&b.batch_id, b)).collect();
        let mut changes = HashMap::new();
        for e in &target.events {
            let Some(id) = &e.batch_id else { continue };
            let next = &events[&e.event_id];
            let b = old[id];
            let a = &batches[id];
            if b.deleted_at.is_none() && a.deleted_at.is_some() {
                if e.deleted_at.is_none() {
                    if next.deleted_at.is_none()
                        || next.batch_id.as_ref() != Some(id)
                        || next.deleted_revision != a.deleted_revision
                    {
                        return Ok(false);
                    }
                    deducted.shift_remove(&e.event_id);
                }
                continue;
            }
            if b.deleted_at.is_some() && a.deleted_at.is_none() {
                if e.deleted_revision == b.deleted_revision {
                    if next.deleted_at.is_some()
                        || next.batch_id.as_ref() != Some(id)
                        || deducted.contains(&e.event_id)
                    {
                        return Ok(false);
                    }
                } else if next.deleted_at.is_none() {
                    return Ok(false);
                }
                continue;
            }
            if e.deleted_at.is_some() == next.deleted_at.is_some() {
                continue;
            }
            if b.deleted_at.is_some()
                || next.batch_id.as_ref() != Some(id)
                || e.pull_span != next.pull_span
            {
                return Ok(false);
            }
            let k = key("event", &e.event_id);
            let add = if self.phone.upload() {
                deducted.contains(&e.event_id)
            } else {
                bases
                    .get(&key("event", aliases.get(&k).unwrap_or(&e.event_id)))
                    .and_then(|b| b.deducted)
                    .unwrap_or(true)
            };
            let n = e.pull_span.unwrap_or(0);
            let delta = if e.deleted_at.is_some() {
                deducted.shift_remove(&e.event_id);
                if add { n } else { 0 }
            } else {
                if e.pull_span.is_some() {
                    deducted.insert(e.event_id.clone());
                }
                -n
            };
            *changes.entry(id).or_insert(0i64) += delta;
        }
        for (id, delta) in changes {
            if batches[id].total_pull_count
                != mutation::count(old[id].total_pull_count + delta, "批次剩余", false)?
            {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
impl Phone {
    pub(super) fn overlay(&self, m: &Merge) -> Result<Candidate> {
        let mut out = tree(self.raw().as_bytes())?;
        let before = json!(m.before);
        let after = json!(m.after);
        out["archive_revision"] = after["archive_revision"].clone();
        if before["baseline"] != after["baseline"] {
            out["baseline"] = after["baseline"].clone()
        }
        for name in ["pools", "events", "batches"] {
            let rows = out[name].as_array_mut().ok_or_else(storage)?;
            for (i, v) in after[name]
                .as_array()
                .ok_or_else(storage)?
                .iter()
                .enumerate()
            {
                if i >= rows.len() {
                    rows.push(v.clone());
                    continue;
                }
                for (k, x) in v.as_object().ok_or_else(storage)? {
                    if before[name][i][k] != *x {
                        rows[i][k] = x.clone()
                    }
                }
            }
        }
        let document = digest::string(&out)?;
        size(document.len(), MAX_BYTES)?;
        let decoded = tree(document.as_bytes())?;
        let typed = Backup::read(decoded.clone())?;
        if json!(typed) != after {
            return Err(invalid("候选档与确认的变更不符"));
        }
        self.verify(&decoded, &m.groups)?;
        Ok(Candidate {
            document,
            bases: m.bases.clone(),
            ids: m.groups.iter().map(|g| g.group_id.clone()).collect(),
        })
    }
    pub(super) fn verify(&self, out: &Value, groups: &[Group]) -> Result<()> {
        let bad = || invalid("候选档改动超出玩家选择");
        let original = tree(self.raw().as_bytes())?;
        let mut allowed = HashSet::new();
        let mut order = HashSet::new();
        let mut pools = HashMap::<_, HashSet<_>>::new();
        for g in groups {
            if let Some(p) = g.local_pool_id.as_deref() {
                let fields = pools.entry(p).or_default();
                if g.result_order.is_some() && g.selection() != Some("same") {
                    order.insert(p);
                }
                for r in g.rows.iter().filter(|r| r.hub.is_some()) {
                    match r.kind.as_str() {
                        "progress" => {
                            fields.insert("progress");
                        }
                        "wish" => {
                            fields.insert("wish_agent_ids");
                        }
                        "choice" => fields
                            .extend(["cumulative_choice_agent_id", "cumulative_choice_agent_ids"]),
                        _ => {}
                    }
                }
            }
            for r in g.rows.iter().filter(|r| r.hub.is_some()) {
                allowed.insert((r.kind.as_str(), r.local_key.as_deref().unwrap_or(&r.key)));
            }
        }
        for (k, v) in original.as_object().ok_or_else(bad)? {
            if !matches!(
                k.as_str(),
                "archive_revision" | "events" | "batches" | "pools"
            ) && !(k == "baseline" && allowed.contains(&("baseline", "baseline")))
                && out[k] != *v
            {
                return Err(bad());
            }
        }
        for (kind, array) in [("event", "events"), ("batch", "batches"), ("pool", "pools")] {
            let field = format!("{kind}_id");
            let prev = original[array].as_array().ok_or_else(bad)?;
            let rows = out[array].as_array().ok_or_else(bad)?;
            if rows.len() < prev.len() {
                return Err(bad());
            }
            for (i, row) in rows.iter().enumerate() {
                let id = s(&row[&field]);
                let permitted = allowed.contains(&(kind, id));
                let Some(old) = prev.get(i) else {
                    if kind == "pool" {
                        let fields = pools.get(id).ok_or_else(bad)?;
                        if !fields.contains("progress") && !row["progress"].is_null()
                            || ["wish_agent_ids", "cumulative_choice_agent_ids"]
                                .iter()
                                .any(|k| {
                                    !fields.contains(k)
                                        && row[*k].as_array().is_some_and(|a| !a.is_empty())
                                })
                        {
                            return Err(bad());
                        }
                    } else if !permitted {
                        return Err(bad());
                    }
                    continue;
                };
                if row[&field] != old[&field] {
                    return Err(bad());
                }
                for k in old
                    .as_object()
                    .ok_or_else(bad)?
                    .keys()
                    .chain(row.as_object().ok_or_else(bad)?.keys())
                {
                    if old.get(k) == row.get(k) {
                        continue;
                    }
                    let editable = match kind {
                        "pool" => pools.get(id).is_some_and(|f| f.contains(k.as_str())),
                        "event" if k == "sort_order" => order.contains(s(&old["pool_id"])),
                        _ => {
                            permitted
                                && (matches!(k.as_str(), "deleted_at" | "deleted_revision")
                                    || if kind == "batch" {
                                        k == "total_pull_count"
                                    } else {
                                        matches!(
                                            k.as_str(),
                                            "pull_span"
                                                | "up_status"
                                                | "note"
                                                | "acquired_date"
                                                | "batch_id"
                                                | "agent_snapshot"
                                                | "updated_at"
                                        )
                                    })
                        }
                    };
                    if !editable {
                        return Err(bad());
                    }
                }
            }
        }
        Ok(())
    }
}
