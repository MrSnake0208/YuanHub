use super::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Growth {
    pub level: i64,
    pub elite: i64,
    pub level_breakthrough_stage: Option<i64>,
    pub revision: i64,
    pub baseline_at: Option<Time>,
}
pub type Group = IndexMap<String, Growth>;
pub type Baselines = IndexMap<String, Time>;
pub fn group(entries: &Value, full: Option<Time>) -> Result<Group> {
    let mut result = Group::new();
    for (key, v) in entries.as_object().ok_or_else(storage)? {
        let listed: Option<Time> =
            serde_json::from_value(v["listed_baseline_at"].clone()).map_err(|_| storage())?;
        result.insert(
            key.clone(),
            Growth {
                level: v["level"].as_i64().ok_or_else(storage)?,
                elite: v["elite"].as_i64().ok_or_else(storage)?,
                level_breakthrough_stage: current::stage(v).as_i64(),
                revision: v
                    .get("revision")
                    .map_or(Some(0), Value::as_i64)
                    .ok_or_else(storage)?,
                baseline_at: full.max(listed),
            },
        );
    }
    Ok(result)
}
pub fn conflict() -> Error {
    err(
        409,
        "reset_operator_conflict",
        "关联密探已有修改或同步，请重新读取",
    )
}
pub fn stock_conflict() -> Error {
    err(409, "reset_inventory_conflict", "库存已变化，请重新预览")
}
pub fn expired() -> Error {
    err(409, "reset_preview_expired", "预览已失效，请重新核对")
}
pub fn missing() -> Error {
    err(404, "reset_not_found", "找不到这次重置记录")
}
pub fn valid_key(key: &str) -> bool {
    (1..=128).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
}
pub struct Plan {
    pub before: Group,
    pub refunds: Amounts,
    pub blockers: Vec<String>,
    pub money: i64,
    pub xp: Option<i64>,
    pub needs_stage: bool,
}
impl Plan {
    pub fn estimate(
        b: &Value,
        cat: &Value,
        base: &Value,
        entries: &Value,
        before: Group,
    ) -> Result<Self> {
        if cat.is_null() {
            return Err(reset_invalid("密探不存在"));
        }
        if !array(&cat["games"]).contains(&b["game"]) {
            return Err(reset_invalid("密探不属于当前游戏"));
        }
        if base.is_null() {
            return Err(reset_invalid("密探本体不存在"));
        }
        let id = s(&b["operator_id"]);
        let e = before
            .get(id)
            .ok_or_else(|| reset_invalid("请先录入密探练度"))?;
        let (level, elite) = (e.level, e.elite);
        if current::display_facts(&entries[id], cat)["owned"] != true
            || !(1..=100).contains(&level)
            || !(1..=17).contains(&elite)
        {
            return Err(reset_invalid("请先核对招募状态和练度"));
        }
        if before.values().any(|other| {
            other.level != level
                || other.elite != elite
                || other.level_breakthrough_stage != e.level_breakthrough_stage
        }) {
            return Err(err(
                409,
                "reset_shared_conflict",
                "共享形态练度不一致，请先核对",
            ));
        }
        if level == 1 && elite == 1 {
            return Err(reset_invalid("密探已经是等级1、修为+1"));
        }
        let stage = b["level_breakthrough_stage"]
            .as_i64()
            .or(e.level_breakthrough_stage);
        if stage.is_some_and(|n| !current::valid(level, n)) {
            return Err(located(
                err(
                    422,
                    "invalid_level_breakthrough",
                    "Breakthrough stage must match the current level and be 0..9",
                ),
                Some(id),
                Some("level_breakthrough_stage"),
            ));
        }
        if e.level_breakthrough_stage.is_some() && stage != e.level_breakthrough_stage {
            return Err(reset_invalid("突破状态与已保存资料不符"));
        }
        let cost = cost::Cost::refund(level, elite, stage, base);
        let refunds = if let Some(input) = b.get("refunds") {
            let amounts: Amounts =
                serde_json::from_value(input.clone()).map_err(|_| bad_reset())?;
            if amounts.len() != cost.items.len()
                || amounts
                    .iter()
                    .any(|(k, n)| !cost.items.contains_key(k) || !(0..=MAX).contains(n))
            {
                return Err(reset_invalid("请核对返还物品及整数数量"));
            }
            amounts
        } else {
            cost.items
        };
        let mut blockers = vec![];
        if stage.is_none() {
            blockers.push("请核对该密探在当前等级是否已突破".into())
        }
        Ok(Self {
            before,
            refunds,
            blockers,
            money: cost.money,
            xp: Some(cost.xp),
            needs_stage: stage.is_none(),
        })
    }
    pub fn undo(
        after: Group,
        refunds: Amounts,
        baselines: &Baselines,
        undone: bool,
        current: &Group,
        stock: &Stock,
    ) -> Result<Self> {
        let mut blockers = vec![];
        if undone {
            blockers.push("这次重置已撤销".into())
        }
        if &after != current {
            blockers.push("关联密探在重置后已有修改或同步，无法直接撤销".into())
        }
        if baselines
            .iter()
            .any(|(id, t)| stock.baseline("item", id) != Some(*t))
        {
            blockers.push("返还材料在重置后已有库存盘点，无法直接撤销".into())
        }
        let mut changes = Amounts::new();
        for (id, n) in refunds {
            if !(1..=MAX).contains(&n) || !baselines.contains_key(&id) {
                return Err(storage());
            }
            changes.insert(id, -n);
        }
        Ok(Self {
            before: after,
            refunds: changes,
            blockers,
            money: 0,
            xp: None,
            needs_stage: false,
        })
    }
    pub fn preview(
        &mut self,
        stock: &Stock,
        rev: i64,
        now: Time,
        token: &str,
    ) -> Result<(Value, Baselines)> {
        let mut baselines = Baselines::new();
        let mut resources = vec![];
        if stock.updated.is_none() {
            self.blockers.push("请先盘点相关库存".into())
        }
        if self
            .before
            .values()
            .any(|g| g.baseline_at.is_some_and(|t| t >= now))
        {
            self.blockers.push("密探采集时间尚未过去，请先核对".into())
        }
        for (id, &n) in &self.refunds {
            let baseline = stock.baseline("item", id);
            let balance = baseline.map(|_| count(stock, id));
            let after = balance
                .map(|v| v.checked_add(n).ok_or_else(storage))
                .transpose()?;
            if n != 0 {
                if let Some(t) = baseline {
                    baselines.insert(id.clone(), t);
                    if now <= t {
                        self.blockers
                            .push(format!("材料 {id} 的盘点时间尚未过去，请先核对"))
                    }
                } else {
                    self.blockers.push(format!("请先盘点材料：{id}"))
                }
                if after.is_some_and(|a| a < 0) {
                    self.blockers
                        .push(format!("材料 {id} 库存不足，无法扣回 {}", -n))
                }
                if after.is_some_and(|a| a > MAX) {
                    self.blockers.push(format!("材料 {id} 的库存超过支持上限"))
                }
            }
            resources
                .push(json!({"id":id,"count":n,"balance_before":balance,"balance_after":after}));
        }
        self.refunds.retain(|_, n| *n != 0);
        Ok((
            json!({"preview_token":token,"before":self.before,"resources":resources,"blockers":self.blockers,"inventory_revision":rev,"money":self.money,"experience":self.xp,"breakthrough_required":self.needs_stage}),
            baselines,
        ))
    }
}
pub fn update(entries: &mut Value, restore: Option<&Group>, now: Time) -> Result<()> {
    for (id, e) in entries.as_object_mut().ok_or_else(storage)? {
        let g = restore
            .map(|group| group.get(id).ok_or_else(conflict))
            .transpose()?;
        e["level"] = json!(g.map_or(1, |g| g.level));
        e["elite"] = json!(g.map_or(1, |g| g.elite));
        e["level_breakthrough_stage"] = json!(g.map_or(Some(0), |g| g.level_breakthrough_stage));
        advance(e, now)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn undo_needs_unchanged_baseline_and_sufficient_stock() {
        let now = chrono::Utc::now();
        let mut stock = Stock {
            updated: Some(now),
            full: Some(now - chrono::Duration::hours(1)),
            ..Default::default()
        };
        stock.entries.entry("x".into()).or_default().count = 1;
        let mut plan = Plan::undo(
            Group::new(),
            Amounts::from([("x".into(), 2)]),
            &Baselines::from([("x".into(), now)]),
            false,
            &Group::new(),
            &stock,
        )
        .unwrap();
        let (v, _) = plan.preview(&stock, 4, now, "t").unwrap();
        assert_eq!(array(&v["blockers"]).len(), 2);
        assert_eq!(v["resources"][0]["balance_after"], -1);
    }
}
