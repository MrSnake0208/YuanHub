use super::*;
use cost::Cost;
use serde::{Deserialize, Serialize};
pub fn stale() -> Error {
    err(409, "operator_state_stale", "Operator state has changed")
}
pub fn stale_stock() -> Error {
    err(409, "inventory_state_stale", "Inventory state has changed")
}
pub fn undo_conflict(message: &str) -> Error {
    err(409, "upgrade_undo_conflict", message)
}
pub fn inventory_changed() -> Error {
    undo_conflict("这次升级后库存已变化，无法撤销")
}
pub fn target_error(msg: impl AsRef<str>) -> Error {
    err(422, "invalid_upgrade_target", msg)
}
pub fn request(b: &Value) -> Value {
    fields(
        b,
        "account_id game operator_id dimension target expected_operator_revision skip_breakthrough_materials",
    )
}
pub fn identity(b: &Value) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}|{}|{}{}",
        s(&b["account_id"]),
        s(&b["game"]),
        s(&b["operator_id"]),
        s(&b["dimension"]),
        b["target"],
        b["expected_operator_revision"],
        b["expected_inventory_revision"],
        s(&b["preview_token"]),
        if b["skip_breakthrough_materials"] == true {
            "|skip_breakthrough_materials"
        } else {
            ""
        }
    )
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Consumed {
    pub entity_type: String,
    pub id: String,
    pub count: i64,
    pub balance_after: i64,
}
#[derive(Serialize)]
pub struct Requirement {
    pub entity_type: String,
    pub id: String,
    pub required: i64,
    pub owned: i64,
    pub balance_after: i64,
}
pub struct Calculation {
    pub preview: Value,
    pub rows: Vec<Requirement>,
    pub entry: Value,
    pub from: i64,
}
pub fn calculate(
    b: &Value,
    cat: &Value,
    base: &Value,
    group: &Value,
    items: &Stock,
    agents: &Stock,
    revision: i64,
) -> Result<Calculation> {
    let id = s(&b["operator_id"]);
    let dim = s(&b["dimension"]);
    let missing = |msg: &str| located(err(404, "operator_not_found", msg), Some(id), None);
    if cat.is_null() {
        return Err(missing("Operator not found"));
    }
    if !cat["sp_of"].is_null() && dim == "huaji" {
        return Err(err(
            422,
            "sp_huaji_upgrade_not_supported",
            "SP huaji materials are not supported",
        ));
    }
    if base.is_null() {
        return Err(err(422, "invalid_sp_relation", "Base operator is missing"));
    }
    if !array(&cat["games"]).contains(&b["game"]) {
        return Err(target_error("Operator is not available in this game"));
    }
    if group[id].is_null() {
        return Err(missing("Operator current state not found"));
    }
    let mut e = current::normalize(&group[id], &Value::Null);
    if e["revision"] != b["expected_operator_revision"] {
        return Err(stale());
    }
    let stage = current::stage(&e);
    if group
        .as_object()
        .ok_or_else(storage)?
        .values()
        .any(|v| v["level"] != e["level"] || v["elite"] != e["elite"] || current::stage(v) != stage)
    {
        return Err(err(
            422,
            "shared_growth_conflict",
            "Correct inconsistent shared growth before consuming inventory",
        ));
    }
    e["huaji"] = current::display_facts(&e, cat);
    let h = &e["huaji"];
    let level = e["level"]
        .as_i64()
        .filter(|n| (0..=100).contains(n))
        .ok_or_else(storage)?;
    let elite = e["elite"]
        .as_i64()
        .filter(|n| (0..=17).contains(n))
        .ok_or_else(storage)?;
    let (from, max) = match dim {
        "level" => (level, 100),
        "elite" => (elite, 17),
        "huaji" => {
            let n = h["stage"]
                .as_i64()
                .filter(|n| h["owned"] == true && (1..=25).contains(n))
                .ok_or_else(|| {
                    err(
                        422,
                        "huaji_stage_unknown",
                        "Confirm owned huaji stage before calculating materials",
                    )
                })?;
            (n, maximum(cat))
        }
        "awakening" => {
            if !cat["sp_of"].is_null()
                || !awakening(cat)
                || h["owned"] != true
                || h["stage"] != 25
                || h["awakened"] == true
            {
                return Err(err(
                    422,
                    "awakening_not_available",
                    "Awakening requires an owned ordinary five-star operator that is not already awakened",
                ));
            }
            (0, 1)
        }
        _ => {
            return Err(target_error(
                "dimension must be level, elite, huaji, or awakening",
            ));
        }
    };
    let to = b["target"].as_i64().ok_or_else(storage)?;
    if !(from + 1..=max).contains(&to) {
        return Err(err(
            422,
            if dim == "huaji" {
                "invalid_star_level"
            } else {
                "invalid_upgrade_target"
            },
            format!("target must be greater than current and no greater than {max}"),
        ));
    }
    let mut cost = Cost::default();
    match dim {
        "level" => {
            let skip = b["skip_breakthrough_materials"] == true;
            if skip
                && (!(10..=90).contains(&from)
                    || from % 10 != 0
                    || stage.as_i64().is_some_and(|v| v < from / 10))
            {
                return Err(err(
                    422,
                    "level_breakthrough_conflict",
                    "Already-broken correction conflicts with the current breakthrough state",
                ));
            }
            let broken =
                (10..=90).contains(&from) && from % 10 == 0 && (stage == from / 10 || skip);
            cost.level(from, to, base, broken)
        }
        "elite" => {
            if level
                < [
                    1, 10, 15, 30, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100,
                ][(to - 1) as usize]
            {
                return Err(target_error("elite target exceeds the current level limit"));
            }
            cost.elite(from, to, base)
        }
        "huaji" => cost.stars(from, to),
        _ => cost.awaken(),
    }
    let xp = (cost.xp > 0).then_some(cost.xp);
    let overflow = xp.and_then(|_| cost.books(items));
    let mut rows = vec![];
    let mut require = |entity_type: &str, id: &str, required: i64, stock: &Stock| -> Result<()> {
        let owned = count(stock, id);
        rows.push(Requirement {
            entity_type: entity_type.into(),
            id: id.into(),
            required,
            owned,
            balance_after: owned.checked_sub(required).ok_or_else(storage)?,
        });
        Ok(())
    };
    for (key, n) in cost.items {
        require("item", &key, n, items)?
    }
    if cost.heart > 0 {
        require("agent", id, cost.heart, agents)?
    }
    let mut reasons = vec![];
    if xp.is_some() && overflow.is_none() {
        reasons.push(json!({"code":"insufficient_inventory","message":"Not enough operator experience books"}))
    }
    if rows.iter().any(|r| r.balance_after < 0) {
        reasons.push(json!({"code":"insufficient_inventory","message":"Required item or heart-paper inventory is insufficient"}))
    }
    let preview = json!({"available":reasons.is_empty(),"dimension":dim,"from":from,"to":to,"requirements":rows,"experience_required":xp,"experience_overflow":overflow,"money_required":cost.money,"blocking_reasons":reasons,"operator_revision":e["revision"],"inventory_revision":revision});
    Ok(Calculation {
        preview,
        rows,
        entry: e,
        from,
    })
}
impl Calculation {
    pub fn apply(
        mut self,
        b: &Value,
        entries: &mut Value,
        members: &[String],
        now: Time,
    ) -> Result<Vec<Consumed>> {
        if self.preview["available"] != true {
            return Err(err(
                409,
                "insufficient_inventory",
                "Inventory is insufficient for this upgrade",
            ));
        }
        let id = s(&b["operator_id"]);
        let e = &mut self.entry;
        let to = b["target"].clone();
        match s(&b["dimension"]) {
            "level" => {
                e["level"] = to;
                e["level_breakthrough_stage"] =
                    json!((b["target"].as_i64().ok_or_else(storage)? - 1) / 10)
            }
            "elite" => e["elite"] = to,
            "awakening" => {
                e["star_level"] = e["huaji"]["stage"].clone();
                e["huaji"]["awakened"] = json!(true)
            }
            _ => {
                e["star_level"] = to.clone();
                e["huaji"]["stage"] = to
            }
        }
        advance(e, now)?;
        entries[id] = self.entry;
        current::replay::sync(entries, id, members, &json!(now), false)?;
        Ok(self
            .rows
            .into_iter()
            .map(|r| Consumed {
                entity_type: r.entity_type,
                id: r.id,
                count: r.required,
                balance_after: r.balance_after,
            })
            .collect())
    }
}
pub fn mark_dates(
    dates: &mut Value,
    cat: &Value,
    dim: &str,
    from: i64,
    to: i64,
    today: &str,
) -> Vec<String> {
    let keys = profile::milestone_keys(cat);
    let mut added = vec![];
    for (index, key) in keys.iter().enumerate() {
        let crosses = match dim {
            "awakening" => key == "awakening",
            "huaji" => {
                key.starts_with("star_") && (from + 1..=to).contains(&(1 + index as i64 * 6))
            }
            _ => false,
        };
        if crosses
            && dates.get(key).is_none()
            && !keys[index + 1..]
                .iter()
                .any(|later| dates[later].as_str().is_some_and(|d| d < today))
        {
            dates[key] = json!(today);
            added.push(key.clone())
        }
    }
    added
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn last_huaji_and_sp_rejection() {
        let cat = json!({"games":["如鸢"],"rarity":5});
        let b = json!({"operator_id":"a","game":"如鸢","dimension":"huaji","target":25,"expected_operator_revision":7});
        let mut group = json!({"a":{"level":60,"elite":7,"revision":7,"star_level":24}});
        let mut agents = Stock::default();
        agents.entries.entry("a".into()).or_default().count = 100;
        let calc = calculate(&b, &cat, &cat, &group, &Stock::default(), &agents, 3).unwrap();
        assert_eq!(calc.rows.len(), 1);
        let rows = calc
            .apply(
                &b,
                &mut group,
                &["a".into(), "sp".into()],
                chrono::Utc::now(),
            )
            .unwrap();
        assert_eq!((rows[0].count, rows[0].balance_after), (80, 20));
        assert_eq!(group["sp"]["star_level"], 0);
        let failed = calculate(
            &b,
            &json!({"sp_of":"base"}),
            &cat,
            &group,
            &Stock::default(),
            &agents,
            3,
        );
        assert_eq!(
            failed.err().unwrap().1["code"],
            "sp_huaji_upgrade_not_supported"
        );
    }
    #[test]
    fn milestones_preserve_earlier_later_star() {
        let mut dates = json!({"star_4":"2025-01-01"});
        let cat = json!({"rarity":5});
        assert!(mark_dates(&mut dates, &cat, "huaji", 6, 13, "2025-02-01").is_empty());
        assert_eq!(
            mark_dates(&mut dates, &cat, "huaji", 19, 25, "2025-02-01"),
            ["star_5"]
        );
    }
}
