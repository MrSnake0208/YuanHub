use super::*;
use catalog::Catalog;
use indexmap::IndexMap;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub account_id: String,
    pub expected_revision: i64,
    pub request_id: String,
    pub operation: String,
    pub data: Value,
}
impl Command {
    pub fn parse(v: Value) -> Result<Self> {
        if !v.is_object() {
            return Err(invalid("请求必须是JSON对象"));
        }
        tokens(&v)?;
        let c: Self = serde_json::from_value(v).map_err(|_| malformed())?;
        if !(0..i64::MAX).contains(&c.expected_revision) || !valid(&c.request_id) {
            return Err(invalid("档案版本或请求ID格式不正确"));
        }
        Ok(c)
    }
    pub fn action(self) -> Result<Action> {
        if !self.data.is_object() {
            return Err(invalid("操作数据必须是对象"));
        }
        match self.operation.as_str() {
            "temporary_agent_create" | "pool_map" | "agent_map" => {
                return Err(invalid("卡池及UP占位密探只能由管理员管理"));
            }
            "pool_create" if self.data.get("progress").is_none() => {
                return Err(invalid("请明确提供初始进度；未知时填写null"));
            }
            "pool_create" | "set_current_pool" | "progress_set" | "pool_records_save"
            | "baseline_set" | "event_create" | "batch_create" | "event_update"
            | "event_delete" | "event_restore" | "event_reorder" | "batch_delete"
            | "batch_restore" => {}
            _ => return Err(invalid("不支持该操作")),
        }
        let tail = self.data.get("tail_progress").is_some();
        let tagged = Value::Object(
            [
                ("op".to_owned(), Value::String(self.operation)),
                ("data".to_owned(), self.data),
            ]
            .into_iter()
            .collect(),
        );
        let action: Action = serde_json::from_value(tagged).map_err(|_| malformed())?;
        Ok(match action {
            Action::EventCreate(mut x) => {
                x.has_tail = tail;
                Action::EventCreate(x)
            }
            Action::BatchCreate(mut x) => {
                x.has_tail = tail;
                Action::BatchCreate(x)
            }
            x => x,
        })
    }
}
#[derive(Deserialize)]
#[serde(
    tag = "op",
    content = "data",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Action {
    PoolCreate {
        pool_id: Option<String>,
        catalog_pool_id: Option<String>,
        name: Option<String>,
        progress: Option<i64>,
    },
    SetCurrentPool {
        pool_id: String,
    },
    ProgressSet {
        pool_id: String,
        #[serde(deserialize_with = "nullable")]
        progress: Option<i64>,
    },
    BaselineSet {
        baseline: i64,
    },
    PoolRecordsSave(Save),
    EventCreate(Create),
    BatchCreate(Bulk),
    EventUpdate {
        event_id: String,
        entry: Entry,
    },
    EventDelete {
        event_id: String,
    },
    EventRestore {
        event_id: String,
    },
    EventReorder {
        pool_id: String,
        event_ids: Vec<String>,
    },
    BatchDelete {
        batch_id: String,
        confirm_total_pull_count: Option<i64>,
    },
    BatchRestore {
        batch_id: String,
        confirm_total_pull_count: Option<i64>,
    },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    agent_id: String,
    #[serde(deserialize_with = "nullable")]
    pull_span: Option<i64>,
    event_id: Option<String>,
    #[serde(default = "unknown")]
    up_status: String,
    acquired_date: Option<String>,
    note: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Save {
    pool_id: String,
    entries: Vec<Entry>,
    #[serde(default)]
    deleted_event_ids: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    remaining_pulls: Option<i32>,
    ordered_event_ids: Option<Vec<String>>,
    wish_agent_ids: Option<Vec<String>>,
    cumulative_choice_agent_id: Option<String>,
    cumulative_choice_agent_ids: Option<Vec<String>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Create {
    pool_id: String,
    mode: String,
    entries: Vec<Entry>,
    tail_progress: Option<i64>,
    #[serde(default)]
    extract_from_baseline: bool,
    #[serde(skip)]
    has_tail: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bulk {
    pool_id: String,
    mode: String,
    total_pull_count: i64,
    entries: Vec<Entry>,
    tail_progress: Option<i64>,
    batch_id: Option<String>,
    #[serde(default)]
    extract_from_baseline: bool,
    #[serde(skip)]
    has_tail: bool,
}
#[derive(Default)]
pub struct Selection<'a> {
    pub events: Vec<&'a str>,
    pub batch: Option<&'a str>,
    pub order: Option<&'a str>,
    pub adjust: bool,
}
impl Action {
    fn pool(&self) -> Option<&str> {
        match self {
            Self::SetCurrentPool { pool_id } | Self::ProgressSet { pool_id, .. } => Some(pool_id),
            Self::PoolRecordsSave(x) => Some(&x.pool_id),
            Self::EventCreate(x) => Some(&x.pool_id),
            Self::BatchCreate(x) => Some(&x.pool_id),
            _ => None,
        }
    }
    pub fn selection(&self) -> Result<Selection<'_>> {
        use Action::*;
        let mut q = Selection::default();
        let entries = match self {
            EventUpdate { event_id, .. } | EventDelete { event_id } | EventRestore { event_id } => {
                q.events.push(event_id.as_str());
                q.adjust = true;
                None
            }
            EventReorder { pool_id, event_ids } => {
                order_ids(event_ids, false)?;
                q.order = Some(pool_id.as_str());
                None
            }
            BatchDelete { batch_id, .. } | BatchRestore { batch_id, .. } => {
                q.batch = Some(batch_id.as_str());
                None
            }
            PoolRecordsSave(x) => {
                if x.entries.len() > 120
                    || x.deleted_event_ids.len() > 120
                    || x.remaining_pulls.is_some_and(|n| !(1..=40).contains(&n))
                {
                    return Err(invalid("剩余抽数须为1–40，每次最多维护120条出货记录"));
                }
                if let Some(ids) = &x.ordered_event_ids {
                    order_ids(ids, true)?;
                    q.order = Some(&x.pool_id)
                }
                q.events
                    .extend(x.deleted_event_ids.iter().map(String::as_str));
                q.adjust = true;
                Some(&x.entries)
            }
            EventCreate(x) => Some(&x.entries),
            BatchCreate(x) => {
                q.batch = x.batch_id.as_deref();
                Some(&x.entries)
            }
            _ => None,
        };
        if let Some(a) = entries {
            if a.len() > 120 {
                return Err(invalid("每次请填写1至120条密探结果"));
            }
            q.events
                .extend(a.iter().filter_map(|e| e.event_id.as_deref()))
        }
        Ok(q)
    }
}
fn order_ids(ids: &[String], saving: bool) -> Result<()> {
    if ids.len() > 20000 || ids.iter().collect::<HashSet<_>>().len() != ids.len() {
        return Err(invalid(if saving {
            "排序ID不能重复，最多20000条"
        } else {
            "重排ID不能重复，最多20000条"
        }));
    }
    if saving && ids.iter().any(|id| !valid(id)) {
        return Err(invalid("记录ID格式不正确"));
    }
    Ok(())
}
pub(super) fn count(n: i64, field: &str, positive: bool) -> Result<i64> {
    if !(i64::from(positive)..=1_000_000_000).contains(&n) {
        return Err(invalid(format!("{field} 抽数超出允许范围")));
    }
    Ok(n)
}
fn new_id(id: Option<String>, kind: &str) -> Result<String> {
    let id = id.unwrap_or_else(|| format!("{kind}_{}", uuid::Uuid::new_v4()));
    if valid(&id) {
        Ok(id)
    } else {
        Err(invalid("记录ID格式不正确"))
    }
}
fn duplicate(kind: &str) -> Error {
    err(
        409,
        &format!("recruitment_{kind}_id_conflict"),
        format!("该记录ID已存在（{kind}）"),
    )
}
fn agent(c: &Catalog, g: &str, p: &Snapshot, id: &str) -> Result<Agent> {
    let Some(slot) = p
        .up_agents
        .iter()
        .find(|x| x.id == id || x.active && x.operator_id.as_deref() == Some(id))
    else {
        return c.operator(g, id);
    };
    if !slot.active {
        return Err(invalid("该UP密探已退役，不能新增选择"));
    }
    Ok(Agent {
        agent_id: slot.id.clone(),
        name: slot.name.clone(),
        temporary: false,
        catalog_revision: p.catalog_revision.clone(),
        rarity: slot
            .operator_id
            .as_ref()
            .and_then(|x| c.operator(g, x).ok())
            .map_or(5, |x| x.rarity),
    })
}
fn edit(event: &mut Event, input: Entry, now: &str) -> Result<()> {
    if let Some(n) = input.pull_span {
        count(n, "pull_span", true)?;
    }
    if !matches!(input.up_status.as_str(), "up" | "non_up" | "unknown") {
        return Err(invalid("UP状态只允许up、non_up或unknown"));
    }
    if input.note.as_ref().is_some_and(|x| len(x) > 1000) {
        return Err(invalid("备注不能超过1000个字符"));
    }
    if event.agent_snapshot.rarity == 4 && input.pull_span.is_some() {
        return Err(invalid("4星仅统计获得次数，不能填写绝密出货抽数"));
    }
    event.note = input
        .note
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty());
    event.pull_span = input.pull_span;
    event.up_status = input.up_status;
    event.acquired_date = input.acquired_date;
    event.updated_at = now.into();
    Ok(())
}
#[derive(Default)]
pub struct Records {
    pub events: IndexMap<String, Event>,
    pub batches: IndexMap<String, Batch>,
    pub changed: HashSet<String>,
    pub inserted: HashSet<String>,
    pub changed_batches: HashSet<String>,
    pub new_batch: Option<String>,
}
impl Archive {
    fn pool(&self, id: &str) -> Result<&Pool> {
        self.pools
            .iter()
            .find(|x| x.pool_id == id)
            .ok_or_else(|| missing("pool"))
    }
    fn pool_mut(&mut self, id: &str) -> Result<&mut Pool> {
        self.pools
            .iter_mut()
            .find(|x| x.pool_id == id)
            .ok_or_else(|| missing("pool"))
    }
    pub fn apply(
        &mut self,
        c: &Catalog,
        cmd: Action,
        rows: &mut Records,
        now: &str,
    ) -> Result<Receipt> {
        use Action::*;
        cmd.selection()?;
        if let Some(id) = cmd.pool()
            && self.pool(id).is_err()
        {
            if self.pools.len() >= 500 {
                return Err(invalid("卡池档案已达500个上限"));
            }
            let p = c
                .project(self.pools.clone(), Some(&self.game_snapshot))
                .into_iter()
                .find(|x| x.pool_id == id)
                .ok_or_else(|| missing("pool"))?;
            self.pools.push(p);
            self.current_pool_id.get_or_insert_with(|| id.into());
        }
        let mut result = Receipt {
            archive_revision: self.archive_revision + 1,
            ..Default::default()
        };
        let restoring = matches!(cmd, EventRestore { .. } | BatchRestore { .. });
        match cmd {
            PoolCreate {
                pool_id,
                catalog_pool_id,
                name,
                progress,
            } => {
                if let Some(n) = progress {
                    count(n, "progress", false)?;
                }
                if self.pools.len() >= 500 {
                    return Err(invalid("卡池档案已达500个上限"));
                }
                let id = new_id(pool_id, "pool")?;
                if self.pool(&id).is_ok() {
                    return Err(duplicate("pool"));
                }
                if name.is_some() {
                    return Err(invalid("卡池只能由管理员配置，请选择公共卡池"));
                }
                let cat = catalog_pool_id.ok_or_else(|| invalid("请选择管理员配置的公共卡池"))?;
                let p = c.snapshot(&self.game_snapshot, &cat, true)?;
                if self
                    .pools
                    .iter()
                    .any(|x| x.view().catalog_pool_id.as_ref() == Some(&cat))
                {
                    return Err(invalid(
                        "该公共卡池已关联个人卡池，请维护已有卡池，不能重复创建",
                    ));
                }
                self.pools.push(Pool::new(id.clone(), p, progress));
                self.current_pool_id.get_or_insert(id.clone());
                result.pool_id = Some(id)
            }
            SetCurrentPool { pool_id } => {
                self.current_pool_id = Some(pool_id.clone());
                result.pool_id = Some(pool_id)
            }
            ProgressSet { pool_id, progress } => {
                self.pool_mut(&pool_id)?.progress =
                    progress.map(|n| count(n, "progress", false)).transpose()?
            }
            BaselineSet { baseline } => self.baseline = count(baseline, "baseline", false)?,
            EventCreate(x) => self.create(c, x, None, rows, now, &mut result)?,
            BatchCreate(x) => {
                let total = count(x.total_pull_count, "total_pull_count", true)?;
                let id = new_id(x.batch_id, "batch")?;
                if rows.batches.contains_key(&id) {
                    return Err(duplicate("batch"));
                }
                self.create(
                    c,
                    Create {
                        pool_id: x.pool_id,
                        mode: x.mode,
                        entries: x.entries,
                        tail_progress: x.tail_progress,
                        extract_from_baseline: x.extract_from_baseline,
                        has_tail: x.has_tail,
                    },
                    Some((id, total)),
                    rows,
                    now,
                    &mut result,
                )?
            }
            EventUpdate { event_id, entry } => {
                if entry.event_id.as_ref().is_some_and(|id| id != &event_id) {
                    return Err(invalid("不能修改记录ID"));
                }
                let batch = rows.update(self, c, &event_id, entry, now)?;
                if let Some(b) = batch {
                    rows.check_batch(&b, false)?
                }
                result.event_ids.push(event_id)
            }
            EventDelete { event_id } | EventRestore { event_id } => {
                let e = rows.events.get(&event_id).ok_or_else(|| missing("event"))?;
                if restoring
                    && (e.deleted_at.is_none() || e.deleted_revision != Some(self.archive_revision))
                {
                    return Err(conflict("撤销已过期，请重新读取档案"));
                }
                if !restoring && e.deleted_at.is_some() {
                    return Err(missing("event"));
                }
                rows.toggle(&event_id, restoring, now, result.archive_revision)?;

                result.event_ids.push(event_id)
            }
            BatchDelete {
                batch_id,
                confirm_total_pull_count,
            }
            | BatchRestore {
                batch_id,
                confirm_total_pull_count,
            } => {
                let b = rows
                    .batches
                    .get_mut(&batch_id)
                    .ok_or_else(|| missing("batch"))?;
                if restoring {
                    if b.deleted_at.is_none() || b.deleted_revision != Some(self.archive_revision) {
                        return Err(conflict("批次撤销已过期，请重新读取档案"));
                    }
                } else {
                    if b.deleted_at.is_some() {
                        return Err(missing("batch"));
                    }
                    if confirm_total_pull_count != Some(b.total_pull_count) {
                        return Err(invalid("删除前请确认当前批次总抽数"));
                    }
                }
                for e in rows.events.values_mut().filter(|e| {
                    e.batch_id.as_ref() == Some(&batch_id)
                        && if restoring {
                            e.deleted_revision == b.deleted_revision
                        } else {
                            e.deleted_at.is_none()
                        }
                }) {
                    e.deleted_at = (!restoring).then(|| now.into());
                    e.deleted_revision = (!restoring).then_some(result.archive_revision);
                    e.updated_at = now.into();
                    rows.changed.insert(e.event_id.clone());
                    result.event_ids.push(e.event_id.clone())
                }
                b.deleted_at = (!restoring).then(|| now.into());
                b.deleted_revision = (!restoring).then_some(result.archive_revision);
                rows.changed_batches.insert(batch_id.clone());
                result.batch_id = Some(batch_id)
            }
            EventReorder { pool_id, event_ids } => {
                self.pool(&pool_id)?;
                rows.order(&pool_id, &event_ids, false, now)?;
                result.event_ids = event_ids
            }
            PoolRecordsSave(x) => self.save(c, x, rows, now, &mut result)?,
        }
        self.archive_revision = result.archive_revision;
        self.updated_at = now.into();
        Ok(result)
    }

    fn create(
        &mut self,
        c: &Catalog,
        x: Create,
        batch: Option<(String, i64)>,
        rows: &mut Records,
        now: &str,
        out: &mut Receipt,
    ) -> Result<()> {
        let ids = self.add(c, &x.pool_id, x.entries, rows, now)?;
        let mut sum = 0;
        let mut gold = vec![];
        for id in &ids {
            let e = rows.events.get_mut(id).ok_or_else(storage)?;
            e.batch_id = batch.as_ref().map(|b| b.0.clone());
            sum += e.pull_span.unwrap_or(0);
            if e.agent_snapshot.rarity == 5 {
                gold.push(e.pull_span)
            }
        }
        if batch.as_ref().is_some_and(|b| sum > b.1) {
            return Err(invalid("已知间隔之和超出批次总抽数，请核对记录"));
        }
        if !matches!(x.mode.as_str(), "current" | "historical")
            || x.mode == "current" && x.extract_from_baseline
        {
            return Err(invalid(
                "请选择当前出货或历史补录；只有历史补录可从基准拆出",
            ));
        }
        if x.mode == "current" && !gold.is_empty() {
            let p = self.pool_mut(&x.pool_id)?;
            let prog = p
                .progress
                .ok_or_else(|| invalid("当前进度未知，请先校准进度或改用历史补录"))?;
            if let Some((_, n)) = &batch {
                if *n <= prog {
                    return Err(invalid("批次抽数必须大于已记录的当前进度"));
                }
            } else if gold.iter().any(Option::is_none) || gold[0] <= Some(prog) {
                return Err(invalid(
                    "当前出货须填写确切间隔，首条抽数必须大于已记录进度",
                ));
            }
            if !x.has_tail {
                return Err(invalid("请提供出货后的尾抽进度；未知时填写null"));
            }
            p.progress = x
                .tail_progress
                .map(|n| count(n, "tail_progress", false))
                .transpose()?;
        }
        if x.extract_from_baseline {
            if batch.is_none() && gold.iter().any(Option::is_none) {
                return Err(invalid("未知间隔不能从历史基准中拆出，请先确认抽数"));
            }
            let n = batch.as_ref().map_or(sum, |b| b.1);
            if n <= 0 || self.baseline < n {
                return Err(invalid("历史基准余额不足，无法拆出这次已知抽数"));
            }
            self.baseline -= n
        }
        if let Some((id, n)) = batch {
            rows.new_batch = Some(id.clone());
            rows.batches.insert(
                id.clone(),
                Batch {
                    batch_id: id.clone(),
                    pool_id: x.pool_id.clone(),
                    total_pull_count: n,
                    created_at: now.into(),
                    deleted_at: None,
                    deleted_revision: None,
                    import_batch_id: None,
                    imported_at: None,
                },
            );
            out.batch_id = Some(id)
        }
        out.event_ids = ids;
        out.pool_id = Some(x.pool_id);
        Ok(())
    }
    fn add(
        &mut self,
        c: &Catalog,
        pool: &str,
        entries: Vec<Entry>,
        rows: &mut Records,
        now: &str,
    ) -> Result<Vec<String>> {
        let p = self.pool(pool)?;
        if p.snapshot.catalog_pool_id.is_none() {
            return Err(invalid(
                "旧临时卡池仅支持维护已有记录，请选择管理员卡池新增",
            ));
        }
        let snap = c.personal(p, true)?;
        if !(1..=120).contains(&entries.len()) {
            return Err(invalid("每次请填写1至120条密探结果"));
        }
        let mut ids = vec![];
        for mut x in entries {
            let id = new_id(x.event_id.take(), "event")?;
            if rows.events.contains_key(&id) {
                return Err(duplicate("event"));
            }
            let mut e = Event {
                event_id: id.clone(),
                pool_id: pool.into(),
                pool_snapshot: snap.clone(),
                agent_snapshot: agent(c, &self.game_snapshot, &snap, &x.agent_id)?,
                pull_span: None,
                sort_order: self.next_event_order,
                up_status: unknown(),
                acquired_date: None,
                note: None,
                source: manual(),
                batch_id: None,
                created_at: now.into(),
                updated_at: now.into(),
                deleted_at: None,
                deleted_revision: None,
                import_batch_id: None,
                imported_at: None,
                batch_count_deducted: false,
            };
            edit(&mut e, x, now)?;
            self.next_event_order = self.next_event_order.checked_add(1).ok_or_else(stale)?;
            rows.events.insert(id.clone(), e);
            rows.inserted.insert(id.clone());
            ids.push(id)
        }
        Ok(ids)
    }
    fn save(
        &mut self,
        c: &Catalog,
        x: Save,
        rows: &mut Records,
        now: &str,
        out: &mut Receipt,
    ) -> Result<()> {
        let game = self.game_snapshot.clone();
        let p = self.pool_mut(&x.pool_id)?;
        let choice =
            x.cumulative_choice_agent_id.is_some() || x.cumulative_choice_agent_ids.is_some();
        if choice {
            let old = p.choices();
            let ids = if let Some(ids) = x.cumulative_choice_agent_ids {
                if x.cumulative_choice_agent_id.is_some()
                    && ids.first() != x.cumulative_choice_agent_id.as_ref()
                {
                    return Err(invalid("累抽自选兼容字段须与列表第一位一致"));
                }
                ids
            } else {
                x.cumulative_choice_agent_id
                    .into_iter()
                    .filter(|x| !x.is_empty())
                    .chain(old.iter().skip(1).cloned())
                    .collect()
            };
            for id in &ids {
                if id.trim().is_empty() {
                    return Err(invalid("累抽自选密探ID不能为空"));
                }
                if c.operator(&game, id)?.rarity != 5 {
                    return Err(invalid("累抽自选只能选择当前游戏的绝密密探"));
                }
            }
            if !ids.is_empty() && !c.personal(p, true)?.allow_cumulative_choice {
                let mut iter = old.iter();
                if !ids.iter().all(|x| iter.any(|v| x == v)) {
                    return Err(invalid("该卡池未开放累抽自选"));
                }
            }
            p.select(ids)
        }
        if let Some(ids) = x.wish_agent_ids.as_ref() {
            if !c.personal(p, true)?.allow_custom_up {
                return Err(invalid("该卡池未开放自选心愿UP"));
            }
            if ids.len() != 2 || ids[0] == ids[1] {
                return Err(invalid("请选择两位不同的心愿密探"));
            }
            for id in ids {
                if c.operator(&game, id)?.rarity != 5 {
                    return Err(invalid("心愿密探只能选择当前游戏的绝密密探"));
                }
            }
            p.wish_agent_ids.clone_from(ids);
            p.set_view(c.personal(p, true)?)
        }
        if let Some(n) = x.remaining_pulls {
            p.progress = Some(40 - i64::from(n))
        } else if x.entries.is_empty()
            && x.deleted_event_ids.is_empty()
            && x.ordered_event_ids.is_none()
            && x.wish_agent_ids.is_none()
            && !choice
        {
            return Err(invalid("请修改出货记录、顺序或填写保底进度后保存"));
        }
        let mut seen = HashSet::new();
        let mut new = vec![];
        for entry in x.entries {
            let id = entry
                .event_id
                .clone()
                .ok_or_else(|| invalid("每条出货须提供稳定ID"))?;
            check_id(&mut seen, &id)?;
            if let Some(old) = rows.events.get(&id) {
                if old.pool_id != x.pool_id || old.deleted_at.is_some() {
                    return Err(invalid("不能修改其他池或已删除的出货"));
                }
                if let Some(b) = rows.update(self, c, &id, entry, now)? {
                    rows.changed_batches.insert(b);
                }
                out.event_ids.push(id)
            } else {
                new.push(entry)
            }
        }
        if !new.is_empty() {
            out.event_ids
                .extend(self.add(c, &x.pool_id, new, rows, now)?)
        }
        for id in x.deleted_event_ids {
            check_id(&mut seen, &id)?;
            let e = rows
                .events
                .get(&id)
                .filter(|e| e.deleted_at.is_none())
                .ok_or_else(|| missing("event"))?;
            if e.pool_id != x.pool_id {
                return Err(invalid("不能删除其他卡池的出货"));
            }
            rows.toggle(&id, false, now, out.archive_revision)?;
        }
        if let Some(ids) = x.ordered_event_ids {
            rows.order(&x.pool_id, &ids, true, now)?
        }
        for id in &rows.changed_batches {
            rows.check_batch(id, true)?
        }
        out.pool_id = Some(x.pool_id);
        Ok(())
    }
}
fn check_id(seen: &mut HashSet<String>, id: &str) -> Result<()> {
    if !valid(id) {
        return Err(invalid("记录ID格式不正确"));
    }
    if !seen.insert(id.into()) {
        return Err(invalid("记录ID不能重复，也不能同时修改和删除"));
    }
    Ok(())
}
impl Records {
    fn update(
        &mut self,
        a: &Archive,
        c: &Catalog,
        id: &str,
        x: Entry,
        now: &str,
    ) -> Result<Option<String>> {
        let e = self
            .events
            .get_mut(id)
            .filter(|e| e.deleted_at.is_none())
            .ok_or_else(|| missing("event"))?;
        if e.agent_snapshot.agent_id != x.agent_id {
            e.agent_snapshot = agent(
                c,
                &a.game_snapshot,
                &c.personal(a.pool(&e.pool_id)?, false)?,
                &x.agent_id,
            )?
        }
        edit(e, x, now)?;
        self.changed.insert(id.into());
        Ok(e.batch_id.clone())
    }
    fn toggle(&mut self, id: &str, restore: bool, now: &str, rev: i64) -> Result<()> {
        let e = self.events.get_mut(id).ok_or_else(|| missing("event"))?;
        if let Some(bid) = &e.batch_id {
            let b = self
                .batches
                .get_mut(bid)
                .filter(|b| b.deleted_at.is_none())
                .ok_or_else(|| missing("batch"))?;
            let n = e.pull_span.unwrap_or(0);
            let delta = if !restore {
                -n
            } else if e.batch_count_deducted {
                n
            } else {
                0
            };
            b.total_pull_count = count(
                b.total_pull_count.checked_add(delta).ok_or_else(stale)?,
                "批次剩余",
                false,
            )?;
            self.changed_batches.insert(bid.clone());
        }
        e.deleted_at = (!restore).then(|| now.into());
        e.deleted_revision = (!restore).then_some(rev);
        e.updated_at = now.into();
        e.batch_count_deducted = !restore && e.batch_id.is_some() && e.pull_span.is_some();
        self.changed.insert(id.into());
        Ok(())
    }
    fn check_batch(&self, id: &str, saving: bool) -> Result<()> {
        let b = self
            .batches
            .get(id)
            .filter(|x| x.deleted_at.is_none())
            .ok_or_else(|| missing("batch"))?;
        if saving {
            count(b.total_pull_count, "批次剩余", false)?;
        }
        let sum: i64 = self
            .events
            .values()
            .filter(|e| e.deleted_at.is_none() && e.batch_id.as_deref() == Some(id))
            .filter_map(|e| e.pull_span)
            .sum();
        if sum > b.total_pull_count {
            return Err(invalid(if saving {
                "已知间隔之和超出扣除已删除记录后的批次总抽数，请核对记录"
            } else {
                "已知间隔之和超出批次总抽数，请核对记录"
            }));
        }
        Ok(())
    }
    fn order(&mut self, pool: &str, ids: &[String], saving: bool, now: &str) -> Result<()> {
        let mut slots: Vec<_> = self
            .events
            .values()
            .filter(|x| x.deleted_at.is_none() && x.pool_id == pool)
            .map(|e| e.sort_order)
            .collect();
        if slots.len() != ids.len()
            || ids.iter().any(|id| {
                self.events
                    .get(id)
                    .is_none_or(|x| x.deleted_at.is_some() || x.pool_id != pool)
            })
        {
            return Err(conflict(if saving {
                "排序需要保存后本池完整有效记录（最多20000条），请重新核对"
            } else {
                "排序需要当前卡池完整有效记录，请刷新后重试"
            }));
        }
        slots.sort_unstable();
        for (id, n) in ids.iter().zip(slots) {
            let e = self.events.get_mut(id).ok_or_else(storage)?;
            if !saving || e.sort_order != n {
                e.sort_order = n;
                e.updated_at = now.into();
                self.changed.insert(id.clone());
            }
        }
        Ok(())
    }
}
