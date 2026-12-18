use super::*;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
type Table = BTreeMap<i64, Attributes>;

#[derive(Debug, Default, PartialEq, Eq, Deserialize, Clone, Copy)]
#[serde(default)]
pub(super) struct Attributes {
    pub hp: i64,
    pub attack: i64,
    pub hp_percent: i64,
    pub attack_percent: i64,
}
impl Attributes {
    fn valid(&self) -> bool {
        [self.hp, self.attack, self.hp_percent, self.attack_percent]
            .into_iter()
            .all(|n| (0..=1_000_000).contains(&n))
    }
}
impl std::ops::AddAssign for Attributes {
    // A validated bundle contributes at most 100 bonds, 6 stones and 17 extra steps.
    fn add_assign(&mut self, other: Self) {
        self.hp += other.hp;
        self.attack += other.attack;
        self.hp_percent += other.hp_percent;
        self.attack_percent += other.attack_percent;
    }
}
#[derive(Deserialize)]
pub(super) struct Potential {
    pub step: i64,
    pub attributes: Attributes,
}
#[derive(Deserialize)]
pub(super) struct Operator {
    id: String,
    version: String,
    source_id: String,
    operator_id: Option<String>,
    pub rarity: i64,
    pub max_star: i64,
    pub base: Attributes,
    pub experience: Table,
    pub breakthrough: Table,
    pub star: Table,
    pub potential: BTreeMap<i64, Potential>,
    pub potential_extra: Table,
    pub awake: Option<Attributes>,
}
#[derive(Deserialize)]
pub(super) struct Stone {
    id: String,
    version: String,
    source_id: String,
    pub series: i64,
    quality: i64,
    pub kind: String,
    pub max_level: i64,
    pub levels: Table,
    pub breakthrough: Table,
    name: String,
}
#[derive(Deserialize)]
pub(super) struct Bond {
    pub series: BTreeSet<i64>,
    pub qualities: Table,
}
#[derive(Deserialize)]
struct Set {
    id: String,
    games: Vec<String>,
    operator_count: usize,
    star_count: usize,
    kizunas: Vec<Bond>,
}
pub struct Rules {
    pub version: String,
    games: Vec<String>,
    pub(super) operators: HashMap<String, Operator>,
    pub(super) orange: HashMap<String, Stone>,
    pub(super) bonds: Vec<Bond>,
    pub(super) support: bool,
}
fn table(t: &Table, start: i64, end: i64) -> bool {
    t.keys().copied().eq(start..=end) && t.values().all(Attributes::valid)
}
impl Operator {
    fn valid(&self, version: &str) -> bool {
        self.version == version
            && self.id == format!("{version}:operator:{}", self.source_id)
            && (1..=12).contains(&self.source_id.len())
            && self.source_id.bytes().all(|b| b.is_ascii_digit())
            && (3..=5).contains(&self.rarity)
            && self.max_star == if self.rarity == 3 { 19 } else { 25 }
            && self.base.valid()
            && table(&self.experience, 1, 100)
            && table(&self.breakthrough, 0, 9)
            && (self.star.keys().copied().eq((1..=self.max_star).step_by(6))
                || self.star.keys().copied().eq(1..=self.max_star))
            && self.star.values().all(Attributes::valid)
            && self.potential.keys().copied().eq(1..=17)
            && self
                .potential
                .iter()
                .all(|(k, v)| *k == v.step && v.attributes.valid())
            && self
                .potential_extra
                .iter()
                .all(|(k, v)| (1..=17).contains(k) && v.valid())
            && self.awake.is_none_or(|v| self.rarity != 3 && v.valid())
    }
}
impl Stone {
    fn valid(&self, version: &str) -> bool {
        self.version == version
            && self.id == format!("{version}:star:{}", self.source_id)
            && self.name.trim() == self.name
            && (1..=256).contains(&len(&self.name))
            && matches!(self.series,101..=114|201..=224)
            && (1..=5).contains(&self.quality)
            && self.source_id == format!("{}{}", self.series, self.quality)
            && self.kind == if self.series < 200 { "main" } else { "support" }
            && self.max_level == [30, 40, 50, 60, 60][self.quality as usize - 1]
            && table(&self.levels, 1, self.max_level)
            && table(&self.breakthrough, 0, self.max_level / 10 - 1)
            && self.breakthrough[&0] == Attributes::default()
    }
}
impl Rules {
    pub fn validate_catalog(&self, catalog: &[Value]) -> Result<()> {
        let mut entries = HashMap::new();
        for row in catalog {
            let id = row["operator_id"].as_str().ok_or_else(storage)?;
            if entries.insert(id, row).is_some() {
                return Err(storage());
            }
        }
        for (id, rule) in &self.operators {
            let entry = entries.get(id.as_str()).ok_or_else(storage)?;
            if entry["rarity"] != rule.rarity || maximum(entry) != rule.max_star {
                return Err(storage());
            }
        }
        Ok(())
    }

    pub fn supports(&self, game: &str) -> bool {
        self.games.iter().any(|g| g == game)
    }
    pub fn load(
        game: &str,
        version: &str,
        set: Value,
        operators: Vec<Value>,
        stars: Vec<Value>,
    ) -> Result<Self> {
        let set: Set = serde_json::from_value(set).map_err(|_| storage())?;
        if set.id != version
            || !(1..=64).contains(&version.len())
            || !version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            || !set.games.iter().any(|g| g == game)
            || !set.games.iter().all(|g| game_ok(g))
            || !(1..=1000).contains(&operators.len())
            || set.operator_count != operators.len()
            || !(1..=1000).contains(&stars.len())
            || set.star_count != stars.len()
            || set.kizunas.len() > 100
        {
            return Err(storage());
        }
        let mut ids = HashSet::new();
        let mut mapped = HashMap::new();
        for row in operators {
            let op: Operator = serde_json::from_value(row).map_err(|_| storage())?;
            if !op.valid(version) || !ids.insert(op.source_id.clone()) {
                return Err(storage());
            }
            if let Some(id) = op.operator_id.clone()
                && (id.trim().is_empty() || mapped.insert(id, op).is_some())
            {
                return Err(storage());
            }
        }
        let mut series = HashMap::new();
        let mut orange = HashMap::new();
        let mut support = false;
        for row in stars {
            let stone: Stone = serde_json::from_value(row).map_err(|_| storage())?;
            if !stone.valid(version) {
                return Err(storage());
            }
            let (name, qualities) = series
                .entry(stone.series)
                .or_insert_with(|| (stone.name.clone(), HashSet::new()));
            if *name != stone.name || !qualities.insert(stone.quality) {
                return Err(storage());
            }
            support |= stone.kind == "support"
                && stone
                    .levels
                    .values()
                    .chain(stone.breakthrough.values())
                    .any(|a| *a != Attributes::default());
            if stone.quality == 5 {
                orange.insert(stone.name.clone(), stone);
            }
        }
        if series.len() != orange.len() || series.values().any(|(_, q)| q.len() != 5) {
            return Err(storage());
        }
        let mut seen = HashSet::new();
        for bond in &set.kizunas {
            if !(2..=3).contains(&bond.series.len())
                || !seen.insert(&bond.series)
                || !bond.series.iter().all(|k| series.contains_key(k))
                || !table(&bond.qualities, 1, 5)
            {
                return Err(storage());
            }
            support |= bond.series.iter().any(|n| *n >= 200);
        }
        Ok(Self {
            games: set.games,
            version: set.id,
            operators: mapped,
            orange,
            bonds: set.kizunas,
            support,
        })
    }
}

pub fn wear_restrictions() -> Result<&'static serde_json::Map<String, Value>> {
    static RESTRICTIONS: std::sync::LazyLock<Result<Value>> = std::sync::LazyLock::new(|| {
        serde_json::from_str(include_str!(
            "../../../../../backend/src/main/resources/star/wear-restrictions.json"
        ))
        .map_err(|_| storage())
    });
    RESTRICTIONS.as_ref().map_err(|_| storage())?.as_object().ok_or_else(storage)
}
pub(crate) fn restriction(name: &str) -> Result<Option<&'static Value>> {
    Ok(wear_restrictions()?.get(name))
}
pub(crate) fn wearable(name: &str, c: &Value) -> bool {
    let r = match restriction(name) {
        Ok(Some(rule)) => rule,
        Ok(None) => return true,
        Err(_) => return false,
    };
    let sub = !array(&r["subProf"]).is_empty();
    let allowed = array(&r[if sub { "subProf" } else { "prof" }]);
    array(&c[if sub { "sub_prof" } else { "prof" }])
        .iter()
        .any(|x| {
            let v = s(x).trim();
            if v.is_empty() || v == "未知" {
                return false;
            }
            let key = match (sub, v) {
                (true, "神纪") => "shenji",
                (true, "诡道") => "guidao",
                (true, "破军") => "pojun",
                (true, "岐黄") => "qihuang",
                (true, "龙盾") => "longdun",
                _ => v,
            };
            allowed.iter().any(|n| n == key)
        })
}
