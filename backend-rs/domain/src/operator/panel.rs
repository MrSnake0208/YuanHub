use super::*;
use serde::Serialize;
use std::sync::Arc;
pub(crate) mod rules;
pub use rules::{Rules, wear_restrictions};
use rules::{Attributes, wearable};
mod garrison;
#[cfg(test)]
mod tests;

pub const SLOTS: [&str; 6] = [
    "main1", "main2", "main3", "support1", "support2", "support3",
];
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Preview,
    Current,
    Garrison,
}
pub struct Request {
    pub account: String,
    pub ids: Vec<String>,
    action: Action,
    body: Value,
}
fn bad(field: &str) -> Error {
    located(
        err(422, "panel_invalid_input", "Invalid panel input"),
        None,
        Some(field),
    )
}
fn check(v: &Value, keys: &str) -> Result<()> {
    if only(v, keys) {
        Ok(())
    } else {
        Err(bad("request"))
    }
}
fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key]
        .as_str()
        .filter(|x| !x.trim().is_empty() && len(x) <= 128)
        .ok_or_else(|| bad(key))
}
fn integer(v: &Value, key: &str) -> Result<Option<i64>> {
    if v[key].is_null() {
        return Ok(None);
    }
    v[key]
        .as_i64()
        .filter(|i| i32::try_from(*i).is_ok())
        .map(Some)
        .ok_or_else(|| bad(key))
}
impl Request {
    pub fn parse(action: Action, body: Value) -> Result<Self> {
        let mut ids = vec![];
        match action {
            Action::Preview => {
                check(
                    &body,
                    "account_id operator_id level level_breakthrough_stage elite huaji oddities loadout scene",
                )?;
                if body
                    .get("scene")
                    .is_some_and(|v| v != "normal" && v != "dungeon")
                {
                    return Err(bad("scene"));
                }
            }
            Action::Current => {
                check(&body, "account_id operator_ids")?;
                let values = array(&body["operator_ids"]);
                if !(1..=100).contains(&values.len()) {
                    return Err(bad("operator_ids"));
                }
                for v in values {
                    if !(1..=128).contains(&len(s(v))) || ids.iter().any(|id| id == s(v)) {
                        return Err(bad("operator_ids"));
                    }
                    ids.push(s(v).to_owned());
                }
            }
            Action::Garrison => {
                check(&body, "account_id targets max_options_per_target")?;
                let targets = array(&body["targets"]);
                if !(1..=40).contains(&targets.len()) {
                    return Err(bad("targets"));
                }
                for t in targets {
                    check(t, "operator_id stat threshold")?;
                    if !matches!(text(t, "stat")?, "attack" | "hp") {
                        return Err(bad("stat"));
                    }
                    if integer(t, "threshold")?.unwrap_or(0) <= 0 {
                        return Err(bad("threshold"));
                    }
                    ids.push(text(t, "operator_id")?.into());
                }
                if body.get("max_options_per_target").is_some()
                    && !matches!(integer(&body, "max_options_per_target")?, Some(1..=16))
                {
                    return Err(bad("max_options_per_target"));
                }
            }
        }
        let account = text(&body, "account_id")?.into();
        Ok(Self {
            account,
            ids,
            action,
            body,
        })
    }
    pub fn after_owner(&mut self) -> Result<()> {
        if self.action == Action::Preview {
            self.ids = vec![text(&self.body, "operator_id")?.into()]
        }
        Ok(())
    }
}

#[derive(Serialize, Default, Clone)]
struct Panel<'a> {
    status: &'static str,
    attack: Option<i64>,
    hp: Option<i64>,
    missing_fields: Vec<String>,
    reason: Option<&'static str>,
    rule_version: Option<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    assumed_fields: Vec<String>,
}
struct Input {
    level: Option<i64>,
    stage: Option<i64>,
    elite: Option<i64>,
    facts: Value,
    hp: Option<f64>,
    attack: Option<f64>,
    legacy: bool,
    dungeon: bool,
}
type Slots<'a> = Vec<(&'a str, &'a str)>;
pub struct Snapshot {
    pub rules: Option<Arc<Rules>>,
    pub catalog: HashMap<String, Value>,
    pub entries: serde_json::Map<String, Value>,
    pub state: Value,
    pub equipped: Value,
}
impl Snapshot {
    pub fn run(&self, r: &Request) -> Result<Value> {
        let ctx = Context::new(self);
        match r.action {
            Action::Preview => ctx.preview(&r.ids[0], &r.body),
            Action::Current => Ok(Value::Object(
                r.ids
                    .iter()
                    .map(|id| (id.clone(), json!(ctx.saved(id, &ctx.slots(id)))))
                    .collect(),
            )),
            Action::Garrison => Ok(ctx.search(&r.body)),
        }
    }
    pub fn match_entries(&self) -> Value {
        let ctx = Context::new(self);
        let mut out = json!({});
        for (id, raw) in &self.entries {
            let entry =
                super::current::display(raw, self.catalog.get(id).unwrap_or(&Value::Null), true);
            let h = &entry["huaji"];
            let stars = h["stage"]
                .as_i64()
                .filter(|n| h["owned"] == true && (1..=25).contains(n))
                .map(|n| (n - 1) / 6 + 1);
            let level = entry["level"].as_i64().filter(|n| *n > 0);
            let elite = entry["elite"]
                .as_i64()
                .filter(|n| *n >= 0 && level.is_some());
            let p = ctx.saved(id, &ctx.slots(id));
            let mut panel = json!({"status":p.status,"attack":p.attack.filter(|_|p.status=="calculated"),"hp":p.hp.filter(|_|p.status=="calculated"),"reason":p.reason});
            if !p.assumed_fields.is_empty() {
                panel["assumed_fields"] = json!(p.assumed_fields)
            }
            let loads = array(&entry["disc_loadouts"])
                .iter()
                .map(|l| {
                    let names = array(&l["discs"])
                        .iter()
                        .map(|d| &d["ot_name"])
                        .collect::<Vec<_>>();
                    json!({"id":l["id"],"name":l["name"],"discs":names})
                })
                .collect::<Vec<_>>();
            let mut slots = Value::Null;
            let (mut main, mut assist) = (vec![], vec![]);
            if ctx.generation_ok
                && !self.state.is_null()
                && let Some(e) = ctx.loadouts.get(id.as_str())
            {
                let mut valid = true;
                for k in SLOTS {
                    let name = e[k]
                        .as_str()
                        .and_then(|i| ctx.inventory.get(i))
                        .and_then(|v| v["name"].as_str())
                        .filter(|v| !v.trim().is_empty());
                    if let Some(n) = name {
                        if k.starts_with("main") {
                            main.push(n)
                        } else {
                            assist.push(n)
                        }
                    } else if !e[k].is_null() {
                        valid = false
                    }
                    slots[k] = json!(name)
                }
                if !valid {
                    slots = Value::Null
                }
            }
            out[id] = json!({"owned":h["owned"],"level":level,"elite":elite,"stars":stars,"panel":panel,"discs":loads.iter().map(|v|&v["discs"]).collect::<Vec<_>>(),"main_stars":main,"assist_stars":assist,"disc_loadouts":loads,"star_slots":slots});
        }
        out
    }
    pub fn shared_panels(&self) -> Value {
        let ctx = Context::new(self);
        Value::Object(
            self.entries
                .keys()
                .map(|id| (id.clone(), json!(ctx.saved(id, &ctx.slots(id)))))
                .collect(),
        )
    }
}
struct Context<'a> {
    data: &'a Snapshot,
    inventory: HashMap<&'a str, &'a Value>,
    loadouts: HashMap<&'a str, &'a Value>,
    generation_ok: bool,
}
fn number(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}
impl<'a> Context<'a> {
    fn new(data: &'a Snapshot) -> Self {
        Self {
            data,
            inventory: array(&data.state["inventory"])
                .iter()
                .map(|x| (s(&x["instance_id"]), x))
                .collect(),
            loadouts: array(&data.equipped["loadouts"])
                .iter()
                .map(|x| (s(&x["operator_id"]), &x["slots"]))
                .collect(),
            generation_ok: data.equipped.is_null()
                || number(&data.equipped["generation"]) == number(&data.state["generation"]),
        }
    }
    fn slots(&self, id: &str) -> Slots<'a> {
        let Some(&v) = self.loadouts.get(id) else {
            return vec![];
        };
        SLOTS
            .iter()
            .filter_map(|&k| v[k].as_str().map(|n| (k, n)))
            .collect()
    }
    fn unavailable(&self, reason: &'static str) -> Panel<'a> {
        Panel {
            status: "unsupported",
            reason: Some(reason),
            rule_version: self.data.rules.as_ref().map(|r| r.version.as_str()),
            ..Default::default()
        }
    }
    fn legacy(&self, id: &str) -> bool {
        !self.loadouts.contains_key(id)
            && self
                .data
                .entries
                .get(id)
                .is_some_and(|e| !array(&e["star_stones"]).is_empty())
    }
    fn saved(&self, id: &str, slots: &Slots) -> Panel<'a> {
        let (Some(c), Some(e)) = (self.data.catalog.get(id), self.data.entries.get(id)) else {
            return self.unavailable("operator_unavailable");
        };
        let odd = |k: &str| {
            Some(
                e["combat_stats"]["oddities"][k]["current"]
                    .as_f64()
                    .unwrap_or(0.0),
            )
        };
        let input = Input {
            level: e["level"].as_i64(),
            stage: e["level_breakthrough_stage"].as_i64(),
            elite: e["elite"].as_i64(),
            facts: current::display_facts(e, c),
            hp: odd("hp"),
            attack: odd("attack"),
            legacy: self.legacy(id),
            dungeon: false,
        };
        self.calculate(c, id, input, slots, false)
            .unwrap_or_else(|_| self.unavailable("operator_unavailable"))
    }
    fn preview(&self, id: &str, b: &Value) -> Result<Value> {
        let Some(c) = self.data.catalog.get(id) else {
            return Ok(json!(self.unavailable("operator_unavailable")));
        };
        let h = &b["huaji"];
        check(h, "owned stage awakened")?;
        if !h["owned"].is_boolean() {
            return Err(bad("huaji.owned"));
        }
        if !h["awakened"].is_null() && !h["awakened"].is_boolean() {
            return Err(bad("huaji.awakened"));
        }
        integer(h, "stage")?;
        let facts = current::patch_facts(h, c, &json!({})).map_err(|e| {
            if e.1["code"] == "awakening_not_supported" {
                bad("huaji.awakened")
            } else {
                e
            }
        })?;
        let odd = &b["oddities"];
        check(odd, "hp attack")?;
        let mut slots = vec![];
        if let Some(v) = b.get("loadout") {
            check(v, &SLOTS.join(" "))?;
            for (k, x) in v.as_object().ok_or_else(|| bad("request"))? {
                if x.is_null() {
                    continue;
                }
                if !(1..=128).contains(&len(s(x))) {
                    return Err(bad(&format!("loadout.{k}")));
                }
                slots.push((k.as_str(), s(x)));
            }
        } else {
            slots = self.slots(id)
        }
        let input = Input {
            level: integer(b, "level")?,
            stage: integer(b, "level_breakthrough_stage")?,
            elite: integer(b, "elite")?,
            facts,
            hp: integer(odd, "hp")?.map(|x| x as f64),
            attack: integer(odd, "attack")?.map(|x| x as f64),
            legacy: b.get("loadout").is_none() && self.legacy(id),
            dungeon: b["scene"] == "dungeon",
        };
        Ok(json!(self.calculate(c, id, input, &slots, true)?))
    }
    fn calculate(
        &self,
        c: &Value,
        id: &str,
        input: Input,
        slots: &Slots,
        strict: bool,
    ) -> Result<Panel<'a>> {
        let Some(rules) = &self.data.rules else {
            return Ok(self.unavailable("rules_unavailable"));
        };
        if input.facts["owned"] != true {
            return Ok(self.unavailable("not_owned"));
        }
        let Some(rule) = rules.operators.get(id) else {
            return Ok(self.unavailable("operator_unsupported"));
        };
        if c["rarity"] != rule.rarity || maximum(c) != rule.max_star {
            return Ok(self.unavailable("catalog_mismatch"));
        }
        let mut panel = Panel {
            status: "incomplete",
            rule_version: Some(&rules.version),
            ..Default::default()
        };
        let awake = input.facts["awakened"] == true;
        let star = input.facts["stage"].as_i64().or(awake.then_some(25));
        for (key, missing) in [
            (
                "level",
                input.level.is_none() || !strict && input.level == Some(0),
            ),
            ("elite", input.elite.is_none()),
            ("huaji.stage", star.is_none()),
            ("oddities.hp", input.hp.is_none()),
            ("oddities.attack", input.attack.is_none()),
            ("loadout", input.legacy || !self.generation_ok),
        ] {
            if missing {
                panel.missing_fields.push(key.into())
            }
        }
        if !panel.missing_fields.is_empty() {
            return Ok(panel);
        }
        let (Some(level), Some(potential), Some(star), Some(odd_hp), Some(odd_attack)) =
            (input.level, input.elite, star, input.hp, input.attack) else {
            return Ok(panel);
        };
        let mut assumed = vec![];
        let result = (|| -> std::result::Result<Attributes, (String, &'static str)> {
            if odd_hp.fract() != 0.0 || odd_attack.fract() != 0.0 {
                return Err(("oddities".into(), "invalid"));
            }
            let mut seen = HashSet::new();
            if slots.iter().any(|(_, instance)| !seen.insert(instance)) {
                return Err(("loadout".into(), "duplicate_instance"));
            }
            let mut selected = vec![];
            for &(k, instance) in slots {
                let Some(&item) = self.inventory.get(instance) else {
                    return Err((format!("loadout.{k}"), "instance_unavailable"));
                };
                if item["kind"]
                    != if k.starts_with("main") {
                        "main"
                    } else {
                        "support"
                    }
                {
                    return Err((format!("loadout.{k}"), "invalid_slot"));
                }
                if !wearable(s(&item["name"]), c) {
                    return Err((format!("loadout.{k}"), "operator_restriction"));
                }
                selected.push((k, item));
            }
            if let Some((k, _)) = selected.iter().find(|(_, v)| v["quality"] != "orange") {
                return Err((format!("loadout.{k}"), "quality_unsupported"));
            }
            let mut stones = vec![];
            for (k, item) in selected {
                let stone = rules
                    .orange
                    .get(s(&item["name"]))
                    .filter(|r| item["kind"] == r.kind)
                    .ok_or_else(|| (format!("loadout.{k}"), "unsupported"))?;
                stones.push((k, item, stone));
            }
            let mut level = level;
            if !(1..=100).contains(&level) {
                return Err(("level".into(), "invalid"));
            }
            if input.stage.is_some_and(|x| !current::valid(level, x)) {
                return Err(("level_breakthrough_stage".into(), "invalid"));
            }
            let stage = if input.dungeon && level > 40 {
                level = 40;
                4
            } else {
                input.stage.unwrap_or_else(|| {
                    if level < 100 && level % 10 == 0 {
                        assumed.push("level_breakthrough_stage".into())
                    }
                    (level - 1) / 10
                })
            };
            if !(0..=17).contains(&potential) {
                return Err(("potential".into(), "invalid"));
            }
            let Some(star_stats) = rule.star.get(&star) else {
                return Err(("huaji.stage".into(), "invalid"));
            };
            if awake && rule.awake.is_none() {
                return Err(("huaji.awakened".into(), "unsupported"));
            }
            if awake && star != 25 {
                return Err(("huaji.awakened".into(), "requires_five_star"));
            }
            let [at, hp, _] = current::combat::limits(c)
                .map_err(|_| ("rarity".into(), "unsupported"))?;
            let mut total = Attributes {
                hp: odd_hp as i64,
                attack: odd_attack as i64,
                ..Default::default()
            };
            if !(0..=hp).contains(&total.hp) {
                return Err(("oddity_hp".into(), "invalid"));
            }
            if !(0..=at).contains(&total.attack) {
                return Err(("oddity_attack".into(), "invalid"));
            }
            total += rule.base;
            total += rule.experience[&level];
            total += rule.breakthrough[&stage];
            total += *star_stats;
            if let Some(p) = rule.potential.get(&potential) {
                total += p.attributes
            }
            for (_, extra) in rule.potential_extra.range(..=potential) {
                total += *extra
            }
            if awake && let Some(bonus) = rule.awake {
                total += bonus
            }
            let series: HashSet<_> = stones.iter().map(|(_, _, r)| r.series).collect();
            if series.len() != stones.len() {
                return Err(("stones".into(), "duplicate_series"));
            }
            for (k, item, stone) in stones {
                let l = number(&item["level"]);
                if !(1..=stone.max_level).contains(&l) {
                    return Err((format!("loadout.{k}.level"), "invalid"));
                }
                let min = (l - 1) / 10;
                let max = (l / 10).min(stone.max_level / 10 - 1);
                let stage = item["breakthrough_stage"].as_i64().unwrap_or_else(|| {
                    if min != max {
                        assumed.push(format!("loadout.{k}"))
                    }
                    min
                });
                if !(min..=max).contains(&stage) {
                    return Err((format!("loadout.{k}.breakthrough_stage"), "invalid"));
                }
                total += stone.levels[&l];
                total += stone.breakthrough[&stage];
            }
            for bond in &rules.bonds {
                if bond.series.iter().all(|x| series.contains(x)) {
                    total += bond.qualities[&5]
                }
            }
            Ok(total)
        })();
        match result {
            Ok(t) => {
                panel.status = "calculated";
                panel.hp = Some(t.hp * (10000 + t.hp_percent) / 10000);
                panel.attack = Some(t.attack * (10000 + t.attack_percent) / 10000);
                panel.assumed_fields = assumed;
            }
            Err((field, reason)) => {
                if strict && !matches!(reason, "missing" | "unsupported" | "quality_unsupported") {
                    return Err(bad(&field));
                }
                panel.missing_fields.push(field);
                panel.reason = Some(reason);
            }
        }
        Ok(panel)
    }
}
pub fn reference(rules: Option<Arc<Rules>>, c: &Value, entry: &Value, state: &Value) -> Value {
    if !array(&c["games"]).contains(&entry["game"]) {
        return Value::Null;
    }
    let id = s(&entry["operator_id"]);
    let data = Snapshot {
        rules,
        catalog: HashMap::new(),
        entries: Default::default(),
        state: Value::Null,
        equipped: Value::Null,
    };
    let input = Input {
        level: state["level"].as_i64(),
        stage: state["level_breakthrough_stage"].as_i64(),
        elite: state["elite"].as_i64(),
        facts: json!({"owned":true,"stage":state["stage"],"awakened":state["awakened"]}),
        hp: Some(number(&state["oddity_hp"]) as f64),
        attack: Some(number(&state["oddity_attack"]) as f64),
        legacy: false,
        dungeon: false,
    };
    if state["stage"].is_null() {
        return Value::Null;
    }
    match Context::new(&data).calculate(c, id, input, &vec![], false) {
        Ok(p) if p.status == "calculated" && p.assumed_fields.is_empty() => {
            json!({"hp":p.hp,"attack":p.attack})
        }
        _ => Value::Null,
    }
}
