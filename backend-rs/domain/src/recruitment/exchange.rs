use super::*;
use chrono::{DateTime, Utc};
pub const SCHEMA: &str = "yuanhub.recruitment.v1";
pub const MAX_BYTES: usize = 5 * 1024 * 1024;
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Backup {
    pub schema: String,
    pub exported_at: DateTime<Utc>,
    pub source_account: Option<Source>,
    pub game: String,
    pub archive_revision: i64,
    pub baseline: i64,
    #[serde(deserialize_with = "nullable")]
    pub current_pool_id: Option<String>,
    pub pools: Vec<Pool>,
    pub temporary_agents: Vec<Temporary>,
    pub events: Vec<Event>,
    pub batches: Vec<Batch>,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub account_id: String,
}
fn refresh(original: &mut Snapshot, latest: Snapshot) {
    original.up_agents = latest.up_agents;
    original.allow_custom_up = latest.allow_custom_up;
    original.allow_cumulative_choice = latest.allow_cumulative_choice;
}
fn id(s: &str) -> Result<()> {
    if !valid(s) {
        return Err(invalid("备份ID格式不正确"));
    }
    Ok(())
}
fn unique<'a>(ids: impl Iterator<Item = &'a String>) -> Result<HashSet<&'a String>> {
    let mut set = HashSet::new();
    for v in ids {
        id(v)?;
        if !set.insert(v) {
            return Err(invalid("备份稳定ID重复"));
        }
    }
    Ok(set)
}
fn text(t: &str) -> Result<()> {
    if t.trim().is_empty() || len(t) > 128 {
        return Err(invalid("备份文本为空或超过长度上限"));
    }
    Ok(())
}
fn snapshot(p: &Snapshot, g: &str) -> Result<()> {
    text(&p.name)?;
    if p.game != g {
        return Err(invalid("卡池快照游戏与备份不一致"));
    }
    if let Some(v) = &p.catalog_pool_id {
        id(v)?
    }
    if p.start_date
        .as_ref()
        .zip(p.end_date.as_ref())
        .is_some_and(|(a, b)| a > b)
    {
        return Err(invalid("卡池日期范围不正确"));
    }
    if !matches!(
        p.up_status.as_str(),
        "verified" | "partial" | "selection" | "unknown"
    ) {
        return Err(invalid("卡池UP状态不正确"));
    }
    unique(p.up_agent_ids.iter())?;
    if p.up_agent_ids
        .len()
        .max(p.up_agent_names.len())
        .max(p.unmapped_up_agent_names.len())
        > 1000
    {
        return Err(invalid("UP名单过长"));
    }
    unique(p.up_agents.iter().map(|x| &x.id))?;
    if p.up_agents.len() > 1000 {
        return Err(invalid("UP槽名单过长"));
    }
    for s in &p.up_agents {
        text(&s.name)?;
        if let Some(op) = &s.operator_id {
            id(op)?
        }
    }
    for v in p
        .up_agent_names
        .iter()
        .chain(&p.unmapped_up_agent_names)
        .chain(&p.catalog_revision)
        .chain(&p.pool_type)
    {
        text(v)?
    }
    Ok(())
}
fn instant(t: &str) -> Result<DateTime<Utc>> {
    t.parse().map_err(|_| invalid("时间不正确"))
}
fn metadata(
    deleted: Option<&str>,
    rev: Option<i64>,
    created: &str,
    max: i64,
    batch: Option<&str>,
    at: Option<&str>,
) -> Result<()> {
    if deleted.is_some() != rev.is_some() {
        return Err(invalid("删除时间和版本须同时提供"));
    }
    if let Some(d) = deleted
        && (instant(d)? < instant(created)? || rev.is_none_or(|n| !(0..=max).contains(&n)))
    {
        return Err(invalid("删除标记不正确"));
    }
    if batch.is_some() != at.is_some() {
        return Err(invalid("导入元信息须同时提供"));
    }
    if let Some(v) = batch {
        id(v)?
    }
    Ok(())
}
impl Backup {
    pub fn export(
        mut a: Archive,
        events: Vec<Event>,
        batches: Vec<Batch>,
        catalog: &catalog::Catalog,
        now: DateTime<Utc>,
    ) -> Result<Self> {
        let projected = catalog.project(a.pools.clone(), None);
        for (p, x) in a.pools.iter_mut().zip(projected) {
            refresh(&mut p.snapshot, x.snapshot);
            if let (Some(old), Some(new)) = (&mut p.mapped_snapshot, x.mapped_snapshot) {
                refresh(old, new)
            }
        }
        let doc = Self::from_archive(a, events, batches, now)?;
        if digest::byte_size(&doc)? > MAX_BYTES {
            return Err(invalid("完整备份超过5MiB，不能导出无法恢复的文件"));
        }
        Ok(doc)
    }
    /// Sync hashes immutable stored snapshots at the epoch, without display projection.
    pub fn stored(a: Archive, events: Vec<Event>, batches: Vec<Batch>) -> Self {
        Self::assemble(a, events, batches, DateTime::<Utc>::UNIX_EPOCH)
    }
    pub fn hub(a: Archive, events: Vec<Event>, batches: Vec<Batch>) -> Result<Self> {
        let doc = Self::from_archive(a, events, batches, DateTime::<Utc>::UNIX_EPOCH)?;
        if digest::byte_size(&doc)? > MAX_BYTES {
            return Err(err(413, "sync_too_large", "同步内容超限，不能截断处理"));
        }
        Ok(doc)
    }
    fn from_archive(
        a: Archive,
        events: Vec<Event>,
        batches: Vec<Batch>,
        now: DateTime<Utc>,
    ) -> Result<Self> {
        let doc = Self::assemble(a, events, batches, now);
        doc.validate()?;
        Ok(doc)
    }
    fn assemble(
        mut a: Archive,
        events: Vec<Event>,
        batches: Vec<Batch>,
        now: DateTime<Utc>,
    ) -> Self {
        for pool in &mut a.pools {
            pool.select(pool.choices());
        }
        Self {
            schema: SCHEMA.into(),
            exported_at: now,
            source_account: Some(Source {
                account_id: a.account_id,
            }),
            game: a.game_snapshot,
            archive_revision: a.archive_revision,
            baseline: a.baseline,
            current_pool_id: a.current_pool_id,
            pools: a.pools,
            temporary_agents: a.temporary_agents,
            events,
            batches,
        }
    }
    pub fn validate(&self) -> Result<()> {
        use mutation::count;
        if self.schema != SCHEMA {
            return Err(invalid("不支持的招募备份版本"));
        }
        if game(&self.game).is_err() {
            return Err(invalid("备份游戏不正确"));
        }
        if let Some(a) = &self.source_account {
            id(&a.account_id)?
        }
        if !(0..i64::MAX).contains(&self.archive_revision) {
            return Err(invalid("源档案版本不正确"));
        }
        count(self.baseline, "baseline", false)?;
        if self.pools.len() > 500
            || self.temporary_agents.len() > 1000
            || self.events.len().max(self.batches.len()) > 20000
        {
            return Err(invalid(
                "备份超过卡池/临时密探/20000条记录上限，整包不能导入",
            ));
        }
        let pools = unique(self.pools.iter().map(|x| &x.pool_id))?;
        let agents = unique(self.temporary_agents.iter().map(|x| &x.agent_id))?;
        unique(self.events.iter().map(|x| &x.event_id))?;
        unique(self.batches.iter().map(|x| &x.batch_id))?;
        if self
            .current_pool_id
            .as_ref()
            .is_some_and(|v| !pools.contains(v))
        {
            return Err(invalid("当前卡池引用不存在"));
        }
        for p in &self.pools {
            snapshot(&p.snapshot, &self.game)?;
            let wishes = &p.wish_agent_ids;
            if !wishes.is_empty() && (wishes.len() != 2 || wishes[0] == wishes[1]) {
                return Err(invalid("心愿密探必须为两位不同的绝密密探"));
            }
            let choices = p.choices();
            if choices.len() > 3 {
                return Err(invalid("累抽自选最多3位"));
            }
            for s in wishes.iter().chain(&choices) {
                id(s)?
            }
            if !p.cumulative_choice_agent_ids.is_empty()
                && p.cumulative_choice_agent_id.is_some()
                && p.cumulative_choice_agent_id.as_ref() != choices.first()
            {
                return Err(invalid("累抽自选兼容字段须与列表第一位一致"));
            }
            if let Some(n) = p.progress {
                count(n, "progress", false)?;
            }
            if let Some(m) = &p.mapped_snapshot {
                snapshot(m, &self.game)?;
                if p.snapshot.catalog_pool_id.is_some() || m.catalog_pool_id.is_none() {
                    return Err(invalid("卡池映射关系不正确"));
                }
            }
        }
        for t in &self.temporary_agents {
            if !t.agent_id.starts_with("tmp_") {
                return Err(invalid("临时密探ID必须以tmp_开头"));
            }
            text(&t.name)?;
            if t.mapped_agent_id.is_some() != t.mapped_name.is_some() {
                return Err(invalid("密探映射ID和名称须同时提供"));
            }
            if let Some(v) = &t.mapped_agent_id {
                id(v)?;
                if v.starts_with("tmp_") {
                    return Err(invalid("临时密探不能映射到另一临时密探"));
                }
            }
            if let Some(n) = &t.mapped_name {
                text(n)?
            }
        }
        let mut batches = HashMap::new();
        for b in &self.batches {
            if !pools.contains(&b.pool_id) {
                return Err(invalid("批次引用的卡池不存在"));
            }
            count(b.total_pull_count, "total_pull_count", false)?;
            metadata(
                b.deleted_at.as_deref(),
                b.deleted_revision,
                &b.created_at,
                self.archive_revision,
                b.import_batch_id.as_deref(),
                b.imported_at.as_deref(),
            )?;
            batches.insert(&b.batch_id, (b, 0i64));
        }
        let mut orders = HashSet::new();
        for e in &self.events {
            if !orders.insert(e.sort_order) {
                return Err(invalid("记录顺序不能重复"));
            }
            if !pools.contains(&e.pool_id) {
                return Err(invalid("记录引用的卡池不存在"));
            }
            if !(1..=i64::MAX - 20001).contains(&e.sort_order) {
                return Err(invalid("记录顺序超出范围"));
            }
            snapshot(&e.pool_snapshot, &self.game)?;
            let a = &e.agent_snapshot;
            id(&a.agent_id)?;
            text(&a.name)?;
            if !matches!(a.rarity, 4 | 5) {
                return Err(invalid("备份记录只能包含4星或5星密探"));
            }
            if a.rarity == 4 && e.pull_span.is_some() {
                return Err(invalid("4星记录不能包含绝密出货抽数"));
            }
            if a.temporary && !agents.contains(&a.agent_id) {
                return Err(invalid("记录引用的临时密探不存在"));
            }
            if !a.temporary && a.agent_id.starts_with("tmp_") {
                return Err(invalid("临时密探快照标记不正确"));
            }
            if let Some(v) = &a.catalog_revision {
                text(v)?
            }
            if let Some(n) = e.pull_span {
                count(n, "pull_span", true)?;
            }
            if !matches!(e.up_status.as_str(), "up" | "non_up" | "unknown") {
                return Err(invalid("记录UP状态不正确"));
            }
            if e.note.as_ref().is_some_and(|n| len(n) > 1000) {
                return Err(invalid("备注超过1000字上限"));
            }
            text(&e.source)?;
            if instant(&e.updated_at)? < instant(&e.created_at)? {
                return Err(invalid("记录更新时间早于创建时间"));
            }
            metadata(
                e.deleted_at.as_deref(),
                e.deleted_revision,
                &e.created_at,
                self.archive_revision,
                e.import_batch_id.as_deref(),
                e.imported_at.as_deref(),
            )?;
            if let Some(d) = &e.deleted_at
                && instant(d)? > instant(&e.updated_at)?
            {
                return Err(invalid("删除时间晚于记录更新时间"));
            }
            if let Some(id) = &e.batch_id {
                let (b, n) = batches
                    .get_mut(id)
                    .ok_or_else(|| invalid("记录引用的批次不存在"))?;
                if b.pool_id != e.pool_id {
                    return Err(invalid("记录与批次所属卡池不一致"));
                }
                if e.deleted_at.is_none() {
                    if b.deleted_at.is_some() {
                        return Err(invalid("已删除批次不能包含有效记录"));
                    }
                    *n += e.pull_span.unwrap_or(0)
                }
            }
        }
        if batches.values().any(|(b, n)| *n > b.total_pull_count) {
            return Err(invalid("批次内已知间隔之和超出总抽数"));
        }
        Ok(())
    }
}

impl Backup {
    pub fn total(&self) -> i64 {
        self.baseline
            + self.pools.iter().filter_map(|p| p.progress).sum::<i64>()
            + self
                .events
                .iter()
                .filter(|e| e.deleted_at.is_none() && e.batch_id.is_none())
                .filter_map(|e| e.pull_span)
                .sum::<i64>()
            + self
                .batches
                .iter()
                .filter(|b| b.deleted_at.is_none())
                .map(|b| b.total_pull_count)
                .sum::<i64>()
    }

    // Stored rows have permissive defaults. Require the explicit fields and exact shape at the wire boundary.
    pub fn read(mut node: Value) -> Result<Self> {
        if digest::byte_size(&node)? > MAX_BYTES {
            return Err(invalid("备份超过5MiB上限，请拆分整理后重试"));
        }
        if !node["source_account"].is_null() && !node["source_account"]["account_id"].is_string() {
            return Err(invalid("source_account.account_id必须为字符串"));
        }
        tokens(&node)?;
        if !node.is_object() {
            return Err(invalid("请求必须是JSON对象"));
        }
        for key in ["events", "batches"] {
            for row in node
                .get_mut(key)
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                if key == "events"
                    && ["pull_span", "up_status", "source", "updated_at"]
                        .iter()
                        .any(|k| row.get(k).is_none())
                {
                    return Err(malformed());
                }
                for field in ["created_at", "updated_at", "deleted_at", "imported_at"] {
                    if let Some(t) = row[field].as_str() {
                        row[field] = json!(instant(t)?)
                    }
                }
            }
        }
        let doc: Self = serde_json::from_value(node.clone()).map_err(|_| malformed())?;
        fn shape(input: &Value, typed: &Value) -> Result<()> {
            if let Some(o) = input.as_object() {
                for (key, v) in o {
                    shape(v, typed.get(key).ok_or_else(malformed)?)?
                }
            } else if let Some(a) = input.as_array() {
                for (i, v) in a.iter().enumerate() {
                    shape(v, &typed[i])?
                }
            }
            Ok(())
        }
        shape(&node, &json!(doc))?;
        doc.validate()?;
        for p in node["pools"].as_array().ok_or_else(malformed)? {
            if p.get("progress").is_none() {
                return Err(invalid("卡池进度必须显式填写，未知时为null"));
            }
            if let Some(ids) = p.get("cumulative_choice_agent_ids")
                && let Some(first) = p.get("cumulative_choice_agent_id")
                && first != &ids[0]
            {
                return Err(invalid("累抽自选兼容字段须与列表第一位一致"));
            }
        }
        if node["events"]
            .as_array()
            .ok_or_else(malformed)?
            .iter()
            .any(|e| e["agent_snapshot"].get("rarity").is_none())
        {
            return Err(invalid("密探快照必须记录稀有度"));
        }
        Ok(doc)
    }
}
