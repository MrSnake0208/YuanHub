//! Private lookup tables are deserialized only after digest verification.
use super::*;
use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};

pub fn unavailable() -> Error {
    err(503, "growth_unavailable", "当前环境尚无可用的成长模型")
}
fn mismatch() -> Error {
    err(422, "growth_invalid", "请核对密探、养成状态和实测记录")
}
fn malformed() -> Error {
    err(422, "growth_invalid", "成长反推请求格式无效")
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action { Context, Resolve, Preview, Export }
impl Action {
    pub fn name(self) -> &'static str {
        match self {
            Self::Context => "context",
            Self::Resolve => "resolve",
            Self::Preview => "preview",
            Self::Export => "export",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample { level: i32, stage: i32, hp: i32, attack: i32 }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    version: String,
    rarity: i32,
    job: String,
    samples: Vec<Sample>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preview {
    query: Query,
    level: i32,
    stage: i32,
    elite: i32,
    star: i32,
    awakened: bool,
    alternate: bool,
    sparse: bool,
    reference: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Export {
    query: Query,
    version: String,
    pub operator_id: String,
    source_id: String,
    alternate: bool,
    sparse: bool,
}
pub enum Request { Context, Resolve(Query), Preview(Preview), Export(Export) }
impl Request {
    pub fn parse(action: Action, value: Value) -> Result<Self> {
        if action == Action::Context { return Ok(Self::Context); }
        let query = if action == Action::Resolve { &value } else { &value["query"] };
        if !query["samples"].as_array().is_some_and(|v| v.len() <= 110 && v.iter().all(Value::is_object)) {
            return Err(malformed());
        }
        match action {
            Action::Context => Ok(Self::Context),
            Action::Resolve => serde_json::from_value(value).map(Self::Resolve),
            Action::Preview => serde_json::from_value(value).map(Self::Preview),
            Action::Export => serde_json::from_value(value).map(Self::Export),
        }.map_err(|_| malformed())
    }
    pub fn expected(&self) -> Result<Option<&str>> {
        Ok(Some(match self {
            Self::Context => return Ok(None),
            Self::Resolve(q) => &q.version,
            Self::Preview(p) => &p.query.version,
            Self::Export(e) => {
                if !(1..=64).contains(&e.version.len())
                    || !e.version.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
                    || !(1..=12).contains(&e.source_id.len()) || !e.source_id.bytes().all(|b| b.is_ascii_digit())
                    || !(1..=128).contains(&e.operator_id.len())
                    || !e.operator_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                { return Err(mismatch()); }
                &e.query.version
            }
        }))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    tiers: IndexMap<i32, Tier>,
    refs: Vec<Reference>,
    extras: IndexMap<i32, Vec<i32>>,
    awake: Vec<i32>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    name: String, job: String, rarity: i32, index: usize, alternate: bool, sparse: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tier { base: IndexMap<String, Vec<i32>>, curves: Vec<Curve> }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Curve {
    plan: Vec<i32>,
    level: Vec<Vec<i32>>,
    br: Vec<Vec<i32>>,
    potential: Vec<Vec<i32>>,
    star: Vec<Vec<i32>>,
    alternate: Vec<i32>,
}
impl Curve {
    fn value(&self, level: i32, stage: i32) -> Result<(i32, i32)> {
        let l = pair(self.level.get((level - 1) as usize).ok_or_else(unavailable)?)?;
        let b = pair(self.br.get(stage as usize).ok_or_else(unavailable)?)?;
        Ok((l.0.wrapping_add(b.0), l.1.wrapping_add(b.1)))
    }
}
fn pair(row: &[i32]) -> Result<(i32, i32)> {
    match row {
        [a, b, ..] => Ok((*a, *b)),
        _ => Err(unavailable()),
    }
}
fn recommend(curves: &[&Curve], samples: &[Sample]) -> Result<Value> {
    if curves.len() < 2 { return Ok(Value::Null); }
    let mut ordered: Vec<_> = samples.iter().filter(|s| s.level > 1).collect();
    ordered.sort_by_key(|s| (s.level, s.stage));
    if let Some(&next) = curves[0].plan.get(ordered.len())
        && ordered.iter().all(|s| s.stage == (s.level - 1) / 10)
        && curves.iter().all(|c| c.plan.iter().take(ordered.len()+1).copied()
            .eq(ordered.iter().map(|s| s.level).chain([next])))
    {
        return Ok(json!({"level":next,"after":false}));
    }
    let last = ordered.last();
    let mut best = Value::Null;
    let mut smallest = curves.len();
    for level in last.map_or(2, |s| s.level)..=100 {
        let before = (level - 1) / 10;
        for stage in before..=(level / 10).min(9) {
            if last.is_some_and(|s| s.level == level && stage <= s.stage) { continue; }
            let mut groups = HashMap::new();
            for curve in curves {
                *groups.entry(curve.value(level, stage)?).or_insert(0usize) += 1;
            }
            let worst = groups.into_values().max().ok_or_else(unavailable)?;
            if worst < smallest {
                best = json!({"level":level,"after":stage != before});
                if worst == 1 { return Ok(best); }
                smallest = worst;
            }
        }
    }
    Ok(best)
}

#[derive(Serialize, Default, Copy, Clone)]
#[serde(rename_all = "camelCase")]
struct Attributes { hp: i64, hp_percent: i64, attack: i64, attack_percent: i64 }
fn attrs(row: &[i32]) -> Result<Attributes> {
    let (hp, attack) = pair(row)?;
    Ok(Attributes { hp: hp.into(), attack: attack.into(), ..Default::default() })
}
fn percent(row: &[i32]) -> Result<Attributes> {
    let (hp, attack) = pair(row)?;
    Ok(Attributes { hp_percent: hp.into(), attack_percent: attack.into(), ..Default::default() })
}
impl Curve {
    fn star(&self, i: usize, alternate: bool) -> Result<Attributes> {
        let row = self.star.get(i).ok_or_else(unavailable)?;
        let mut a = attrs(row)?;
        if alternate { a.attack = i64::from(*self.alternate.get(i).ok_or_else(unavailable)?); }
        a.hp_percent = i64::from(*row.get(2).ok_or_else(unavailable)?);
        a.attack_percent = a.hp_percent;
        Ok(a)
    }
}

impl Model {
    pub fn context(&self, version: &str, export: bool) -> Value {
        let jobs: IndexSet<_> = self.tiers.values().flat_map(|t| t.base.keys()).collect();
        let refs: Vec<_> = self.refs.iter().map(|r| json!({
            "name":r.name,"rarity":r.rarity,"job":r.job,"sparse":r.sparse,"alternate":r.alternate
        })).collect();
        json!({"version":version,"can_export":export,"jobs":jobs,"references":refs})
    }
    fn matches(&self, q: &Query) -> Result<(&[i32], Vec<&Curve>)> {
        let tier = self.tiers.get(&q.rarity).ok_or_else(mismatch)?;
        let base = tier.base.get(&q.job).ok_or_else(mismatch)?;
        let (hp, attack) = pair(base)?;
        let mut seen = HashSet::new();
        for s in &q.samples {
            if !seen.insert((s.level, s.stage)) || !current::valid(s.level.into(), s.stage.into())
                || !(1..=1_000_000).contains(&s.hp) || !(1..=1_000_000).contains(&s.attack)
            { return Err(mismatch()); }
        }
        let mut matches = vec![];
        'curve: for curve in &tier.curves {
            for s in &q.samples {
                let (h, a) = curve.value(s.level, s.stage)?;
                if hp.wrapping_add(h) != s.hp || attack.wrapping_add(a) != s.attack { continue 'curve; }
            }
            matches.push(curve);
        }
        Ok((base, matches))
    }
    pub fn resolve(&self, q: &Query) -> Result<Value> {
        let (base, curves) = self.matches(q)?;
        Ok(json!({"base":base,"count":curves.len(),"next":recommend(&curves, &q.samples)?}))
    }
    pub fn preview(&self, p: &Preview) -> Result<Value> {
        let (base, curves) = self.matches(&p.query)?;
        let reference = p.reference.as_ref().map(|name| {
            let mut refs = self.refs.iter().filter(|r| &r.name == name);
            refs.next().filter(|_| refs.next().is_none()).ok_or_else(mismatch)
        }).transpose()?;
        if !current::valid(p.level.into(), p.stage.into())
            || !(1..=growth::max_elite(p.level.into())).contains(&i64::from(p.elite))
            || !(1..=25).contains(&p.star) || p.awakened && p.star != 25
        { return Err(mismatch()); }
        let panel = |curve: &Curve, base: &[i32], rarity, alternate, sparse: bool| -> Result<Value> {
            let star = (p.star - 1) as usize;
            if star >= curve.star.len() || sparse && !star.is_multiple_of(6) || p.awakened && rarity == 3 {
                return Ok(Value::Null);
            }
            let mut parts = vec![attrs(base)?, curve.star(star, alternate)?,
                attrs(curve.level.get((p.level-1) as usize).ok_or_else(unavailable)?)?,
                attrs(curve.br.get(p.stage as usize).ok_or_else(unavailable)?)?,
                attrs(curve.potential.get((p.elite-1) as usize).ok_or_else(unavailable)?)?];
            for (&step, row) in &self.extras {
                if step <= p.elite { parts.push(percent(row)?); }
            }
            if p.awakened { parts.push(percent(&self.awake)?); }
            let stat = |raw: fn(&Attributes)->i64, bonus: fn(&Attributes)->i64| {
                parts.iter().map(raw).sum::<i64>()
                    .checked_mul(10_000 + parts.iter().map(bonus).sum::<i64>())
                    .map(|v| v / 10_000).ok_or_else(unavailable)
            };
            Ok(json!({"hp":stat(|a| a.hp, |a| a.hp_percent)?,
                "attack":stat(|a| a.attack, |a| a.attack_percent)?}))
        };
        let prediction = match curves.as_slice() {
            [c] => panel(c, base, p.query.rarity, p.alternate, p.sparse)?,
            _ => Value::Null,
        };
        let comparison = if let Some(r) = reference {
            let tier = self.tiers.get(&r.rarity).ok_or_else(unavailable)?;
            panel(tier.curves.get(r.index).ok_or_else(unavailable)?,
                tier.base.get(&r.job).ok_or_else(unavailable)?, r.rarity, r.alternate, r.sparse)?
        } else { Value::Null };
        Ok(json!({"prediction":prediction,"comparison":comparison}))
    }
    pub fn export(&self, e: &Export) -> Result<Value> {
        let (base, matches) = self.matches(&e.query)?;
        let [curve] = matches.as_slice() else { return Err(mismatch()); };
        let mut star = IndexMap::new();
        for i in 0..curve.star.len() {
            if !e.sparse || i.is_multiple_of(6) { star.insert(i+1, curve.star(i, e.alternate)?); }
        }
        let table = |rows: &[Vec<i32>], start: usize| rows.iter().enumerate()
            .map(|(i, row)| Ok((start+i, attrs(row)?))).collect::<Result<IndexMap<_, _>>>();
        let potential = curve.potential.iter().enumerate().map(|(i,row)|
            Ok((i+1, json!({"step":i+1,"attributes":attrs(row)?})))).collect::<Result<IndexMap<_, _>>>()?;
        let extras = self.extras.iter().map(|(&k,v)| Ok((k,percent(v)?))).collect::<Result<IndexMap<_, _>>>()?;
        let awake = (e.query.rarity != 3).then(|| percent(&self.awake)).transpose()?;
        Ok(json!({"id":format!("{}:operator:{}",e.version,e.source_id),"version":e.version,
            "sourceId":e.source_id,"operatorId":e.operator_id,"rarity":e.query.rarity,"maxStar":curve.star.len(),
            "base":attrs(base)?,"experience":table(&curve.level,1)?,"breakthrough":table(&curve.br,0)?,
            "star":star,"potential":potential,"potentialExtra":extras,"awake":awake}))
    }
}
impl Export {
    pub fn check_catalog(&self, entry: &Value) -> Result<()> {
        if entry["rarity"] != self.query.rarity || !array(&entry["sub_prof"]).iter().any(|v| v == &self.query.job)
            || self.sparse == entry["sp_of"].is_null()
        { return Err(mismatch()); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_sample_shape_and_export_id() {
        let q = json!({"version":"test","rarity":4,"job":"x","samples":[]});
        for bad in [json!(null), json!([null]), json!(vec![json!({});111]),
            json!([{"level":"1","stage":0,"hp":1,"attack":1}])] {
            let mut body = q.clone();
            body["samples"] = bad;
            assert!(matches!(Request::parse(Action::Resolve, body), Err(Error(422, _))));
        }
        let input = json!({"query":q,"operator_id":"a","source_id":"-1","version":"v",
            "alternate":false,"sparse":false});
        assert!(matches!(Request::parse(Action::Export,input).unwrap().expected(), Err(Error(422,_))));
    }

    #[test]
    fn disagreement_at_breakthrough_recommends_after() {
        let curve = |hp| Curve { plan: vec![], level: vec![vec![0,0];10], br: vec![vec![0,0],vec![hp,0]],
            star: vec![], alternate: vec![], potential: vec![] };
        let (a,b) = (curve(0),curve(1));
        assert_eq!(recommend(&[&a,&b], &[]).unwrap(),json!({"level":10,"after":true}));
        assert_eq!(recommend(&[&a], &[]).unwrap(),Value::Null);
        assert!(matches!(a.value(11,1), Err(Error(503,_))));
    }
}
