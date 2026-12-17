use super::*;
use merge::{later, tombstones};
#[derive(Clone, Serialize, Deserialize)]
pub struct Change {
    pub group_id: String,
    pub pool_id: String,
    pub catalog_pool_id: String,
    pub created_pool: bool,
    pub previous_progress: Option<i64>,
    pub progress: Option<i64>,
    pub event_ids: Vec<String>,
    pub selection: String,
    #[serde(default)]
    pub batch_ids: Vec<String>,
    #[serde(default)]
    pub actions: Vec<String>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct History {
    pub id: String,
    pub sync_batch_id: String,
    pub user_id: String,
    pub account_id: String,
    pub game: String,
    pub connection_id: String,
    pub request_id: String,
    pub request_hash: String,
    pub plan_hash: String,
    pub committed_at: DateTime<Utc>,
    pub undo_expires_at: DateTime<Utc>,
    pub before_revision: i64,
    pub after_revision: i64,
    pub before_digest: String,
    pub after_digest: String,
    pub before: i64,
    pub after: i64,
    pub changes: Vec<Change>,
    pub original_batch_id: Option<String>,
    pub undo_batch_id: Option<String>,
    pub before_json: Option<String>,
    pub after_deductions: Option<Vec<String>>,
    pub action_counts: Option<IndexMap<String, i32>>,
}
#[derive(Serialize, Deserialize)]
struct Before {
    events: Vec<Event>,
    batches: Vec<Batch>,
    new_events: Vec<String>,
    new_batches: Vec<String>,
    deducted: Vec<String>,
}
fn preimage(before: &Backup, after: &Backup, prior: Vec<String>) -> Result<String> {
    let events: HashMap<_, _> = before.events.iter().map(|e| (&e.event_id, e)).collect();
    let batches: HashMap<_, _> = before.batches.iter().map(|b| (&b.batch_id, b)).collect();
    let mut state = Before {
        events: vec![],
        batches: vec![],
        new_events: vec![],
        new_batches: vec![],
        deducted: prior,
    };
    for e in &after.events {
        match events.get(&e.event_id) {
            None => state.new_events.push(e.event_id.clone()),
            Some(x) if **x != *e => state.events.push((*x).clone()),
            _ => {}
        }
    }
    for b in &after.batches {
        match batches.get(&b.batch_id) {
            None => state.new_batches.push(b.batch_id.clone()),
            Some(x) if **x != *b => state.batches.push((*x).clone()),
            _ => {}
        }
    }
    let text = digest::string(&state)?;
    size(text.len(), 6 * 1024 * 1024)?;
    Ok(text)
}
fn counts(before: &Backup, after: &Backup) -> Result<IndexMap<String, i32>> {
    let previous = Facts::simple(before)?;
    let mut counts = IndexMap::new();
    for (k, v) in Facts::simple(after)?.values {
        let old = previous.values.get(&k);
        if old == Some(&v) {
            continue;
        }
        let action = match k.0.as_str() {
            "event" if old.is_none() => "append",
            "event" if old.and_then(|x| x.deleted) != v.deleted => {
                if v.deleted == Some(true) {
                    "delete"
                } else {
                    "restore"
                }
            }
            "event" => "edit",
            "progress" if old.and_then(|x| x.count) != v.count => "progress",
            "order" => "order",
            "batch" => "batch",
            _ => continue,
        };
        *counts.entry(action.into()).or_default() += 1
    }
    Ok(counts)
}
pub fn time(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)
}
fn stamp(before: &Backup, after: &mut Backup, id: &str, now: &str) -> Result<()> {
    let events: HashMap<_, _> = before.events.iter().map(|e| (&e.event_id, e)).collect();
    let batches: HashMap<_, _> = before.batches.iter().map(|b| (&b.batch_id, b)).collect();
    for p in &mut after.pools {
        p.select(p.choices())
    }
    for e in &mut after.events {
        if let Some(x) = events.get(&e.event_id) {
            if **x != *e {
                e.updated_at = later(now, &x.updated_at)?;
                if e.deleted_at.is_some() && x.deleted_at.is_none() {
                    e.deleted_at = Some(e.updated_at.clone())
                }
            }
        } else {
            e.created_at = now.into();
            e.updated_at = now.into();
            e.import_batch_id = Some(id.into());
            e.imported_at = Some(now.into())
        }
    }
    for b in &mut after.batches {
        if let Some(x) = batches.get(&b.batch_id) {
            if b.deleted_at.is_some() && x.deleted_at.is_none() {
                b.deleted_at = Some(later(now, &x.created_at)?)
            }
        } else {
            b.created_at = now.into();
            b.import_batch_id = Some(id.into());
            b.imported_at = Some(now.into())
        }
    }
    after.events.sort_by_key(|x| x.sort_order);
    after.batches.sort_by_cached_key(|x| {
        (
            x.created_at.parse::<DateTime<Utc>>().ok(),
            x.batch_id.clone(),
        )
    });
    Ok(())
}
pub struct Applied {
    pub ticket: Ticket,
    pub history: History,
    pub after: Backup,
    pub bases: Vec<Base>,
}
impl Calculation {
    pub fn apply(self, p: &Pair, i: &Commit, now: DateTime<Utc>) -> Result<Applied> {
        let extended = self.merged.is_some();
        let (before, mut after, mut bases, mut changes, groups, marks) =
            if let Some(m) = self.merged {
                (
                    m.before,
                    m.after,
                    m.bases,
                    vec![],
                    m.groups,
                    m.deducted.into_iter().collect::<BTreeSet<_>>(),
                )
            } else {
                let u = self.upload.ok_or_else(unsupported)?;
                let mut after = u.remote.clone();
                after.archive_revision += 1;
                after.pools = u.pools;
                after.events.extend(u.additions);
                let marks = deducted(&u.remote);
                (u.remote, after, u.bases, u.changes, vec![], marks)
            };
        for g in groups {
            let id = g.hub_pool_id.as_ref().ok_or_else(storage)?;
            let old = before.pools.iter().find(|x| x.pool_id == *id);
            let next = after
                .pools
                .iter()
                .find(|x| x.pool_id == *id)
                .ok_or_else(storage)?;
            let rows: Vec<_> = g
                .rows
                .iter()
                .filter(|r| r.local.is_some() && g.selection() != Some("same"))
                .collect();
            let mut actions: IndexSet<_> = g.actions.iter().cloned().collect();
            if rows.iter().any(|r| r.kind == "event" && r.hub.is_none()) {
                actions.insert("append".to_owned());
            }
            if rows
                .iter()
                .any(|r| r.kind == "progress" && r.local != r.hub)
            {
                actions.insert("progress".to_owned());
            }
            if rows.iter().any(|r| r.kind == "order") {
                actions.insert("order".to_owned());
            }
            let ids = |t: &str| {
                rows.iter()
                    .filter(|r| r.kind == t)
                    .map(|r| r.key.clone())
                    .collect()
            };
            changes.push(Change {
                group_id: g.group_id.clone(),
                pool_id: id.clone(),
                catalog_pool_id: g.catalog_pool_id.clone().ok_or_else(storage)?,
                created_pool: old.is_none(),
                previous_progress: old.and_then(|x| x.progress),
                progress: next.progress,
                event_ids: ids("event"),
                selection: g.selection().ok_or_else(storage)?.into(),
                batch_ids: ids("batch"),
                actions: actions.into_iter().collect(),
            })
        }
        let mut ticket = Ticket::new(
            p,
            i,
            "upload",
            &self.plan,
            changes.iter().map(|c| c.group_id.clone()).collect(),
        )?;
        ticket.status = "COMMITTED".into();
        ticket.hub_revision = after.archive_revision;
        ticket.base_generation = p.base_generation.checked_add(1).ok_or_else(stale)?;
        let id = &ticket.sync_batch_id;
        stamp(&before, &mut after, id, &time(now))?;
        after.validate()?;
        size(digest::byte_size(&after)?, MAX_BYTES)?;
        if after.total() != self.plan.after {
            return Err(invalid("上传总抽与计划不符"));
        }
        if extended {
            let markers = tombstones(&after);
            for b in &mut bases {
                b.hub_tombstone = markers.get(&base_key(b)).cloned()
            }
        }
        let history = History {
            id: id.clone(),
            sync_batch_id: id.clone(),
            user_id: p.user_id.clone(),
            account_id: p.account_id.clone(),
            game: p.game.clone(),
            connection_id: p.connection_id.clone(),
            request_id: i.request_id.clone(),
            request_hash: ticket.request_hash.clone(),
            plan_hash: i.plan_hash.clone(),
            committed_at: now,
            undo_expires_at: now + chrono::Duration::days(7),
            before_revision: before.archive_revision,
            after_revision: after.archive_revision,
            before_digest: digest::sync(&before)?,
            after_digest: digest::sync(&after)?,
            before: self.plan.before,
            after: self.plan.after,
            changes,
            original_batch_id: None,
            undo_batch_id: None,
            before_json: extended
                .then(|| preimage(&before, &after, deducted(&before).into_iter().collect()))
                .transpose()?,
            after_deductions: extended.then(|| marks.iter().cloned().collect()),
            action_counts: extended.then(|| counts(&before, &after)).transpose()?,
        };
        for e in &mut after.events {
            e.batch_count_deducted = marks.contains(&e.event_id)
        }
        Ok(Applied {
            ticket,
            history,
            after,
            bases,
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Undo {
    pub protocol: String,
    pub account_id: String,
    pub game: String,
    pub request_id: String,
    pub sync_batch_id: String,
    pub expected_hub_revision: i64,
    pub preview_id: Option<String>,
    pub plan_hash: Option<String>,
}
impl Undo {
    pub fn validate(&self, commit: bool) -> Result<()> {
        if self.protocol != PROTOCOL
            || !uuid(&self.request_id)
            || !uuid(&self.sync_batch_id)
            || !valid(&self.account_id)
            || self.expected_hub_revision < 0
            || if commit {
                !self.preview_id.as_deref().is_some_and(uuid)
                    || self.plan_hash.as_ref().is_none_or(|x| x.trim().is_empty())
            } else {
                self.preview_id.is_some() || self.plan_hash.is_some()
            }
        {
            return Err(invalid("撤销请求字段不正确"));
        }
        Ok(())
    }
}
pub fn undo_conflict() -> Error {
    err(409, "sync_undo_conflict", "档案或批次依赖已变化，不能撤销")
}
fn changed() -> Error {
    err(
        409,
        "sync_undo_conflict",
        "撤销依赖已变化或该批只确认了对应关系",
    )
}
pub fn no_batch() -> Error {
    err(404, "sync_batch_not_found", "未找到可撤销的批次")
}
pub fn undo_expired() -> Error {
    err(409, "sync_preview_expired", "撤销预览已失效")
}
pub struct Reverse {
    pub groups: Vec<Group>,
    pub after: Backup,
}
impl History {
    pub fn window(&self, now: DateTime<Utc>) -> Result<()> {
        if self.undo_batch_id.is_some() {
            return Err(err(409, "sync_already_undone", "该批次已撤销"));
        }
        if self.undo_expires_at <= now {
            return Err(err(410, "sync_undo_expired", "已超过可撤销期限"));
        }
        Ok(())
    }
    pub fn item(&self, name: Option<&String>, reason: Option<String>) -> Value {
        let status = match reason.as_deref() {
            None => "available",
            Some("sync_already_undone") => "undone",
            Some("sync_undo_expired") => "expired",
            Some("sync_no_changes") => "unchanged",
            _ => "changed",
        };
        let name = name
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| {
                format!(
                    "连接 · {}",
                    self.connection_id
                        .chars()
                        .skip(self.connection_id.chars().count().saturating_sub(4))
                        .collect::<String>()
                )
            });
        let grouped =
            self.action_counts.is_none() && self.changes.iter().any(|c| !c.actions.is_empty());
        let mut actions = json!({});
        for a in [
            "append", "edit", "delete", "restore", "progress", "batch", "order",
        ] {
            let n = if let Some(counts) = &self.action_counts {
                counts.get(a).copied().unwrap_or(0)
            } else {
                self.changes
                    .iter()
                    .filter(|c| c.selection != "same")
                    .map(|c| match a {
                        "progress" => i32::from(c.previous_progress != c.progress),
                        "batch" if !c.batch_ids.is_empty() => 1,
                        "append" if c.actions.is_empty() => c.event_ids.len() as i32,
                        "order" if c.actions.is_empty() && !c.event_ids.is_empty() => 1,
                        _ => i32::from(c.actions.iter().any(|x| x == a)),
                    })
                    .sum()
            };
            actions[a] = json!(n)
        }
        json!({"batch_id":self.sync_batch_id,"committed_at":self.committed_at,"connection_name":name,"before":self.before,"after":self.after,"hub_revision":self.after_revision,"status":status,"reason_code":reason,"grouped_actions":grouped,"actions":actions})
    }
    pub fn prepare(&self, current: &Backup, expected: i64, now: DateTime<Utc>) -> Result<Reverse> {
        if self.after_revision != expected
            || current.archive_revision != expected
            || digest::sync(current)? != self.after_digest
            || expected >= i64::MAX - 1
        {
            return Err(undo_conflict());
        }
        let mut after = current.clone();
        after.archive_revision += 1;
        let t = time(now);
        for p in &mut after.pools {
            if let Some(c) = self.changes.iter().rev().find(|c| c.pool_id == p.pool_id) {
                p.progress = c.previous_progress
            }
        }
        let extended = self.before_json.is_some();
        if let Some(raw) = &self.before_json {
            if self.before_revision == self.after_revision
                || self.after_deductions.as_ref() != Some(&deducted(current).into_iter().collect())
            {
                return Err(changed());
            }
            let state: Before = serde_json::from_str(raw).map_err(|_| storage())?;
            let old: HashMap<_, _> = state
                .events
                .into_iter()
                .map(|e| (e.event_id.clone(), e))
                .collect();
            let old_b: HashMap<_, _> = state
                .batches
                .into_iter()
                .map(|b| (b.batch_id.clone(), b))
                .collect();
            let new: HashSet<_> = state.new_events.into_iter().collect();
            let new_b: HashSet<_> = state.new_batches.into_iter().collect();
            let marks: HashSet<_> = state.deducted.into_iter().collect();
            let reserved: HashSet<_> = current
                .events
                .iter()
                .filter(|e| !new.contains(&e.event_id))
                .map(|e| old.get(&e.event_id).unwrap_or(e).sort_order)
                .collect();
            let mut free = current
                .events
                .iter()
                .map(|x| x.sort_order)
                .filter(|n| !reserved.contains(n));
            for e in &mut after.events {
                if new.contains(&e.event_id) {
                    if e.import_batch_id.as_ref() != Some(&self.sync_batch_id) {
                        return Err(changed());
                    }
                    e.sort_order = free.next().ok_or_else(changed)?;
                    e.updated_at = t.clone();
                    e.deleted_at = Some(t.clone());
                    e.deleted_revision = Some(after.archive_revision)
                } else if let Some(x) = old.get(&e.event_id) {
                    e.clone_from(x)
                }
                e.batch_count_deducted = marks.contains(&e.event_id);
            }
            after.events.sort_by_key(|e| e.sort_order);
            for b in &mut after.batches {
                if new_b.contains(&b.batch_id) {
                    if b.import_batch_id.as_ref() != Some(&self.sync_batch_id) {
                        return Err(changed());
                    }
                    b.deleted_at = Some(t.clone());
                    b.deleted_revision = Some(after.archive_revision)
                } else if let Some(x) = old_b.get(&b.batch_id) {
                    b.clone_from(x)
                }
            }
        } else {
            let mut ids = HashSet::new();
            for c in &self.changes {
                let p = current
                    .pools
                    .iter()
                    .find(|p| p.pool_id == c.pool_id)
                    .ok_or_else(undo_conflict)?;
                if p.progress != c.progress
                    || p.view().catalog_pool_id.as_ref() != Some(&c.catalog_pool_id)
                    || c.event_ids.is_empty()
                {
                    return Err(undo_conflict());
                }
                let live = current
                    .events
                    .iter()
                    .rev()
                    .filter(|e| e.pool_id == p.pool_id && e.deleted_at.is_none())
                    .take(c.event_ids.len());
                if live.map(|e| &e.event_id).ne(c.event_ids.iter().rev()) {
                    return Err(undo_conflict());
                }
                ids.extend(c.event_ids.iter().cloned())
            }
            if ids.is_empty() {
                return Err(undo_conflict());
            }
            for e in &mut after.events {
                if ids.remove(&e.event_id) {
                    if e.import_batch_id.as_ref() != Some(&self.sync_batch_id)
                        || e.batch_id.is_some()
                        || e.agent_snapshot.rarity != 5
                        || e.deleted_at.is_some()
                    {
                        return Err(undo_conflict());
                    }
                    e.updated_at = t.clone();
                    e.deleted_at = Some(t.clone());
                    e.deleted_revision = Some(after.archive_revision)
                }
            }
            if !ids.is_empty() {
                return Err(undo_conflict());
            }
        }
        after.validate()?;
        size(digest::byte_size(&after)?, MAX_BYTES)?;
        if after.total() != self.before {
            return Err(if extended { changed() } else { undo_conflict() });
        }
        let hub = Facts::simple(current)?;
        let prior = Facts::simple(&after)?;
        let mut groups = vec![];
        for c in &self.changes {
            let mut keys: Vec<_> = c.event_ids.iter().map(|id| key("event", id)).collect();
            if extended {
                keys.extend(c.batch_ids.iter().map(|id| key("batch", id)));
                if c.actions.iter().any(|x| {
                    matches!(
                        x.as_str(),
                        "order" | "append" | "delete" | "restore" | "progress" | "batch"
                    )
                }) {
                    keys.extend([
                        key("order", &c.catalog_pool_id),
                        key("progress", &c.catalog_pool_id),
                    ])
                }
            } else {
                keys.extend([
                    key("progress", &c.catalog_pool_id),
                    key("order", &c.catalog_pool_id),
                ])
            }
            let mut rows = vec![];
            let mut delta = 0;
            for k in keys {
                let from = hub.values.get(&k);
                let to = prior.values.get(&k);
                if extended && from == to {
                    continue;
                }
                delta += to.map_or(0, Fact::pulls) - from.map_or(0, Fact::pulls);
                let event = k.0 == "event";
                rows.push(Row {
                    kind: k.0,
                    key: k.1.clone(),
                    status: if !extended && event {
                        "hub_only"
                    } else {
                        "hub_changed"
                    },
                    base: to.cloned(),
                    hub: from.cloned(),
                    hub_agent_name: hub.agents.get(&k.1).filter(|_| event).cloned(),
                    ..Default::default()
                })
            }
            if rows.is_empty() {
                continue;
            }
            let risks = if rows
                .iter()
                .any(|r| r.base.as_ref().and_then(|x| x.deleted) == Some(true))
            {
                vec!["delete"]
            } else {
                vec![]
            };
            let pool_name = if extended {
                hub.names.get(&c.catalog_pool_id).cloned()
            } else {
                current
                    .pools
                    .iter()
                    .find(|p| p.pool_id == c.pool_id)
                    .map(|p| p.snapshot.name.clone())
            };
            groups.push(Group {
                group_id: c.group_id.clone(),
                catalog_pool_id: Some(c.catalog_pool_id.clone()),
                pool_name,
                hub_pool_id: Some(c.pool_id.clone()),
                status: "proposed",
                risks,
                rows,
                delta: Some(delta),
                actions: if extended { c.actions.clone() } else { vec![] },
                ..Default::default()
            })
        }
        if groups.is_empty() {
            return Err(changed());
        }
        Ok(Reverse { groups, after })
    }
    pub fn reverse(
        &self,
        i: &Undo,
        current: &Backup,
        r: &Reverse,
        now: DateTime<Utc>,
    ) -> Result<Self> {
        let mut b = self.clone();
        b.id = new_id();
        b.sync_batch_id = b.id.clone();
        b.request_id = i.request_id.clone();
        b.request_hash = digest::sync(i)?;
        b.plan_hash = i.plan_hash.clone().ok_or_else(storage)?;
        b.original_batch_id = Some(self.sync_batch_id.clone());
        b.committed_at = now;
        b.before_revision = current.archive_revision;
        b.after_revision = r.after.archive_revision;
        b.before_digest = self.after_digest.clone();
        b.after_digest = digest::sync(&r.after)?;
        std::mem::swap(&mut b.before, &mut b.after);
        if self.before_json.is_some() {
            let groups: HashSet<_> = r.groups.iter().map(|g| &g.group_id).collect();
            b.changes.retain(|c| groups.contains(&c.group_id));
            b.before_json = Some(preimage(
                current,
                &r.after,
                self.after_deductions.clone().unwrap_or_default(),
            )?);
            b.after_deductions = Some(deducted(&r.after).into_iter().collect())
        }
        for c in &mut b.changes {
            std::mem::swap(&mut c.previous_progress, &mut c.progress);
            c.created_pool = false;
            c.selection = "undo".into()
        }
        Ok(b)
    }
    pub fn response(&self) -> Value {
        json!({"request_id":self.request_id,"status":"UNDONE","account_id":self.account_id,"game":self.game,"sync_batch_id":self.original_batch_id,"undo_batch_id":self.sync_batch_id,"hub_revision":self.after_revision,"applied_ids":self.changes.iter().map(|c|&c.group_id).collect::<Vec<_>>(),"before":self.before,"after":self.after})
    }
}
