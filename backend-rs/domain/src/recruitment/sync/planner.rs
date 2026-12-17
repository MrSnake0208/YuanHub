use super::*;
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(super) struct Fact {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog_pool_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rarity: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pull_span: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub up_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acquired_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batch_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_gold_id: Option<String>,
}
impl Fact {
    pub fn pulls(&self) -> i64 {
        if self.deleted == Some(true) || self.batch_id.is_some() {
            0
        } else {
            self.count.or(self.pull_span).unwrap_or(0)
        }
    }
    fn signature(&self) -> (Option<String>, Option<String>, Option<i64>) {
        (
            self.catalog_pool_id.clone(),
            self.agent_id.clone(),
            self.pull_span,
        )
    }
}
#[derive(Default)]
pub(super) struct Facts {
    pub values: IndexMap<Key, Fact>,
    pub pools: HashMap<String, String>,
    pub blocked: HashMap<String, &'static str>,
    pub names: HashMap<String, String>,
    pub agents: HashMap<String, String>,
    pub actual: HashMap<Key, String>,
    counted: HashSet<String>,
}
impl Facts {
    fn add(&mut self, t: &str, id: &str, actual: &str, f: Fact) -> Result<()> {
        let k = key(t, id);
        if matches!(t, "event" | "batch") && f.pulls() > 0 {
            self.counted.extend(f.catalog_pool_id.iter().cloned())
        }
        self.actual.insert(k.clone(), actual.into());
        if self.values.insert(k, f).is_some() {
            return Err(err(409, "sync_alias_conflict", "跨端标识重复，需重新核对"));
        }
        Ok(())
    }
    pub fn simple(doc: &Backup) -> Result<Self> {
        Self::new(doc, &Catalog::new(vec![], vec![]), &HashMap::new())
    }
    pub fn new(doc: &Backup, d: &Catalog, aliases: &HashMap<Key, String>) -> Result<Self> {
        let resolve = |t: &str, id: &str| {
            aliases
                .get(&key(t, id))
                .cloned()
                .unwrap_or_else(|| id.to_owned())
        };
        let mut out = Self::default();
        out.add(
            "baseline",
            "baseline",
            "baseline",
            Fact {
                count: Some(doc.baseline),
                ..Default::default()
            },
        )?;
        let mut rows: Vec<_> = doc.events.iter().collect();
        rows.sort_by_key(|e| e.sort_order);
        let mut events = IndexMap::<_, Vec<_>>::new();
        for e in rows {
            events.entry(&e.pool_id).or_default().push(e)
        }
        let mut grouped = IndexMap::<_, Vec<_>>::new();
        for p in &doc.pools {
            grouped
                .entry(&p.view().catalog_pool_id)
                .or_default()
                .push(p)
        }
        let mut pools = HashMap::new();
        for (catalog, matching) in grouped {
            for p in &matching {
                let id = catalog
                    .clone()
                    .unwrap_or_else(|| format!("?:{}", p.pool_id));
                let def = d.pools.get(&id);
                let problem = match def {
                    None => Some("pool_unmapped"),
                    Some(x) if catalog.is_none() || x.game != doc.game => Some("pool_unmapped"),
                    _ if matching.len() > 1 => Some("pool_ambiguous"),
                    Some(x) if x.hidden || !x.enabled => Some("pool_disabled"),
                    Some(x) if !p.wish_agent_ids.is_empty() && !x.allow_custom_up => {
                        Some("wish_unavailable")
                    }
                    Some(x) if !p.choices().is_empty() && !x.allow_cumulative_choice => {
                        Some("choice_unavailable")
                    }
                    _ if p
                        .wish_agent_ids
                        .iter()
                        .chain(&p.choices())
                        .any(|k| !d.agents.get(k).is_some_and(|a| a.rarity == 5)) =>
                    {
                        Some("agent_unmapped")
                    }
                    _ => None,
                };
                if let Some(problem) = problem {
                    out.blocked.insert(id.clone(), problem);
                }
                out.names.insert(
                    id.clone(),
                    def.map_or(&p.snapshot.name, |x| &x.name).clone(),
                );
                out.pools.insert(id.clone(), p.pool_id.clone());
                if matching.len() == 1 {
                    let mut order = vec![];
                    let mut last = None;
                    for e in events
                        .get(&p.pool_id)
                        .into_iter()
                        .flatten()
                        .filter(|e| e.deleted_at.is_none())
                    {
                        let k = resolve("event", &e.event_id);
                        if e.agent_snapshot.rarity == 5 {
                            last = Some(k.clone())
                        }
                        order.push(k)
                    }
                    let f = Fact {
                        catalog_pool_id: Some(id.clone()),
                        ..Default::default()
                    };
                    out.add(
                        "progress",
                        &id,
                        &id,
                        Fact {
                            count: p.progress,
                            last_gold_id: last,
                            ..f.clone()
                        },
                    )?;
                    for (t, ids) in [
                        ("order", order),
                        ("wish", p.wish_agent_ids.clone()),
                        ("choice", p.choices()),
                    ] {
                        out.add(
                            t,
                            &id,
                            &id,
                            Fact {
                                ids: Some(ids),
                                ..f.clone()
                            },
                        )?
                    }
                }
                pools.insert(&p.pool_id, (id, *p));
            }
        }
        for b in &doc.batches {
            let (id, _) = pools.get(&b.pool_id).ok_or_else(storage)?;
            out.add(
                "batch",
                &resolve("batch", &b.batch_id),
                &b.batch_id,
                Fact {
                    catalog_pool_id: Some(id.clone()),
                    count: Some(b.total_pull_count),
                    deleted: Some(b.deleted_at.is_some()),
                    ..Default::default()
                },
            )?
        }
        for e in events.into_values().flatten() {
            let (id, p) = pools.get(&e.pool_id).ok_or_else(storage)?;
            let a = &e.agent_snapshot;
            let k = resolve("event", &e.event_id);
            out.agents.insert(k.clone(), a.name.clone());
            let slot = d
                .pools
                .get(id)
                .and_then(|x| x.up_agents.iter().find(|x| x.id == a.agent_id));
            let rarity = if slot.is_some_and(|s| s.operator_id.is_none()) {
                Some(5)
            } else {
                d.agents
                    .get(
                        slot.and_then(|s| s.operator_id.as_ref())
                            .unwrap_or(&a.agent_id),
                    )
                    .map(|x| x.rarity)
            };
            let reason = if e.pool_snapshot.catalog_pool_id != p.snapshot.catalog_pool_id {
                Some("event_pool_mismatch")
            } else if slot.is_some_and(|s| !s.active) {
                Some("slot_retired")
            } else if a.temporary || rarity != Some(a.rarity) {
                Some("agent_unmapped")
            } else {
                None
            };
            if let Some(r) = reason {
                out.blocked.insert(id.clone(), r);
            }
            out.add(
                "event",
                &k,
                &e.event_id,
                Fact {
                    catalog_pool_id: Some(id.clone()),
                    agent_id: Some(a.agent_id.clone()),
                    rarity: Some(a.rarity),
                    pull_span: e.pull_span,
                    up_status: Some(e.up_status.clone()),
                    acquired_date: e.acquired_date.clone(),
                    note: e.note.clone(),
                    batch_id: e.batch_id.as_ref().map(|b| resolve("batch", b)),
                    deleted: Some(e.deleted_at.is_some()),
                    ..Default::default()
                },
            )?
        }
        Ok(out)
    }
}
#[derive(Default, Clone, Debug, Serialize)]
pub(super) struct Row {
    #[serde(rename = "type")]
    pub kind: String,
    pub key: String,
    pub local_key: Option<String>,
    pub status: &'static str,
    pub base: Option<Fact>,
    pub local: Option<Fact>,
    pub hub: Option<Fact>,
    pub candidate_id: Option<String>,
    pub local_agent_name: Option<String>,
    pub hub_agent_name: Option<String>,
}
impl Row {
    pub fn id(&self) -> Key {
        key(&self.kind, &self.key)
    }
    pub fn from(&self, up: bool) -> Option<&Fact> {
        if up {
            self.local.as_ref()
        } else {
            self.hub.as_ref()
        }
    }
    pub fn to(&self, up: bool) -> Option<&Fact> {
        self.from(!up)
    }
    fn delta(&self, up: bool) -> i64 {
        self.from(up)
            .map_or(0, |f| f.pulls() - self.to(up).map_or(0, Fact::pulls))
    }
    fn structural(&self) -> bool {
        match self.kind.as_str() {
            "event" => self
                .local
                .as_ref()
                .zip(self.hub.as_ref())
                .is_none_or(|(l, h)| {
                    l.deleted != h.deleted
                        || l.batch_id.is_some()
                        || h.batch_id.is_some()
                        || l.pull_span != h.pull_span
                        || l.rarity != h.rarity
                }),
            "batch" | "order" | "progress" => true,
            _ => false,
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Choice {
    option_id: String,
    action: &'static str,
    direction: Option<String>,
}
#[derive(Default, Clone, Debug, Serialize)]
pub struct Group {
    pub group_id: String,
    pub catalog_pool_id: Option<String>,
    pub pool_name: Option<String>,
    pub local_pool_id: Option<String>,
    pub hub_pool_id: Option<String>,
    pub status: &'static str,
    pub risks: Vec<&'static str>,
    pub(super) rows: Vec<Row>,
    pub(super) options: Vec<Choice>,
    pub selected_id: Option<String>,
    pub delta: Option<i64>,
    pub actions: Vec<String>,
    pub result_order: Option<Vec<String>>,
    pub result_progress: Option<i64>,
}
impl Group {
    pub fn selection(&self) -> Option<&'static str> {
        self.options
            .iter()
            .find(|x| Some(&x.option_id) == self.selected_id.as_ref())
            .map(|x| x.action)
    }
    pub fn selected(&self) -> bool {
        !matches!(self.selection(), None | Some("defer"))
    }
}
#[derive(Debug, Serialize)]
pub struct Plan {
    pub before: i64,
    pub after: i64,
    pub local_total: i64,
    pub hub_total: i64,
    pub pending_counts: IndexMap<String, i32>,
    pub groups: Vec<Group>,
    pub normalized_document: Option<Backup>,
    pub legacy_hints: Vec<digest::LegacyHint>,
}
impl Plan {
    pub fn pending(&self, ids: &[String]) -> IndexMap<String, i32> {
        let applied: HashSet<_> = ids.iter().collect();
        let mut counts = IndexMap::new();
        for g in &self.groups {
            if !applied.contains(&g.group_id) {
                *counts.entry(g.status.to_owned()).or_default() += 1
            }
        }
        counts
    }
}
fn duplicates(
    archive: &str,
    local: &Facts,
    hub: &Facts,
    common: &HashMap<Key, Fact>,
) -> HashMap<Key, String> {
    let mut facts = HashMap::new();
    let mut indices = HashMap::new();
    let mut result = HashMap::new();
    for (k, v) in &hub.values {
        if k.0 == "event"
            && v.deleted == Some(false)
            && !local.values.contains_key(k)
            && !common.contains_key(k)
        {
            facts.entry(v.signature()).or_insert(&k.1);
        }
    }
    for (k, v) in &local.values {
        if k.0 != "event"
            || v.deleted != Some(false)
            || hub.values.contains_key(k)
            || common.contains_key(k)
        {
            continue;
        }
        let sig = v.signature();
        let n = indices.entry(sig.clone()).or_insert(0usize);
        *n += 1;
        let pool = sync_id(&[archive, sig.0.as_deref().unwrap_or_default()]);
        let old = sync_id(&[
            &pool,
            sig.1.as_deref().unwrap_or_default(),
            &sig.2.map_or_else(|| "null".into(), |n| n.to_string()),
            &n.to_string(),
        ]);
        let h = key("event", &old);
        let other = if !common.contains_key(&h)
            && !local.values.contains_key(&h)
            && hub
                .values
                .get(&h)
                .is_some_and(|x| x.deleted == Some(false) && x.catalog_pool_id == v.catalog_pool_id)
        {
            &old
        } else if let Some(x) = facts.get(&sig) {
            *x
        } else {
            continue;
        };
        result.insert(k.clone(), other.clone());
        result.insert(key("event", other), k.1.clone());
    }
    result
}
impl Context<'_> {
    pub(super) fn plan(&self, d: &Catalog) -> Result<Plan> {
        let i = &self.phone.input;
        let up = self.phone.upload();
        let local_total = self.phone.doc.total();
        let hub_total = self.hub.total();
        let before = if up { hub_total } else { local_total };
        let mut plan = Plan {
            before,
            after: before,
            local_total,
            hub_total,
            pending_counts: Default::default(),
            groups: vec![],
            normalized_document: None,
            legacy_hints: vec![],
        };
        if i.direction.as_deref() == Some("normalize") {
            let option_id = sync_id(&[&i.local_digest, "normalize"]);
            if i.selection_ids.iter().any(|id| id != &option_id) {
                return Err(invalid("未知转换选项"));
            }
            plan.groups.push(Group {
                group_id: sync_id(&[&i.local_digest, "conversion"]),
                status: "normalize",
                options: vec![Choice {
                    option_id,
                    action: "normalize",
                    direction: i.direction.clone(),
                }],
                selected_id: i.selection_ids.first().cloned(),
                delta: Some(0),
                ..Default::default()
            });
            plan.normalized_document = Some(self.phone.doc.clone());
            plan.legacy_hints = self.phone.hints.clone();
            plan.pending_counts = plan.pending(&[]);
            return Ok(plan);
        }
        let mut aliases = HashMap::new();
        let mut common = HashMap::new();
        let mut mapped = HashSet::new();
        for b in self.bases {
            if matches!(b.object_type.as_str(), "event" | "batch")
                && aliases
                    .insert(key(&b.object_type, &b.local_key), b.object_key.clone())
                    .is_some()
            {
                return Err(err(
                    409,
                    "sync_alias_conflict",
                    "一个本机标识不能对应多条网页记录",
                ));
            }
            mapped.insert(base_key(b));
            if !b.alias_only {
                common.insert(
                    base_key(b),
                    serde_json::from_str::<Fact>(&b.common_json).map_err(|_| storage())?,
                );
            }
        }
        let local = Facts::new(&self.phone.doc, d, &aliases)?;
        let hub = Facts::new(self.hub, d, &HashMap::new())?;
        let mut blocked = local.blocked.clone();
        blocked.extend(hub.blocked.clone());
        let candidates = duplicates(&i.local_archive_id, &local, &hub, &common);
        let mut groups = IndexMap::<_, Vec<Row>>::new();
        let mut tails = HashMap::new();
        let keys: BTreeSet<_> = local
            .values
            .keys()
            .chain(hub.values.keys())
            .chain(common.keys())
            .collect();
        for k in keys {
            let l = local.values.get(k);
            let h = hub.values.get(k);
            let b = common.get(k);
            let ids: IndexSet<_> = [l, h, b]
                .into_iter()
                .flatten()
                .filter_map(|x| x.catalog_pool_id.clone())
                .collect();
            if ids.len() > 1 {
                for id in &ids {
                    blocked.insert(id.clone(), "identity_pool_mismatch");
                }
            }
            let pool = ids.first().cloned();
            let candidate = candidates.get(k);
            let status = if candidate.is_some() {
                "possible_duplicate"
            } else if l == h && l.is_some() {
                "equal"
            } else if (mapped.contains(k) || aliases.contains_key(k))
                && (l.is_none() || h.is_none())
            {
                "missing"
            } else if l.is_none() && h.and_then(|x| x.deleted) == Some(true)
                || h.is_none() && l.and_then(|x| x.deleted) == Some(true)
            {
                "unshared_tombstone"
            } else if l.is_none() {
                "hub_only"
            } else if h.is_none() {
                "local_only"
            } else if b == h {
                "local_changed"
            } else if b == l {
                "hub_changed"
            } else if l.and_then(|x| x.deleted) != h.and_then(|x| x.deleted) {
                "delete_conflict"
            } else {
                "conflict"
            };
            let row = Row {
                kind: k.0.clone(),
                key: k.1.clone(),
                local_key: local.actual.get(k).cloned(),
                status,
                base: b.cloned(),
                local: l.cloned(),
                hub: h.cloned(),
                candidate_id: candidate.cloned(),
                local_agent_name: local.agents.get(&k.1).filter(|_| k.0 == "event").cloned(),
                hub_agent_name: hub.agents.get(&k.1).filter(|_| k.0 == "event").cloned(),
            };
            if status == "equal" {
                if k.0 == "progress" && pool.is_some() {
                    tails.insert(pool, row);
                }
                continue;
            }
            if b.is_none()
                && !pool.as_ref().is_some_and(|p| blocked.contains_key(p))
                && (l.is_none() || h.is_none())
                && (matches!(k.0.as_str(), "order" | "wish" | "choice")
                    && l.or(h)
                        .and_then(|v| v.ids.as_ref())
                        .is_none_or(Vec::is_empty)
                    || k.0 == "progress"
                        && l.or(h)
                            .is_none_or(|v| v.count.is_none() && v.last_gold_id.is_none()))
            {
                continue;
            }
            let dep = if row.structural() && status != "unshared_tombstone" {
                "history".to_owned()
            } else {
                format!("{}:{}", k.0, k.1)
            };
            groups.entry((pool, dep)).or_default().push(row);
        }
        let mut selected: HashSet<_> = i.selection_ids.iter().cloned().collect();
        for ((pool, dep), mut rows) in groups {
            if dep == "history"
                && rows.iter().any(|r| {
                    r.kind == "event"
                        && [&r.local, &r.hub]
                            .into_iter()
                            .flatten()
                            .any(|x| x.rarity == Some(5))
                })
                && let Some(t) = tails.remove(&pool)
            {
                rows.push(t)
            }
            let id = sync_id(&[
                &self.pair.pair_id,
                pool.as_deref().unwrap_or_default(),
                &dep,
            ]);
            let problem = pool.as_ref().and_then(|id| blocked.get(id)).copied();
            let mut group = Group {
                group_id: id,
                catalog_pool_id: pool.clone().filter(|id| !id.starts_with("?:")),
                pool_name: pool
                    .as_ref()
                    .and_then(|p| local.names.get(p).or(hub.names.get(p)))
                    .cloned(),
                rows,
                ..Default::default()
            };
            if let Some(p) = &pool {
                let allocate = |side: &str| sync_id(&[&self.pair.pair_id, side, p]);
                group.local_pool_id = local
                    .pools
                    .get(p)
                    .cloned()
                    .or_else(|| (!up && problem.is_none()).then(|| allocate("local")));
                group.hub_pool_id = hub
                    .pools
                    .get(p)
                    .cloned()
                    .or_else(|| (up && problem.is_none()).then(|| allocate("hub")));
            }
            let target = if up { &hub } else { &local };
            let counted = target.values[&key("baseline", "baseline")].count != Some(0)
                || pool.as_ref().is_some_and(|p| target.counted.contains(p));
            group.classify(
                up,
                !self.enabled.is_empty(),
                problem,
                counted,
                &mut selected,
            )?;
            if group.selected() {
                plan.after += group.delta.unwrap_or(0)
            }
            plan.groups.push(group)
        }
        if !selected.is_empty() {
            return Err(invalid("选项不属于本计划或方向不匹配"));
        }
        if plan.after < 0 {
            return Err(invalid("计划总抽数不正确"));
        }
        plan.pending_counts = plan.pending(&[]);
        Ok(plan)
    }
}
impl Group {
    fn classify(
        &mut self,
        up: bool,
        extended: bool,
        blocked: Option<&'static str>,
        counted: bool,
        selected: &mut HashSet<String>,
    ) -> Result<()> {
        let rows = &self.rows;
        let mut risks = IndexSet::new();
        risks.extend(blocked);
        let local = rows
            .iter()
            .any(|r| matches!(r.status, "local_only" | "local_changed"));
        let hub = rows
            .iter()
            .any(|r| matches!(r.status, "hub_only" | "hub_changed"));
        let both = [true, false].into_iter().all(|side| {
            rows.iter().any(|r| {
                r.kind == "event"
                    && r.to(side).is_none()
                    && r.from(side)
                        .is_some_and(|x| x.rarity == Some(5) && x.deleted == Some(false))
            })
        });
        if both {
            risks.insert("both_gold");
        }
        for r in rows {
            if matches!(
                r.status,
                "missing" | "delete_conflict" | "possible_duplicate" | "unshared_tombstone"
            ) {
                risks.insert(r.status);
            }
        }
        if rows.iter().any(|r| {
            r.kind == "progress"
                && r.from(up).and_then(|x| x.count).is_none()
                && r.to(up).and_then(|x| x.count).is_some()
        }) {
            risks.insert("unknown_progress");
        }
        if rows.iter().any(|r| {
            r.kind == "event"
                && r.from(up)
                    .is_some_and(|x| x.rarity == Some(5) && x.pull_span.is_none())
        }) {
            risks.insert("unknown_span");
        }
        let deletes = |r: &Row, dir| {
            r.from(dir).and_then(|x| x.deleted) == Some(true)
                && r.to(dir).and_then(|x| x.deleted) == Some(false)
        };
        if rows.iter().any(|r| deletes(r, up)) {
            risks.insert("delete");
        }
        if rows.iter().any(|r| deletes(r, !up)) {
            risks.insert("restore");
        }
        if rows
            .iter()
            .any(|r| matches!(r.kind.as_str(), "event" | "batch") && r.delta(up) > 0)
            && (counted
                || rows.iter().any(|r| r.kind == "batch")
                    && rows.iter().any(|r| {
                        r.kind == "event" && r.from(up).and_then(|x| x.batch_id.as_ref()).is_none()
                    }))
        {
            risks.insert("count_overlap");
        }
        let reverse = extended
            && rows.iter().any(|r| {
                deletes(r, !up) && r.status == if up { "hub_changed" } else { "local_changed" }
            });
        let duplicate = risks.contains("possible_duplicate");
        self.status = if blocked.is_some() || risks.contains("missing") {
            "blocked"
        } else if rows.iter().all(|r| r.status == "unshared_tombstone") {
            "retained"
        } else if duplicate
            || local && hub
            || both
            || reverse
            || rows
                .iter()
                .any(|r| matches!(r.status, "conflict" | "delete_conflict"))
        {
            "conflict"
        } else if if up { local } else { hub } {
            "proposed"
        } else {
            "pending"
        };
        self.risks = risks.into_iter().collect();
        let dir = if up { "upload" } else { "download" };
        let mut add = |action: &'static str, direction: Option<&str>| {
            self.options.push(Choice {
                option_id: sync_id(&[&self.group_id, action]),
                action,
                direction: direction.map(str::to_owned),
            })
        };
        if self.status == "proposed" {
            add("apply", Some(dir))
        }
        if self.status == "conflict" {
            add("use_local", Some("upload"));
            add("use_hub", Some("download"));
            if duplicate || extended && both {
                if !rows.iter().any(|r| r.kind == "batch")
                    && rows.iter().filter(|r| r.kind == "event").count() == 2
                    && rows.iter().filter(|r| r.candidate_id.is_some()).count() == 2
                    && rows.iter().filter(|r| r.kind == "event").all(|r| {
                        [&r.local, &r.hub]
                            .into_iter()
                            .flatten()
                            .all(|x| x.batch_id.is_none())
                    })
                {
                    add("same", Some(dir))
                }
                add("keep_both", Some(dir));
                if extended && both {
                    add("keep_target_last", Some(dir))
                }
            }
        }
        add("defer", None);
        for o in &self.options {
            if selected.remove(&o.option_id) {
                if self.selected_id.is_some() || o.direction.as_deref().is_some_and(|x| x != dir) {
                    return Err(invalid("每组只能选择一个当前方向的选项"));
                }
                self.selected_id = Some(o.option_id.clone())
            }
        }
        let choice = self.selection();
        self.delta = matches!(self.status, "proposed" | "conflict").then(|| {
            if choice == Some("same") {
                0
            } else {
                rows.iter()
                    .filter(|r| choice != Some("keep_target_last") || r.kind != "progress")
                    .map(|r| r.delta(up))
                    .sum()
            }
        });
        Ok(())
    }
}
