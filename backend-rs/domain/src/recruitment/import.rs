use super::*;
use catalog::Catalog;
use chrono::{DateTime, TimeZone, Utc};
use exchange::{Backup, MAX_BYTES, SCHEMA};
use indexmap::{IndexMap, IndexSet};

const RECORDS: &str = "yuanhub.recruitment.import.v1";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    #[serde(default = "keep")]
    state_strategy: String,
    #[serde(default)]
    confirm_count_change: bool,
}
fn keep() -> String {
    "keep_current".into()
}
impl Default for Options {
    fn default() -> Self {
        Self {
            state_strategy: keep(),
            confirm_count_change: false,
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub account_id: String,
    pub document: Value,
    #[serde(default)]
    pub options: Options,
    pub preview_token: Option<String>,
    pub document_hash: Option<String>,
    pub expected_revision: Option<i64>,
    pub request_id: Option<String>,
}
impl Input {
    pub fn parse(v: Value, commit: bool) -> Result<Self> {
        if !v.is_object() {
            return Err(invalid("请求必须是JSON对象"));
        }
        tokens(&v)?;
        if !commit
            && [
                "preview_token",
                "document_hash",
                "expected_revision",
                "request_id",
            ]
            .iter()
            .any(|k| v.get(k).is_some())
        {
            return Err(malformed());
        }
        let i: Self = serde_json::from_value(v).map_err(|_| malformed())?;
        if commit {
            if i.preview_token.is_none()
                || i.document_hash.is_none()
                || i.expected_revision.is_none()
                || i.request_id.is_none()
            {
                return Err(malformed());
            }
            if !valid(i.request_id.as_deref().unwrap_or_default())
                || !(0..i64::MAX).contains(&i.expected_revision.unwrap_or(-1))
            {
                return Err(invalid("目标版本或请求ID格式不正确"));
            }
        }
        Ok(i)
    }
    pub fn records(&self) -> bool {
        self.document["schema"] == RECORDS
    }
    pub fn resolve(&self, current: &Archive, c: &Catalog) -> Result<Backup> {
        if self.document["game"] != current.game_snapshot {
            return Err(game_error());
        }
        if !self.records() {
            return Backup::read(self.document.clone());
        }
        if self.options.state_strategy != "keep_current" {
            return Err(invalid("记录导入只能追加，不能恢复备份状态"));
        }
        if digest::byte_size(&self.document)? > MAX_BYTES {
            return Err(invalid("文件超过5MiB上限"));
        }
        let file: File = serde_json::from_value(self.document.clone()).map_err(|_| malformed())?;
        file.resolve(current, c)
    }
}
pub fn game_error() -> Error {
    err(
        409,
        "recruitment_game_mismatch",
        "备份、档案与目标账号必须属于同一游戏",
    )
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema: String,
    game: String,
    events: Vec<Record>,
    #[serde(default)]
    batches: Vec<Group>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    event_id: String,
    catalog_pool_id: String,
    agent_id: String,
    #[serde(deserialize_with = "nullable")]
    pull_span: Option<i64>,
    #[serde(default = "unknown")]
    up_status: String,
    acquired_date: Option<String>,
    note: Option<String>,
    batch_id: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    batch_id: String,
    catalog_pool_id: String,
    total_pull_count: i64,
}
fn uuid(id: &str) -> Result<()> {
    if !sync::uuid(id) {
        return Err(invalid(
            "记录和批次ID须为小写UUID；首次生成后请保留，勿使用evt_1等流水号",
        ));
    }
    Ok(())
}
impl File {
    fn resolve(self, a: &Archive, c: &Catalog) -> Result<Backup> {
        if self.schema != RECORDS {
            return Err(invalid("不支持的记录导入格式"));
        }
        if self.events.len().max(self.batches.len()) > 20000 {
            return Err(invalid("记录或批次超过20000条上限"));
        }
        if self.events.is_empty() && self.batches.is_empty() {
            return Err(invalid("文件中没有可导入的记录或批次"));
        }
        let ids: IndexSet<_> = self
            .events
            .iter()
            .map(|e| e.catalog_pool_id.clone())
            .chain(self.batches.iter().map(|b| b.catalog_pool_id.clone()))
            .collect();
        if ids.len() > 500 {
            return Err(invalid("文件超过500个卡池上限"));
        }
        let mut used: HashSet<_> = a.pools.iter().map(|p| p.pool_id.clone()).collect();
        let mut pools = IndexMap::new();
        for id in ids {
            if !valid(&id) {
                return Err(invalid("公共卡池ID格式不正确"));
            }
            let snap = c.snapshot(&self.game, &id, false)?;
            if c.pools[&id].hidden {
                return Err(invalid(format!(
                    "卡池已隐藏，不能导入新记录：{}",
                    snap.name
                )));
            }
            let mut found = a
                .pools
                .iter()
                .filter(|p| p.snapshot.catalog_pool_id.as_ref() == Some(&id));
            let key = if let Some(old) = found.next() {
                if found.next().is_some() {
                    return Err(invalid(format!(
                        "{}对应多个个人池，请使用完整备份明确归属",
                        snap.name
                    )));
                }
                old.pool_id.clone()
            } else {
                let mut key = format!("catalog:{id}");
                let mut n = 0;
                while !used.insert(key.clone()) {
                    n += 1;
                    key = format!("catalog:{id}:{n}")
                }
                key
            };
            pools.insert(id, Pool::new(key, snap, None));
        }
        let mut events = Vec::new();
        let mut bytes = 0usize;
        for (i, e) in self.events.into_iter().enumerate() {
            let p = &pools[&e.catalog_pool_id];
            let agent = (|| {
                uuid(&e.event_id)?;
                if let Some(b) = &e.batch_id {
                    uuid(b)?
                }
                let agent =
                    if let Some(slot) = p.snapshot.up_agents.iter().find(|x| x.id == e.agent_id) {
                        let rarity = slot
                            .operator_id
                            .as_ref()
                            .map(|id| c.operator(&self.game, id))
                            .transpose()?
                            .map_or(5, |o| o.rarity);
                        Agent {
                            agent_id: slot.id.clone(),
                            name: slot.name.clone(),
                            rarity,
                            temporary: false,
                            catalog_revision: None,
                        }
                    } else {
                        c.operator(&self.game, &e.agent_id)?
                    };
                if agent.rarity == 5
                    && let Some(n) = e.pull_span
                    && !(1..=40).contains(&n)
                {
                    return Err(invalid(format!(
                        "{} · {}的出货间隔为 {n} 抽，请填写 1–40 抽，未知填 null",
                        p.snapshot.name, agent.name
                    )));
                }
                Ok(agent)
            })()
            .map_err(|x: Error| invalid(format!("第{}条记录：{}", i + 1, s(&x.1["message"]))))?;
            bytes += digest::byte_size(&p.snapshot)?;
            if bytes > MAX_BYTES * 2 {
                return Err(invalid("解析后的记录快照超过上限"));
            }
            events.push(Event {
                event_id: e.event_id,
                pool_id: p.pool_id.clone(),
                pool_snapshot: p.snapshot.clone(),
                agent_snapshot: agent,
                pull_span: e.pull_span,
                sort_order: i as i64 + 1,
                up_status: e.up_status,
                acquired_date: e.acquired_date,
                note: e.note,
                source: "external".into(),
                batch_id: e.batch_id,
                created_at: epoch(),
                updated_at: epoch(),
                deleted_at: None,
                deleted_revision: None,
                import_batch_id: None,
                imported_at: None,
                batch_count_deducted: false,
            })
        }
        let mut batches = vec![];
        for b in self.batches {
            uuid(&b.batch_id)?;
            mutation::count(b.total_pull_count, "total_pull_count", true)?;
            batches.push(Batch {
                batch_id: b.batch_id,
                pool_id: pools[&b.catalog_pool_id].pool_id.clone(),
                total_pull_count: b.total_pull_count,
                created_at: epoch(),
                deleted_at: None,
                deleted_revision: None,
                import_batch_id: None,
                imported_at: None,
            })
        }
        let doc = Backup {
            schema: SCHEMA.into(),
            exported_at: DateTime::UNIX_EPOCH,
            source_account: None,
            game: self.game,
            archive_revision: 0,
            baseline: 0,
            current_pool_id: None,
            pools: pools.into_values().collect(),
            temporary_agents: vec![],
            events,
            batches,
        };
        doc.validate()?;
        Ok(doc)
    }
}

fn authorize(doc: &Backup, old: &Backup, c: &Catalog) -> Result<()> {
    let old_pools: HashMap<_, _> = old.pools.iter().map(|p| (&p.pool_id, p)).collect();
    let pools: HashMap<_, _> = doc.pools.iter().map(|p| (&p.pool_id, p)).collect();
    let events: HashMap<_, _> = old.events.iter().map(|e| (&e.event_id, e)).collect();
    let batches: HashMap<_, _> = old.batches.iter().map(|e| (&e.batch_id, e)).collect();
    let missing = || invalid("备份引用的管理员卡池不存在");
    for p in &doc.pools {
        let prev = old_pools.get(&p.pool_id);
        let r = p.view();
        let d = c.latest(r);
        if prev.is_none()
            && r.catalog_pool_id.is_some()
            && old.pools.iter().chain(&doc.pools).any(|other| {
                other.pool_id != p.pool_id && other.view().catalog_pool_id == r.catalog_pool_id
            })
        {
            return Err(invalid(format!(
                "{}已关联其他个人卡池，不能通过备份新增重复卡池；外部记录请使用普通记录导入格式",
                r.name
            )));
        }
        for id in &p.wish_agent_ids {
            if c.operator(&doc.game, id)?.rarity != 5 {
                return Err(invalid("心愿密探只能选择当前游戏的绝密密探"));
            }
        }
        if !p.wish_agent_ids.is_empty()
            && !d.is_some_and(|x| x.allow_custom_up)
            && !prev.is_some_and(|x| x.wish_agent_ids == p.wish_agent_ids)
        {
            return Err(invalid("该卡池未开放自选心愿UP，不能导入新的心愿选择"));
        }
        let choices = p.choices();
        for id in &choices {
            if c.operator(&doc.game, id)?.rarity != 5 {
                return Err(invalid("累抽自选只能选择当前游戏的绝密密探"));
            }
        }
        if !choices.is_empty()
            && !d.is_some_and(|x| x.allow_cumulative_choice)
            && !prev.is_some_and(|x| x.choices() == choices)
        {
            return Err(invalid("该卡池未开放累抽自选"));
        }
        if d.is_some_and(|x| x.hidden)
            && !prev.is_some_and(|x| x.view().catalog_pool_id == r.catalog_pool_id)
        {
            return Err(invalid(
                "隐藏卡池只能恢复当前账号已保存的个人池，不能通过备份新增关联",
            ));
        }
        if p.snapshot.catalog_pool_id.is_none() {
            if !prev.is_some_and(|x| x.snapshot.catalog_pool_id.is_none()) {
                return Err(invalid("不能通过备份新增用户自定义卡池"));
            }
        } else if let Some(def) = c.latest(&p.snapshot) {
            if p.snapshot.up_agents.iter().any(|s| {
                !def.up_agents.iter().any(|x| x.id == s.id)
                    && !(p.wish_agent_ids.contains(&s.id) && s.operator_id.as_ref() == Some(&s.id))
            }) {
                return Err(invalid("备份UP槽不属于该管理员卡池"));
            }
        } else if !prev.is_some_and(|x| x.snapshot.catalog_pool_id == p.snapshot.catalog_pool_id) {
            return Err(missing());
        }
    }
    if doc.temporary_agents.iter().any(|t| {
        !old.temporary_agents
            .iter()
            .any(|x| x.agent_id == t.agent_id)
    }) {
        return Err(invalid("不能通过备份新增用户临时密探"));
    }
    for b in &doc.batches {
        let p = pools[&b.pool_id];
        if c.latest(p.view()).is_some_and(|x| x.hidden)
            && !batches
                .get(&b.batch_id)
                .is_some_and(|x| x.pool_id == b.pool_id)
        {
            return Err(invalid(
                "隐藏卡池只能读取或恢复已有批次，不能通过备份新增批次",
            ));
        }
        if !batches.contains_key(&b.batch_id) {
            if p.snapshot.catalog_pool_id.is_none() {
                return Err(invalid("旧自定义卡池不能通过备份新增计数批次"));
            }
            c.latest(&p.snapshot).ok_or_else(missing)?;
        }
    }
    for e in &doc.events {
        let a = &e.agent_snapshot;
        if events.get(&e.event_id).is_some_and(|x| {
            x.pool_id == e.pool_id
                && x.agent_snapshot.agent_id == a.agent_id
                && x.agent_snapshot.temporary == a.temporary
        }) {
            continue;
        }
        let p = &pools[&e.pool_id].snapshot;
        if p.catalog_pool_id.is_none() {
            return Err(invalid("旧自定义卡池不能通过备份新增结果"));
        }
        if p.catalog_pool_id != e.pool_snapshot.catalog_pool_id {
            return Err(invalid("记录快照与所属管理员卡池不一致"));
        }
        let d = c.latest(p).ok_or_else(missing)?;
        if d.hidden {
            return Err(invalid(
                "隐藏卡池只能读取或恢复已有出货，不能通过备份新增结果",
            ));
        }
        if a.temporary {
            return Err(invalid("不能通过备份新增用户临时密探结果"));
        }
        let id = if let Some(slot) = d.up_agents.iter().find(|x| x.id == a.agent_id) {
            if a.rarity == 5 {
                continue;
            }
            slot.operator_id
                .as_ref()
                .ok_or_else(|| invalid("未绑定图鉴的占位密探不能声明为4星"))?
        } else {
            &a.agent_id
        };
        if c.operator(&doc.game, id)?.rarity != a.rarity {
            return Err(invalid("密探快照稀有度与图鉴不一致"));
        }
    }
    Ok(())
}
#[derive(Serialize)]
struct Item {
    entity_type: &'static str,
    id: String,
    status: &'static str,
    reason: &'static str,
    display_name: Option<String>,
}
pub struct Plan {
    pub archive: Archive,
    pub events: Vec<Event>,
    pub batches: Vec<Batch>,
    pub preview: Value,
    pub can_commit: bool,
}

fn same_snapshot(a: &Snapshot, b: &Snapshot) -> bool {
    a == b
        || a.catalog_pool_id.is_some() && a.catalog_pool_id == b.catalog_pool_id && a.game == b.game
}
fn same_event(a: &Event, b: &Event) -> bool {
    let agent = &a.agent_snapshot;
    let other = &b.agent_snapshot;
    a.pool_id == b.pool_id
        && same_snapshot(&a.pool_snapshot, &b.pool_snapshot)
        && (agent == other
            || a.pool_snapshot.catalog_pool_id.is_some()
                && !agent.temporary
                && !other.temporary
                && agent.agent_id == other.agent_id
                && agent.rarity == other.rarity)
        && a.pull_span == b.pull_span
        && a.up_status == b.up_status
        && a.acquired_date == b.acquired_date
        && a.note == b.note
        && a.source == b.source
        && a.batch_id == b.batch_id
        && a.deleted_at.is_some() == b.deleted_at.is_some()
}
fn stamp(events: &mut [Event], batches: &mut [Batch], id: &str, now: &str, records: bool) {
    for e in events {
        e.import_batch_id = Some(id.into());
        e.imported_at = Some(now.into());
        e.deleted_revision = e.deleted_at.as_ref().map(|_| 0);
        if records {
            e.created_at = now.into();
            e.updated_at = now.into()
        }
    }
    for b in batches {
        b.import_batch_id = Some(id.into());
        b.imported_at = Some(now.into());
        b.deleted_revision = b.deleted_at.as_ref().map(|_| 0);
        if records {
            b.created_at = now.into()
        }
    }
}
impl Plan {
    pub fn stamp(&mut self, id: &str, now: &str, records: bool) {
        self.archive.archive_revision += 1;
        self.archive.updated_at = now.into();
        stamp(&mut self.events, &mut self.batches, id, now, records)
    }
}
pub fn plan(
    mut a: Archive,
    mut old: Backup,
    doc: &Backup,
    c: &Catalog,
    i: &Input,
    now: DateTime<Utc>,
) -> Result<Plan> {
    authorize(doc, &old, c)?;
    let records = i.records();
    let confirm = i.options.confirm_count_change;
    let replace = match i.options.state_strategy.as_str() {
        "keep_current" => false,
        "use_backup" => true,
        _ => return Err(invalid("导入状态策略不正确")),
    };
    let restore = !records
        && old.events.is_empty()
        && old.batches.is_empty()
        && a.baseline == 0
        && a.temporary_agents.is_empty()
        && a.pools.iter().all(|p| {
            p.snapshot.catalog_pool_id.is_some()
                && p.progress == Some(0)
                && p.wish_agent_ids.is_empty()
                && p.choices().is_empty()
        });
    let state = restore || replace;
    let mut items = vec![];
    let mut risks = IndexSet::<String>::new();
    let mut item = |kind, id: &str, status, reason, name| {
        if !records || matches!(kind, "batch" | "event") {
            items.push(Item {
                entity_type: kind,
                id: id.into(),
                status,
                reason,
                display_name: name,
            })
        }
    };
    let mut pools: IndexMap<_, _> = a
        .pools
        .iter()
        .filter(|_| !restore)
        .map(|x| (x.pool_id.clone(), x.clone()))
        .collect();
    let mut agents: IndexMap<_, _> = a
        .temporary_agents
        .iter()
        .filter(|_| !restore)
        .map(|x| (x.agent_id.clone(), x.clone()))
        .collect();
    let mut bad_pools = HashSet::new();
    let mut bad_agents = HashSet::new();
    for p in &doc.pools {
        let id = &p.pool_id;
        if let Some(prev) = pools.get_mut(id) {
            if same_snapshot(&prev.snapshot, &p.snapshot)
                && match (&prev.mapped_snapshot, &p.mapped_snapshot) {
                    (None, None) => true,
                    (Some(a), Some(b)) => same_snapshot(a, b),
                    _ => false,
                }
            {
                if state {
                    prev.progress = p.progress;
                    prev.wish_agent_ids.clone_from(&p.wish_agent_ids);
                    prev.select(p.choices())
                }
                item("pool", id, "duplicate", "已有相同卡池快照", None)
            } else {
                bad_pools.insert(id);
                item(
                    "pool",
                    id,
                    "conflict",
                    "相同ID的卡池快照不同，保留当前及其关联记录",
                    None,
                )
            }
        } else {
            let mut next = p.clone();
            if !state {
                next.progress = None;
                next.wish_agent_ids.clear();
                next.select(vec![])
            }
            pools.insert(id.clone(), next);
            item(
                "pool",
                id,
                "add",
                "新增卡池快照；当前进度按状态策略处理",
                None,
            )
        }
    }
    for t in &doc.temporary_agents {
        let id = &t.agent_id;
        match agents.get(id) {
            None => {
                agents.insert(id.clone(), t.clone());
                item("agent", id, "add", "新增临时密探及映射快照", None)
            }
            Some(x) if x == t => item("agent", id, "duplicate", "已有相同临时密探", None),
            _ => {
                bad_agents.insert(id);
                item(
                    "agent",
                    id,
                    "conflict",
                    "相同ID的临时密探内容不同，保留当前",
                    None,
                )
            }
        }
    }
    if pools.len() > 500 || agents.len() > 1000 {
        return Err(invalid("合并后超过卡池或临时密探上限"));
    }
    let overlap_pools: HashSet<_> = a
        .pools
        .iter()
        .chain(doc.pools.iter().filter(|_| !records))
        .filter(|p| p.progress != Some(0))
        .map(|p| &p.pool_id)
        .chain(
            old.batches
                .iter()
                .filter(|b| b.deleted_at.is_none())
                .map(|b| &b.pool_id),
        )
        .collect();
    let overlap = |id: &String| {
        !restore && (a.baseline > 0 || !records && doc.baseline > 0 || overlap_pools.contains(id))
    };
    let mut existing: HashMap<_, _> = old.batches.iter().map(|b| (&b.batch_id, b)).collect();
    let mut blocked = HashSet::new();
    let mut batches = vec![];
    let mut pulls = HashMap::new();
    for b in &doc.batches {
        let id = &b.batch_id;
        let risky = b.deleted_at.is_none() && overlap(&b.pool_id);
        let (status, reason) = match existing.get(id) {
            Some(x)
                if x.pool_id == b.pool_id
                    && x.total_pull_count == b.total_pull_count
                    && x.deleted_at.is_some() == b.deleted_at.is_some() =>
            {
                ("duplicate", "已有相同计数批次")
            }
            Some(_) => ("conflict", "相同ID的批次内容或删除状态不同，保留当前"),
            None if bad_pools.contains(&b.pool_id) => ("skip", "所属卡池快照冲突"),
            None if risky && !confirm => {
                risks.insert("新增计数批次可能与基准、当前进度或已有批次覆盖相同抽数；默认跳过，确认候选总数后重新预览".into());
                ("count_overlap", "尚未明确确认抽数覆盖风险")
            }
            None => {
                if risky {
                    risks.insert("已明确确认新增批次的抽数覆盖风险".into());
                }
                existing.insert(id, b);
                batches.push(b.clone());
                (
                    "add",
                    if b.deleted_at.is_none() {
                        "新增批次计数"
                    } else {
                        "保留备份删除标记"
                    },
                )
            }
        };
        if !matches!(status, "duplicate" | "add") {
            blocked.insert(id);
        }
        if records && matches!(status, "add" | "count_overlap") {
            *pulls.entry(&b.pool_id).or_insert(0i64) += b.total_pull_count;
        }
        item(
            "batch",
            id,
            status,
            reason,
            records.then(|| {
                format!(
                    "{} · 批次 {} 抽",
                    pools[&b.pool_id].snapshot.name, b.total_pull_count
                )
            }),
        )
    }
    let by_id: HashMap<_, _> = old.events.iter().map(|e| (&e.event_id, e)).collect();
    let mut spans = HashMap::new();
    for e in &old.events {
        if e.deleted_at.is_none()
            && let Some(b) = &e.batch_id
        {
            *spans.entry(b).or_insert(0i64) += e.pull_span.unwrap_or(0)
        }
    }
    let mut events = vec![];
    let mut sorted: Vec<_> = doc.events.iter().collect();
    sorted.sort_by_key(|e| e.sort_order);
    let mut standalone = IndexMap::new();
    let mut held = false;
    for e in sorted {
        let id = &e.event_id;
        let batch = e.batch_id.as_ref().and_then(|b| existing.get(b));
        let live = e.deleted_at.is_none();
        let risky = live && batch.is_none() && overlap(&e.pool_id);
        let (status, reason) = if let Some(x) = by_id.get(id) {
            if same_event(e, x) {
                ("duplicate", "已有相同业务记录")
            } else {
                (
                    "conflict",
                    "相同ID内容或删除状态不同，保留当前，不复活或删除记录",
                )
            }
        } else if bad_pools.contains(&e.pool_id) || bad_agents.contains(&e.agent_snapshot.agent_id)
        {
            ("skip", "关联快照冲突")
        } else if e
            .batch_id
            .as_ref()
            .is_some_and(|b| blocked.contains(b) || batch.is_none())
        {
            ("skip", "关联批次未导入，不能拆开计数事实")
        } else if live && batch.is_some_and(|b| b.deleted_at.is_some()) {
            ("conflict", "当前批次已删除，不复活关联记录")
        } else if live
            && batch.is_some_and(|b| {
                spans.get(&b.batch_id).copied().unwrap_or(0) + e.pull_span.unwrap_or(0)
                    > b.total_pull_count
            })
        {
            risks.insert("合并后的批次已知间隔超过总抽数，关联新增记录已跳过".into());
            ("count_overlap", "不能超出已有批次总抽数")
        } else if risky && !confirm {
            risks.insert("新增独立记录可能与基准、当前进度或已有批次覆盖相同抽数；默认跳过，确认候选总数后重新预览".into());
            ("count_overlap", "尚未明确确认抽数覆盖风险")
        } else {
            if risky {
                risks.insert("已明确确认新增独立记录的抽数覆盖风险".into());
            }
            let mut next = e.clone();
            if !restore {
                next.sort_order = a.next_event_order;
                a.next_event_order = a.next_event_order.checked_add(1).ok_or_else(stale)?
            }
            if live && let Some(b) = &e.batch_id {
                *spans.entry(b).or_insert(0) += e.pull_span.unwrap_or(0)
            }
            events.push(next);
            (
                "add",
                if live {
                    "新增历史记录"
                } else {
                    "保留备份删除标记"
                },
            )
        };
        if records
            && matches!(status, "add" | "count_overlap")
            && e.batch_id.is_none()
            && let Some(n) = e.pull_span
            && pulls.contains_key(&e.pool_id)
        {
            *standalone.entry(&e.pool_id).or_insert(0i64) += n;
        }
        held |= status == "count_overlap";
        item(
            "event",
            id,
            status,
            reason,
            records.then(|| {
                let count = if e.agent_snapshot.rarity == 4 {
                    "4星计次".into()
                } else {
                    e.pull_span
                        .map_or_else(|| "抽数未知".into(), |n| format!("{n} 抽"))
                };
                format!(
                    "{} · {} · {count}",
                    e.pool_snapshot.name, e.agent_snapshot.name
                )
            }),
        )
    }
    if old.events.len() + events.len() > 20000 || old.batches.len() + batches.len() > 20000 {
        return Err(invalid("合并后超过20000条记录上限，整包不能导入"));
    }
    let mixed = !standalone.is_empty();
    for (id, n) in standalone {
        let b = pulls[id];
        let name = &pools[id].snapshot.name;
        risks.insert(format!("「{name}」若分别计数，将增加 {} 抽（批次 {b} 抽 + 独立记录 {n} 抽）。若是同一段抽卡，请在文件中给组内记录填写 batch_id 或移除重复批次；若是两段，请核对后确认。",n+b));
    }
    if restore {
        a.next_event_order = events.last().map_or(1, |e| e.sort_order + 1)
    }
    if state {
        a.baseline = doc.baseline;
        if !doc
            .current_pool_id
            .as_ref()
            .is_some_and(|p| bad_pools.contains(p))
        {
            a.current_pool_id.clone_from(&doc.current_pool_id)
        }
    }
    let changed = a.baseline != old.baseline
        || a.current_pool_id != old.current_pool_id
        || a.pools.len() != pools.len()
        || a.pools.iter().any(|p| {
            pools.get(&p.pool_id).is_none_or(|x| {
                p.progress != x.progress
                    || p.wish_agent_ids != x.wish_agent_ids
                    || p.choices() != x.choices()
            })
        });
    let needs = !restore && replace && changed;
    if needs {
        risks.insert("使用备份状态会替换基准、匹配卡池进度、心愿密探与累抽自选（不会相加）；须明确确认候选总抽数".into());
    }
    item(
        "state",
        "archive",
        if !state {
            "skip"
        } else if changed {
            "add"
        } else {
            "duplicate"
        },
        if restore {
            "空档案恢复完整逻辑状态"
        } else if state {
            "使用备份状态替换基准、匹配卡池进度、心愿密探与累抽自选"
        } else {
            "保留当前基准、进度与偏好"
        },
        None,
    );
    if a.current_pool_id
        .as_ref()
        .is_some_and(|id| !pools.contains_key(id))
    {
        return Err(conflict("候选当前卡池不存在"));
    }
    a.pools = pools
        .into_values()
        .map(|mut p| {
            p.select(p.choices());
            p
        })
        .collect();
    a.temporary_agents = agents.into_values().collect();
    let before = old.total();
    old.archive_revision = old.archive_revision.checked_add(1).ok_or_else(stale)?;
    old.pools.clone_from(&a.pools);
    old.temporary_agents.clone_from(&a.temporary_agents);
    old.baseline = a.baseline;
    old.current_pool_id.clone_from(&a.current_pool_id);
    let (ne, nb) = (old.events.len(), old.batches.len());
    old.events.extend_from_slice(&events);
    old.batches.extend_from_slice(&batches);
    old.exported_at = Utc
        .timestamp_opt(now.timestamp(), 123456789)
        .single()
        .ok_or_else(storage)?;
    stamp(
        &mut old.events[ne..],
        &mut old.batches[nb..],
        "import_00000000-0000-0000-0000-000000000000",
        &old.exported_at
            .to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true),
        records,
    );
    if digest::byte_size(&old)? > MAX_BYTES {
        return Err(invalid("合并后的完整备份超过5MiB，整包不能导入"));
    }
    let can_commit = (confirm || !needs && !mixed) && (!records || !held);
    let count = |status: &str| items.iter().filter(|x| x.status == status).count();
    let preview = json!({"items":items,"stats":{"added":count("add"),"duplicates":count("duplicate"),"conflicts":count("conflict"),"skipped":count("skip")+count("count_overlap")},"risks":risks,"current_known_total":before,"backup_known_total":doc.total(),"candidate_known_total":old.total(),"can_commit":can_commit});
    Ok(Plan {
        archive: a,
        events,
        batches,
        preview,
        can_commit,
    })
}
