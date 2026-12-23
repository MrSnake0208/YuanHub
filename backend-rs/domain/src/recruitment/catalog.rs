use super::*;
#[derive(Deserialize)]
pub struct Operator {
    #[serde(alias = "id")]
    pub operator_id: String,
    pub games: Vec<String>,
    pub name: String,
    pub rarity: i32,
    pub catalog_version: Option<String>,
}
pub struct Catalog {
    pub pools: indexmap::IndexMap<String, Definition>,
    pub agents: HashMap<String, Operator>,
}
impl Definition {
    pub fn snapshot(&self, names: Option<&Catalog>) -> Snapshot {
        let mut slots = self.up_agents.clone();
        for slot in &mut slots {
            if let Some(op) = slot
                .operator_id
                .as_ref()
                .and_then(|id| names?.agents.get(id))
            {
                slot.name.clone_from(&op.name)
            }
        }
        let active: Vec<_> = slots.iter().filter(|x| x.active).collect();
        let verified = self.up_status == "partial"
            && !active.is_empty()
            && active.iter().all(|x| x.operator_id.is_some());
        Snapshot {
            name: self.name.clone(),
            game: self.game.clone(),
            catalog_pool_id: Some(self.pool_id.clone()),
            start_date: self.start_date.clone(),
            end_date: self.end_date.clone(),
            up_agent_ids: active
                .iter()
                .filter_map(|x| x.operator_id.clone())
                .collect(),
            up_status: if verified {
                "verified".into()
            } else {
                self.up_status.clone()
            },
            up_agent_names: active.iter().map(|x| x.name.clone()).collect(),
            unmapped_up_agent_names: active
                .iter()
                .filter(|x| x.operator_id.is_none())
                .map(|x| x.name.clone())
                .collect(),
            catalog_revision: Some(format!("db:{}:{}", self.revision, self.updated_at)),
            pool_type: self.pool_type.clone(),
            up_agents: slots,
            allow_custom_up: self.allow_custom_up,
            allow_cumulative_choice: self.allow_cumulative_choice,
        }
    }
}
impl Catalog {
    pub fn new(mut pools: Vec<Definition>, agents: Vec<Operator>) -> Self {
        pools.sort_by(|a, b| {
            b.start_date
                .cmp(&a.start_date)
                .then(a.pool_id.cmp(&b.pool_id))
        });
        Self {
            pools: pools.into_iter().map(|x| (x.pool_id.clone(), x)).collect(),
            agents: agents
                .into_iter()
                .map(|x| (x.operator_id.clone(), x))
                .collect(),
        }
    }
    pub fn response(&self, g: Option<&str>) -> Value {
        let mut rows = vec![];
        let mut n = 0;
        let mut sum = 0i64;
        let mut latest = None;
        for p in self
            .pools
            .values()
            .filter(|x| g.is_none_or(|game| x.game == game))
        {
            n += 1;
            sum = sum.wrapping_add(p.revision);
            latest = latest.max(p.updated_at.parse::<chrono::DateTime<chrono::Utc>>().ok());
            if g.is_some() && p.hidden {
                continue;
            }
            let snap = p.snapshot(Some(self));
            let mut row = json!(p);
            row["up_agents"] = json!(snap.up_agents);
            row["up_status"] = json!(snap.up_status);
            if g.is_some() {
                row["up_agent_ids"] = json!(snap.up_agent_ids);
                row["up_agent_names"] = json!(snap.up_agent_names);
                row["unmapped_up_agent_names"] = json!(snap.unmapped_up_agent_names)
            }
            rows.push(row)
        }
        if g.is_some() {
            let t = latest
                .unwrap_or_default()
                .to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true);
            json!({"catalog_revision":format!("db:{n}:{sum}:{t}"),"pools":rows})
        } else {
            json!({"pools":rows})
        }
    }
    pub fn operator(&self, game: &str, id: &str) -> Result<Agent> {
        let o = self
            .agents
            .get(id)
            .ok_or_else(|| invalid("图鉴中没有该密探，请刷新图鉴或联系管理员配置占位UP"))?;
        if !matches!(o.rarity, 4 | 5) || !o.games.iter().any(|x| x == game) {
            return Err(invalid("请选择当前游戏可用的4星或5星密探（含照影SP）"));
        }
        Ok(Agent {
            agent_id: id.into(),
            name: o.name.clone(),
            temporary: false,
            catalog_revision: Some(
                o.catalog_version
                    .clone()
                    .unwrap_or_else(|| "operator-seed".into()),
            ),
            rarity: o.rarity,
        })
    }
    pub fn snapshot(&self, game: &str, id: &str, enabled: bool) -> Result<Snapshot> {
        let p = self
            .pools
            .get(id)
            .filter(|p| p.game == game)
            .ok_or_else(|| {
                err(
                    404,
                    "recruitment_catalog_pool_not_found",
                    "当前游戏没有该管理员卡池，请联系管理员",
                )
            })?;
        if enabled && p.hidden {
            return Err(invalid("该卡池已隐藏，仅可维护已有历史，不能新增记录"));
        }
        if enabled && !p.enabled {
            return Err(invalid("该卡池已停用，不能新增记录"));
        }
        Ok(p.snapshot(None))
    }
    pub(super) fn personalize(&self, mut latest: Snapshot, reference: &Snapshot, ids: &[String]) -> Snapshot {
        if !latest.allow_custom_up {
            return latest;
        }
        latest.up_agents = ids
            .iter()
            .map(|id| {
                let existing = latest
                    .up_agents
                    .iter()
                    .find(|x| x.operator_id.as_ref() == Some(id));
                let name = self
                    .agents
                    .get(id)
                    .map(|x| &x.name)
                    .or_else(|| {
                        reference
                            .up_agents
                            .iter()
                            .find(|x| x.id == *id)
                            .map(|x| &x.name)
                    })
                    .or_else(|| existing.map(|x| &x.name))
                    .unwrap_or(id);
                Slot {
                    id: existing.map(|x| &x.id).unwrap_or(id).clone(),
                    name: name.clone(),
                    operator_id: Some(id.clone()),
                    active: true,
                }
            })
            .collect();
        latest.up_agent_ids = ids.to_vec();
        latest.up_agent_names = latest.up_agents.iter().map(|x| x.name.clone()).collect();
        latest.unmapped_up_agent_names.clear();
        latest.up_status = if ids.len() == 2 {
            "verified"
        } else {
            "unknown"
        }
        .into();
        latest
    }
    pub fn personal(&self, p: &Pool, enabled: bool) -> Result<Snapshot> {
        let r = p.view();
        let snap = match &r.catalog_pool_id {
            Some(id) => self.snapshot(&r.game, id, enabled)?,
            None => r.clone(),
        };
        Ok(self.personalize(snap, r, &p.wish_agent_ids))
    }
    pub fn latest(&self, r: &Snapshot) -> Option<&Definition> {
        self.pools
            .get(r.catalog_pool_id.as_ref()?)
            .filter(|x| x.game == r.game)
    }
    pub fn project(&self, mut pools: Vec<Pool>, game: Option<&str>) -> Vec<Pool> {
        if let Some(game) = game {
            let linked: HashSet<_> = pools
                .iter()
                .filter_map(|p| p.view().catalog_pool_id.clone())
                .collect();
            let mut ids: HashSet<_> = pools.iter().map(|p| p.pool_id.clone()).collect();
            for p in self
                .pools
                .values()
                .filter(|p| p.game == game && !p.hidden && !linked.contains(&p.pool_id))
            {
                let base = format!("catalog:{}", p.pool_id);
                let mut id = base.clone();
                let mut n = 0;
                while !ids.insert(id.clone()) {
                    n += 1;
                    id = format!("{base}:{n}")
                }
                pools.push(Pool::new(id, p.snapshot(Some(self)), None))
            }
        }
        for p in &mut pools {
            p.select(p.choices());
            if let Some(x) = self.latest(p.view()) {
                p.set_view(self.personalize(x.snapshot(Some(self)), p.view(), &p.wish_agent_ids))
            }
        }
        pools
    }
    pub fn event(&self, e: &mut Event, archive: &Archive) {
        let mapped = archive
            .temporary_agents
            .iter()
            .find(|t| t.agent_id == e.agent_snapshot.agent_id)
            .and_then(|t| t.mapped_agent_id.as_deref());
        let latest = self.latest(&e.pool_snapshot);
        let pool = archive.pools.iter().find(|p| p.pool_id == e.pool_id);
        e.up_status = effective(e, latest, mapped, pool).into();
        if let Some(d) = latest {
            let mut snap = d.snapshot(Some(self));
            if e.pool_snapshot.allow_custom_up {
                snap.allow_custom_up = true;
                snap = self.personalize(snap, &e.pool_snapshot, &e.pool_snapshot.up_agent_ids)
            }
            let id = &e.agent_snapshot.agent_id;
            if let Some(name) = snap
                .up_agents
                .iter()
                .find(|x| &x.id == id)
                .map(|x| &x.name)
                .or_else(|| self.agents.get(id).map(|x| &x.name))
            {
                e.agent_snapshot.name.clone_from(name)
            }
            e.pool_snapshot = snap
        }
    }
}
pub fn effective<'a>(
    e: &'a Event,
    latest: Option<&Definition>,
    mapped: Option<&str>,
    pool: Option<&Pool>,
) -> &'a str {
    let status = e.up_status.as_str();
    let id = &e.agent_snapshot.agent_id;
    if status != "unknown"
        || e.agent_snapshot.rarity != 5
        || id.starts_with("tmp_") && mapped.is_none()
    {
        return status;
    }
    let resolved = mapped.unwrap_or(id);
    let r = &e.pool_snapshot;
    if latest.map_or(r.allow_custom_up, |d| d.allow_custom_up) {
        let hit = if r.up_agent_ids.len() == 2 && r.up_status == "verified" {
            r.up_agents.iter().any(|x| &x.id == id) || r.up_agent_ids.iter().any(|x| x == resolved)
        } else {
            let Some(wishes) = pool.map(|p| &p.wish_agent_ids).filter(|ids| ids.len() == 2) else {
                return status;
            };
            let slot = latest.and_then(|d| d.up_agents.iter().find(|x| &x.id == id));
            wishes.iter().any(|x| x == resolved)
                || slot.and_then(|x| x.operator_id.as_ref()).is_some_and(|op| wishes.contains(op))
        };
        return if hit { "up" } else { "non_up" };
    }
    let Some(d) = latest else { return status };
    if !matches!(d.up_status.as_str(), "verified" | "partial")
        || !d.up_agents.iter().any(|x| x.active)
        || d.up_agents
            .iter()
            .any(|x| x.active && x.operator_id.is_none())
    {
        return status;
    }
    if d.up_agents
        .iter()
        .any(|x| x.active && (&x.id == id || x.operator_id.as_deref() == Some(resolved)))
    {
        "up"
    } else if d.up_agents.iter().any(|x| !x.active && &x.id == id) {
        status
    } else {
        "non_up"
    }
}

fn name(t: &str) -> Result<String> {
    let n = t.trim();
    if !(1..=128).contains(&len(n)) {
        return Err(invalid("名称须为1至128字"));
    }
    Ok(n.into())
}
const SWITCHES: [&str; 3] = ["hidden", "allow_custom_up", "allow_cumulative_choice"];
impl Catalog {
    pub fn change(
        &self,
        mut v: Value,
        path: Option<&str>,
        actor: &str,
        now: &str,
    ) -> Result<Definition> {
        let Some(o) = v.as_object_mut() else {
            return Err(invalid("请求必须是JSON对象"));
        };
        for k in SWITCHES {
            if o.get(k).is_some_and(|x| !x.is_boolean()) {
                return Err(invalid(format!("{k}必须是布尔值；省略时保留已有状态")));
            }
        }
        if o.keys().any(|k| {
            !SWITCHES.contains(&k.as_str())
                && !matches!(
                    k.as_str(),
                    "pool_id"
                        | "game"
                        | "name"
                        | "expected_revision"
                        | "start_date"
                        | "end_date"
                        | "pool_type"
                        | "enabled"
                        | "up_agents"
                )
        }) {
            return Err(malformed());
        }
        if let Some(a) = o.get("up_agents").and_then(Value::as_array) {
            for slot in a {
                if slot.as_object().is_none_or(|x| {
                    x.keys()
                        .any(|k| !matches!(k.as_str(), "id" | "name" | "operator_id" | "active"))
                }) {
                    return Err(malformed());
                }
            }
        }
        let rev = o
            .remove("expected_revision")
            .and_then(|n| n.as_i64())
            .ok_or_else(malformed)?;
        tokens(&v)?;
        let mut p = Definition::deserialize(&v).map_err(|_| malformed())?;
        let old = self.pools.get(&p.pool_id);
        if let Some(path) = path {
            if p.pool_id != path {
                return Err(invalid("路径与请求的卡池ID必须一致"));
            }
            let row = old.ok_or_else(|| missing("catalog_pool"))?;
            if row.game != p.game {
                return Err(invalid("已创建卡池不能修改所属游戏"));
            }
            if row.revision != rev {
                return Err(conflict("卡池已被其他管理员修改，请刷新后重试"));
            }
            if v.get("hidden").is_none() {
                p.hidden = row.hidden
            }
            if v.get("allow_custom_up").is_none() {
                p.allow_custom_up = row.allow_custom_up
            }
            if v.get("allow_cumulative_choice").is_none() {
                p.allow_cumulative_choice = row.allow_cumulative_choice
            }
            p.source_up_agent_names
                .clone_from(&row.source_up_agent_names);
            p.source_url.clone_from(&row.source_url);
            p.source_revision = row.source_revision;
            p.source_pages.clone_from(&row.source_pages);
            p.source_note.clone_from(&row.source_note);
        } else {
            if old.is_some() {
                return Err(conflict("该卡池ID已存在"));
            }
            if rev != 0 {
                return Err(conflict("新建卡池的expected_revision须为0"));
            }
        }
        game(&p.game)?;
        if !valid(&p.pool_id) || p.pool_id.len() > 80 || !(0..i64::MAX).contains(&rev) {
            return Err(invalid("卡池ID或版本格式不正确"));
        }
        p.revision = rev + 1;
        self.prepare(&mut p, old, actor, now, None)?;
        Ok(p)
    }
    pub fn import(&self, v: Value, actor: &str, now: &str) -> Result<Vec<Definition>> {
        if !v.is_object() {
            return Err(invalid("导入文件必须是JSON对象"));
        }
        let a = v["pools"]
            .as_array()
            .ok_or_else(|| invalid("导入文件必须包含pools数组"))?;
        if a.len() > 1000 {
            return Err(invalid("单次最多导入1000个卡池"));
        }
        let mut out = vec![];
        let mut seen = HashSet::new();
        for (i, node) in a.iter().enumerate() {
            let prefix = format!("第{}个卡池", i + 1);
            let bad = |m: &str| invalid(format!("{prefix}{m}"));
            let mut v = node.clone();
            let Some(o) = v.as_object_mut() else {
                return Err(bad("必须是JSON对象"));
            };
            for k in SWITCHES {
                if o.get(k).is_some_and(|x| !x.is_boolean()) {
                    return Err(bad(&format!("{k}必须是布尔值")));
                }
            }
            for k in ["pool_id", "game", "name"] {
                if !o.get(k).is_some_and(Value::is_string) {
                    return Err(bad(&format!("字段{k}必须是字符串")));
                }
            }
            let id = s(&o["pool_id"]).to_owned();
            game(s(&o["game"]))?;
            if !valid(&id) || id.len() > 80 {
                return Err(bad("ID格式不正确"));
            }
            for k in ["start_date", "end_date"] {
                if let Some(t) = o.get(k).filter(|x| !x.is_null())
                    && s(t).parse::<chrono::NaiveDate>().is_err()
                {
                    return Err(bad(&format!("字段{k}必须是YYYY-MM-DD日期")));
                }
            }
            for k in [
                "enabled",
                "source_pages",
                "source_up_agent_names",
                "up_status",
            ] {
                if o.get(k).is_some_and(Value::is_null) {
                    o.remove(k);
                }
            }
            for k in ["updated_by", "updated_at", "revision"] {
                o.remove(k);
            }
            if let Some(slots) = o.get_mut("up_agents").filter(|x| !x.is_null()) {
                for (j, slot) in slots
                    .as_array_mut()
                    .ok_or_else(|| bad("up_agents必须是数组"))?
                    .iter_mut()
                    .enumerate()
                {
                    let obj = slot
                        .as_object_mut()
                        .ok_or_else(|| bad(&format!("第{}个UP必须是JSON对象", j + 1)))?;
                    if obj.get("active").is_some_and(Value::is_null) {
                        obj.remove("active");
                    }
                }
            } else {
                let list = |k: &str| -> Result<Vec<String>> {
                    if node[k].is_null() {
                        Ok(vec![])
                    } else {
                        Vec::deserialize(&node[k])
                            .map_err(|_| bad(&format!("字段{k}必须是字符串数组")))
                    }
                };
                let ids = list("up_agent_ids")?;
                let mut names = list("up_agent_names")?;
                if names.is_empty() {
                    names = ids
                        .iter()
                        .map(|id| self.agents.get(id).map(|x| &x.name).unwrap_or(id).clone())
                        .collect()
                }
                let slots: Vec<_> = names
                    .iter()
                    .enumerate()
                    .map(|(i, name)| {
                        let operator_id = if ids.len() == names.len() {
                            ids.get(i)
                        } else {
                            ids.iter()
                                .find(|id| self.agents.get(*id).is_some_and(|o| &o.name == name))
                        };
                        Slot {
                            id: format!("{id}:up:{}", i + 1),
                            name: name.clone(),
                            operator_id: operator_id.cloned(),
                            active: true,
                        }
                    })
                    .collect();
                o.insert("up_agents".into(), json!(slots));
            }
            let mut p: Definition =
                serde_json::from_value(v).map_err(|_| bad("字段或类型不符合该操作要求"))?;
            p.revision = 1;
            self.prepare(&mut p, None, actor, now, Some(&prefix))?;
            if !node["up_status"].is_null() {
                let status = s(&node["up_status"]);
                if !matches!(status, "unknown" | "partial" | "verified" | "selection") {
                    return Err(bad("UP状态不支持"));
                }
                p.up_status = status.into()
            }
            seen.insert(id);
            out.push(p);
        }
        if seen.len() != out.len() {
            return Err(invalid("导入文件包含重复卡池ID"));
        }
        Ok(out)
    }
    fn prepare(
        &self,
        p: &mut Definition,
        old: Option<&Definition>,
        actor: &str,
        now: &str,
        prefix: Option<&str>,
    ) -> Result<()> {
        let bad = |m: &str| invalid(format!("{}{m}", prefix.unwrap_or("")));
        p.name = name(&p.name)?;
        if p.start_date
            .as_ref()
            .zip(p.end_date.as_ref())
            .is_some_and(|(a, b)| a > b)
        {
            return Err(bad("开始日期不能晚于结束日期"));
        }
        if p.pool_type
            .as_ref()
            .is_some_and(|t| len(if prefix.is_some() { t.trim() } else { t }) > 64)
        {
            return Err(bad(if prefix.is_some() {
                "类型不能超过64字"
            } else {
                "卡池类型不能超过64字"
            }));
        }
        p.pool_type = p
            .pool_type
            .as_ref()
            .map(|x| x.trim().to_owned())
            .filter(|x| !x.is_empty());
        let ids: HashSet<_> = p.up_agents.iter().map(|x| x.id.clone()).collect();
        if ids.len() != p.up_agents.len()
            || ids.len() > 500
            || p.up_agents.iter().filter(|x| x.active).count() > 120
        {
            return Err(bad("UP名单最多120个有效项、500个保留项，槽ID不能重复"));
        }
        for x in &mut p.up_agents {
            if !valid(&x.id) || !x.id.starts_with(&format!("{}:up:", p.pool_id)) {
                return Err(bad("UP槽ID必须属于当前卡池且不超过128字"));
            }
            if let Some(prev) = old.and_then(|d| d.up_agents.iter().find(|s| s.id == x.id)) {
                if prev.operator_id.is_some() && prev.operator_id != x.operator_id {
                    return Err(invalid(
                        "已绑定UP名额不能更换历史身份，请退役旧名额并添加正确的新名额",
                    ));
                }
                if prev.operator_id == x.operator_id {
                    if prev.operator_id.is_none() && prev.name != x.name.trim() {
                        return Err(invalid(
                            "已保存占位名额不能更换历史名称，请退役旧名额并添加新名额",
                        ));
                    }
                    x.name.clone_from(&prev.name);
                    continue;
                }
            }
            if x.operator_id.is_none() && prefix.is_some() {
                let mut matches = self.agents.values().filter(|op| {
                    op.name == x.name.trim() && self.operator(&p.game, &op.operator_id).is_ok()
                });
                if let Some(op) = matches.next()
                    && matches.next().is_none()
                {
                    x.operator_id = Some(op.operator_id.clone())
                }
            }
            x.name = match &x.operator_id {
                Some(id) => self.operator(&p.game, id)?.name,
                None => name(&x.name)?,
            };
        }
        if let Some(d) = old {
            p.up_agents.extend(
                d.up_agents
                    .iter()
                    .filter(|x| !ids.contains(&x.id))
                    .map(|x| Slot {
                        active: false,
                        ..x.clone()
                    }),
            )
        }
        let mut bound = HashSet::new();
        if p.up_agents.len() > 500
            || p.up_agents
                .iter()
                .filter(|x| x.active)
                .filter_map(|x| x.operator_id.as_ref())
                .any(|id| !bound.insert(id))
        {
            return Err(bad(if prefix.is_some() {
                "有效UP不能重复选择同一密探"
            } else {
                "有效UP不能重复选择同一密探，保留槽不能超过500项"
            }));
        }
        p.up_status = if p.up_agents.iter().any(|x| x.active) {
            "verified"
        } else {
            "unknown"
        }
        .into();
        p.updated_at = now.into();
        p.updated_by = Some(actor.into());
        Ok(())
    }
}
