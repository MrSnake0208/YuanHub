use super::*;
use serde::{Deserialize, Serialize};
pub const BOTTLES: [&str; 3] = ["jiezhuping", "jiezheping", "jieyangping"];
const COSTS: [(i32, [i64; 3]); 5] = [
    (10, [5, 0, 0]),
    (20, [10, 0, 0]),
    (30, [30, 30, 0]),
    (40, [0, 50, 20]),
    (50, [0, 60, 60]),
];
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub account_id: String,
    pub game: String,
    pub operation_id: String,
    pub expected_generation: i64,
    pub expected_star_revision: i64,
    pub expected_inventory_revision: i64,
    stars: Vec<Selection>,
    experience_consumed: Experience,
    bottles_consumed: Bottles,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    instance_id: String,
    current_level: i32,
    target_level: i32,
    start_already_broken: Option<bool>,
    target_also_broken: Option<bool>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Experience {
    orange: i32,
    purple: i32,
    white: i32,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bottles {
    jiezhuping: i64,
    jiezheping: i64,
    jieyangping: i64,
}
pub fn bad(m: &str) -> Error {
    err(422, "star_completion_invalid_request", m)
}
pub fn stale() -> Error {
    err(409, "inventory_state_stale", "Inventory revision changed")
}
pub fn balances(stock: &crate::inventory::Stock) -> Value {
    let mut out = json!({});
    for id in BOTTLES {
        out[id] = json!(
            stock
                .entries
                .get(id)
                .map(|b| b.count)
                .or(stock.full.map(|_| 0))
        )
    }
    out
}
fn completed(level: i32, q: &str, broken: Option<bool>) -> Option<i64> {
    let (a, b) = allowed(level.into(), q)?;
    if broken == Some(true) {
        (a != b).then_some(b)
    } else {
        Some(a)
    }
}
impl Request {
    pub fn parse(v: &Value) -> Result<Self> {
        if !v.is_object()
            || !v["experience_consumed"].is_object()
            || !v["bottles_consumed"].is_object()
            || v["stars"]
                .as_array()
                .is_none_or(|a| !(1..=1000).contains(&a.len()) || a.iter().any(|x| !x.is_object()))
        {
            return Err(bad("Request body does not match the inventory schema"));
        }
        let r: Self = serde_json::from_value(v.clone())
            .map_err(|_| bad("Request body does not match the inventory schema"))?;
        if !id_ok(&r.operation_id) {
            return Err(bad(
                "operation_id must contain 1..128 safe ASCII characters",
            ));
        }
        Ok(r)
    }
    pub fn identity(&self) -> Result<String> {
        let mut r = self.clone();
        r.stars.sort_by(|a, b| a.instance_id.cmp(&b.instance_id));
        serde_json::to_string(&r).map_err(|_| storage())
    }
    pub fn validate(&self) -> Result<()> {
        if [
            self.expected_generation,
            self.expected_star_revision,
            self.expected_inventory_revision,
        ]
        .iter()
        .any(|n| !(0..i64::MAX).contains(n))
        {
            return Err(bad(
                "Expected versions must be nonnegative and incrementable",
            ));
        }
        if !(1..=1000).contains(&self.stars.len()) {
            return Err(bad("Select 1..1000 instances"));
        }
        if self
            .stars
            .iter()
            .map(|x| &x.instance_id)
            .collect::<HashSet<_>>()
            .len()
            != self.stars.len()
        {
            return Err(err(
                422,
                "star_completion_duplicate_instance",
                "Duplicate selected instance",
            ));
        }
        for x in &self.stars {
            if !id_ok(&x.instance_id) {
                return Err(bad("Invalid instance_id"));
            }
            if x.current_level < 1 || x.target_level > 60 || x.target_level <= x.current_level {
                return Err(bad("Target must be above the current level and at most 60"));
            }
            for (level, flag) in [
                (x.current_level, x.start_already_broken),
                (x.target_level, x.target_also_broken),
            ] {
                if flag.is_some() && !COSTS.iter().any(|(n, _)| *n == level) {
                    return Err(err(
                        422,
                        "star_completion_invalid_breakthrough",
                        "Breakthrough correction is only valid at 10/20/30/40/50",
                    ));
                }
            }
        }
        let e = &self.experience_consumed;
        if [e.orange, e.purple, e.white].iter().any(|n| *n < 0) {
            return Err(bad(
                "All three actual experience quantities must be confirmed nonnegative integers",
            ));
        }
        let b = &self.bottles_consumed;
        if [b.jiezhuping, b.jiezheping, b.jieyangping]
            .iter()
            .any(|n| *n < 0)
        {
            return Err(bad(
                "All three bottle quantities must be confirmed nonnegative integers",
            ));
        }
        Ok(())
    }
    pub fn check_state(&self, state: &Value) -> Result<()> {
        if state["generation"].as_i64().unwrap_or(0) != self.expected_generation {
            return Err(err(
                409,
                "star_generation_changed",
                "Star generation changed",
            ));
        }
        if state["revision"].as_i64().unwrap_or(0) != self.expected_star_revision {
            return Err(err(
                409,
                "star_state_revision_conflict",
                "Star revision changed",
            ));
        }
        if state.is_null() {
            return Err(err(404, "star_instance_not_found", "No current star state"));
        }
        Ok(())
    }
    pub fn transition(
        &self,
        state: &Value,
        stock: &mut crate::inventory::Stock,
    ) -> Result<(Value, Value)> {
        let entries = by_id(array(&state["inventory"]));
        let targets = active(state);
        let plans = by_id(&targets);
        let mut selected = HashMap::new();
        let mut changes = vec![];
        let mut costs = [0i64; 3];
        for x in &self.stars {
            let id = x.instance_id.as_str();
            let e = entries.get(id).ok_or_else(|| {
                err(
                    404,
                    "star_instance_not_found",
                    "Selected instance does not exist in the current generation",
                )
            })?;
            if e["level"] != x.current_level {
                return Err(err(
                    409,
                    "star_level_changed",
                    "Selected instance level changed",
                ));
            }
            let q = s(&e["quality"]);
            completed(x.current_level, q, x.start_already_broken).ok_or_else(|| {
                bad("Starting breakthrough does not match star level and quality")
            })?;
            let stage = completed(x.target_level, q, x.target_also_broken)
                .ok_or_else(|| bad("Target breakthrough does not match star level and quality"))?;
            if plans
                .get(id)
                .is_none_or(|t| t["target_level"] != x.target_level)
            {
                return Err(err(
                    409,
                    "star_plan_changed",
                    "Selected plan target changed",
                ));
            }
            selected.insert(id, (x.target_level, stage));
            changes.push(json!({"instance_id":id,"from":x.current_level,"to":x.target_level}));
            for (n, cost) in COSTS {
                if ((x.current_level..x.target_level).contains(&n)
                    && !(n == x.current_level && x.start_already_broken == Some(true)))
                    || (n == x.target_level && x.target_also_broken == Some(true))
                {
                    for (sum, c) in costs.iter_mut().zip(cost) {
                        *sum += c;
                    }
                }
            }
        }
        let b = &self.bottles_consumed;
        if costs != [b.jiezhuping, b.jiezheping, b.jieyangping] {
            return Err(err(
                422,
                "star_bottle_consumption_mismatch",
                "Confirmed bottles do not match the selected breakthrough nodes",
            ));
        }
        let mut remaining = balances(stock);
        for (id, count) in BOTTLES.into_iter().zip(costs) {
            if let Some(n) = remaining[id].as_i64() {
                if n < count {
                    return Err(err(
                        409,
                        "insufficient_inventory",
                        format!("Insufficient {id}"),
                    ));
                }
                remaining[id] = json!(n - count);
            } else if count > 0 {
                return Err(err(
                    409,
                    "star_bottle_inventory_unknown",
                    format!("Current {id} inventory is unknown"),
                ));
            }
        }
        let mut next = snapshot(state);
        let used = json!(self.experience_consumed);
        for k in ["orange", "purple", "white"] {
            let count = number(&used, k)?;
            if let Some(n) = next["experience"][k].as_i64() {
                if n < count {
                    return Err(err(
                        409,
                        "insufficient_star_experience",
                        format!("Insufficient {k} experience inventory"),
                    ));
                }
                next["experience"][k] = json!(n - count);
            } else if count > 0 {
                return Err(err(
                    409,
                    "star_experience_unknown",
                    format!("Current {k} experience inventory is unknown"),
                ));
            }
        }
        for e in next["inventory"].as_array_mut().ok_or_else(storage)? {
            if let Some(&(level, stage)) = selected.get(s(&e["instance_id"])) {
                e["level"] = json!(level);
                e["breakthrough_stage"] = json!(stage)
            }
        }
        next["plan_targets"] = Value::Array(
            targets
                .into_iter()
                .filter(|t| !selected.contains_key(s(&t["instance_id"])))
                .collect(),
        );
        for (id, count) in BOTTLES.into_iter().zip(costs) {
            if count > 0 {
                stock.entries.get_mut(id).ok_or_else(storage)?.count -= count
            }
        }
        Ok((
            next,
            json!({"changes":changes,"experience_consumed":used,"bottles_consumed":b,"bottle_balances":remaining}),
        ))
    }
}
pub fn response(v: &Value) -> Value {
    let a = s(&v["account_id"]);
    let state = current(a, &v["state"]);
    json!({"operation_id":v["operation_id"],"account_id":a,"game":v["game"],"generation":state["generation"],"changes":v["changes"],"experience_consumed":v["experience_consumed"],"bottles_consumed":v["bottles_consumed"],"bottle_balances":v["bottle_balances"],"star_revision":state["revision"],"inventory_revision":v["inventory_revision"],"state":state,"completed_at":v["created_at"],"request_identity":v["request_identity"]})
}
