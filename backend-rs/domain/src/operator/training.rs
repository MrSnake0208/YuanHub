use super::*;
use chrono::{NaiveDate, Utc};
use uuid::Uuid;
pub mod daily;
pub mod lifecycle;
pub mod run;
mod settings;
mod snapshot;
pub use settings::templates;
pub use snapshot::schedule;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Workspace,
    SaveWorkspace,
    Schedule,
    SaveSchedule,
    Transition,
    Remove,
    ImportLocal,
    Reserve,
    SaveReserve,
    Templates,
    SaveTemplates,
    Daily,
    Adopt,
    Supplement,
    Complete,
    OpenCompletion,
    Review,
    Run,
    Replace,
    Cancel,
    Resolve,
}
impl Action {
    pub fn daily(self) -> bool {
        matches!(
            self,
            Self::Daily | Self::Adopt | Self::Supplement | Self::Complete | Self::OpenCompletion
        )
    }
    pub fn execution(self) -> bool {
        matches!(
            self,
            Self::Run | Self::Replace | Self::Cancel | Self::Resolve
        )
    }
    pub fn writes(self) -> bool {
        !matches!(
            self,
            Self::Workspace
                | Self::Schedule
                | Self::Reserve
                | Self::Templates
                | Self::Daily
                | Self::Review
                | Self::Run
        )
    }
}
pub fn today() -> String {
    crate::inventory::mailbox::business_day(Utc::now()).to_string()
}
pub const WORK: &str = "training_workspace_revision_conflict";
pub const SNAP: &str = "stamina_schedule_revision_conflict";
pub fn conflict(code: &str) -> Error {
    err(409, code, "Planner data changed; reload before saving")
}
pub fn bad(field: &str, msg: impl AsRef<str>) -> Error {
    located(
        err(422, "invalid_training_workspace", msg),
        None,
        Some(field),
    )
}
fn reserve_error(field: &str, msg: impl AsRef<str>) -> Error {
    located(
        err(422, "invalid_reserve_workspace", msg),
        None,
        Some(field),
    )
}
pub fn allowed(v: &Value, keys: &str) -> Result<()> {
    for k in obj(v, "request")?.keys() {
        if !keys.split_whitespace().any(|key| key == k) {
            return Err(bad(k, format!("Unknown field: {k}")));
        }
    }
    Ok(())
}
fn obj<'a>(v: &'a Value, k: &str) -> Result<&'a serde_json::Map<String, Value>> {
    v.as_object().ok_or_else(|| bad(k, "Expected object"))
}
fn list<'a>(v: &'a Value, k: &str) -> Result<&'a [Value]> {
    v.as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| bad(k, "Expected array"))
}
fn string<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v.as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| bad(k, "Expected nonempty text"))
}
fn ids<'a>(v: &'a Value, k: &str) -> Result<Vec<&'a str>> {
    let ids = list(v, k)?
        .iter()
        .map(|x| string(x, k))
        .collect::<Result<Vec<_>>>()?;
    if ids.iter().collect::<HashSet<_>>().len() != ids.len() {
        return Err(bad(k, "Duplicate IDs"));
    }
    Ok(ids)
}
fn int(v: &Value, k: &str, lo: i64, hi: i64) -> Result<i64> {
    v.as_i64()
        .filter(|x| (lo..=hi).contains(x))
        .ok_or_else(|| bad(k, format!("Expected integer {lo}..{hi}")))
}
pub fn revision(v: &Value, k: &str) -> Result<i64> {
    int(&v[k], k, 0, i64::MAX - 1)
}
fn version(v: &Value) -> Result<()> {
    if v["schema_version"].as_i64() != Some(1) {
        return Err(err(
            422,
            "unsupported_training_workspace_version",
            "Only schema_version 1 is supported",
        ));
    }
    revision(v, "expected_revision")?;
    if let Some(f) = v.get("client_features") {
        ids(f, "client_features")?;
    }
    Ok(())
}
pub fn strip(v: &mut Value, keys: &str) {
    if let Some(o) = v.as_object_mut() {
        for k in keys.split_whitespace() {
            o.shift_remove(k);
        }
    }
}
fn uuid(id: &str) -> bool {
    Uuid::parse_str(id).is_ok_and(|x| x.to_string().eq_ignore_ascii_case(id))
}
fn plan_id(id: &str) -> Result<()> {
    if id != "favorites" && !uuid(id) {
        return Err(bad("plan_id", "Plan id must be favorites or UUID"));
    }
    Ok(())
}
pub fn plan_index(v: &Value, id: &str) -> Result<usize> {
    plan_id(id)?;
    array(&v["plans"])
        .iter()
        .position(|p| p["id"] == id)
        .ok_or_else(|| err(404, "training_plan_not_found", "Training plan not found"))
}
pub fn date_ok(d: &str) -> bool {
    d.len() == 10 && d.parse::<NaiveDate>().is_ok_and(|n| n.to_string() == d)
}
fn date(d: &str) -> Result<&str> {
    if date_ok(d) {
        Ok(d)
    } else {
        Err(bad("date", "Invalid date"))
    }
}
fn day<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    let d = string(v, k)?;
    if d.len() != 10 {
        return Err(bad(k, "Invalid date"));
    }
    date(d)
}
fn levels(v: &Value) -> Result<()> {
    allowed(v, "fh ds yy experience")?;
    for k in ["fh", "ds", "yy", "experience"] {
        int(&v[k], k, 1, max_stage(k))?;
    }
    Ok(())
}
fn max_stage(k: &str) -> i64 {
    match k {
        "fh" | "ds" | "yy" => 12,
        "experience" => 8,
        _ => 0,
    }
}
fn status(v: &Value) -> &str {
    v["status"].as_str().unwrap_or("active")
}
#[derive(Default)]
pub struct Catalog {
    pub operators: HashMap<String, Value>,
    pub items: HashSet<String>,
}
impl Catalog {
    pub fn operator(&self, id: &str) -> Result<&Value> {
        self.operators
            .get(id)
            .ok_or_else(|| bad("operator_id", format!("Unknown operator: {id}")))
    }
}
pub fn empty_workspace() -> Value {
    json!({"schema_version":1,"active_plan_id":null,"training_levels":{"fh":12,"ds":12,"yy":12,"experience":8},"plans":[]})
}
pub fn empty_schedule() -> Value {
    json!({"schema_version":1,"rules_version":13,"timezone":"Asia/Shanghai","strategy":"overall","agent_order":[],"preferences":{"luoyang":0,"shouchun":0,"purchase_count":0},"manual_plans":{},"schedule":null})
}

pub fn workspace(mut v: Value, cat: &Catalog) -> Result<Value> {
    allowed(
        &v,
        "schema_version active_plan_id training_levels plans stamina_sources routine_defaults expected_revision client_features",
    )?;
    version(&v)?;
    levels(&v["training_levels"])?;
    if let Some(x) = v.get("stamina_sources") {
        settings::sources(x)?;
    }
    if let Some(x) = v.get("routine_defaults") {
        settings::defaults(x)?;
    }
    let mut seen = HashSet::new();
    for p in v["plans"]
        .as_array_mut()
        .ok_or_else(|| bad("plans", "Expected array"))?
    {
        allowed(
            p,
            "id name source operator_ids excluded_operator_ids targets status start_date paused_at",
        )?;
        if let Some(x) = p.get("status") {
            string(x, "plans.status")?;
        }
        if !matches!(status(p), "active" | "scheduled" | "paused") {
            return Err(bad("plans.status", "Invalid plan status"));
        }
        if let Some(x) = p.get("start_date") {
            if status(p) != "scheduled" {
                return Err(bad(
                    "plans.start_date",
                    "Only an unstarted plan can have a start date",
                ));
            }
            day(x, "plans.start_date")?;
        }
        if status(p) == "paused" {
            day(&p["paused_at"], "plans.paused_at")?;
        } else if p.get("paused_at").is_some() {
            return Err(bad(
                "plans.paused_at",
                "Only a paused plan can have a pause date",
            ));
        }
        let id = s(&p["id"]).to_owned();
        plan_id(&id)?;
        if !seen.insert(id.clone()) {
            return Err(bad("plans", "Duplicate plan id"));
        }
        let name = string(&p["name"], "plans.name")?.trim();
        if !(1..=40).contains(&len(name)) {
            return Err(bad("plans.name", "Plan name must contain 1..40 characters"));
        }
        p["name"] = json!(name);
        let fav = id == "favorites";
        if p["source"] != if fav { "favorites" } else { "custom" } {
            return Err(bad("plans.source", "Invalid plan source"));
        }
        for k in ["operator_ids", "excluded_operator_ids"] {
            for id in ids(&p[k], &format!("plans.{k}"))? {
                cat.operator(id)?;
            }
        }
        let targets = obj(&p["targets"], "plans.targets")?;
        if fav && !targets.is_empty() {
            return Err(bad("plans.targets", "Favorites targets use growth-targets"));
        }
        for (id, t) in targets {
            let c = cat.operator(id)?;
            allowed(t, "level elite star_level huaji")?;
            let level = int(&t["level"], "level", 0, 100)?;
            let elite = int(&t["elite"], "elite", 0, 17)?;
            if let Some(h) = t.get("huaji") {
                if t.get("star_level").is_some() {
                    return Err(bad(
                        "plans.targets.huaji",
                        "Conflicting target representations",
                    ));
                }
                current::patch_facts(h, c, &json!({"owned":true,"stage":null,"awakened":null}))?;
            } else {
                let n = int(
                    &t["star_level"],
                    "star_level",
                    0,
                    if c["sp_of"].is_null() { 31 } else { 5 },
                )?;
                if maximum(c) == 19 && n > 19 {
                    return Err(bad(
                        "plans.targets.star_level",
                        "Hidden rarity target requires review",
                    ));
                }
            }
            let max = growth::max_elite(level);
            if elite > max {
                return Err(bad(
                    "plans.targets.elite",
                    format!("Elite target exceeds the level limit {max}"),
                ));
            }
        }
    }
    if seen.is_empty() {
        if v.get("active_plan_id") != Some(&Value::Null) {
            return Err(bad(
                "active_plan_id",
                "Empty workspace must not have an active plan",
            ));
        }
    } else if !seen.contains(s(&v["active_plan_id"])) {
        return Err(bad(
            "active_plan_id",
            "Active plan must reference an existing plan",
        ));
    }
    strip(&mut v, "expected_revision");
    Ok(v)
}

fn reserve_fields(v: &Value, keys: &str, path: &str) -> Result<()> {
    for k in v
        .as_object()
        .ok_or_else(|| reserve_error(path, "须为对象"))?
        .keys()
    {
        if !keys.split_whitespace().any(|key| key == k) {
            return Err(reserve_error(&format!("{path}.{k}"), "不支持的字段"));
        }
    }
    Ok(())
}
fn reserve_int(v: &Value, path: &str, lo: i64, hi: i64) -> Result<i64> {
    int(v, path, lo, hi).map_err(|_| reserve_error(path, format!("须为 {lo}–{hi} 的整数")))
}
fn unique<'a>(v: &'a Value, path: &str, seen: &mut HashSet<&'a str>, msg: &str) -> Result<()> {
    let id = s(&v["id"]);
    if !uuid(id) {
        return Err(reserve_error(&format!("{path}.id"), "ID 须为 UUID"));
    }
    if !seen.insert(id) {
        return Err(reserve_error(&format!("{path}.id"), msg));
    }
    Ok(())
}
pub fn reserve(mut v: Value) -> Result<Value> {
    reserve_fields(
        &v,
        "schema_version expected_revision active_plan_id plans",
        "request",
    )?;
    reserve_int(&v["schema_version"], "schema_version", 1, 1)?;
    reserve_int(
        &v["expected_revision"],
        "expected_revision",
        0,
        i64::MAX - 1,
    )?;
    let mut seen = HashSet::new();
    for (i, p) in v["plans"]
        .as_array()
        .filter(|x| x.len() <= 50)
        .ok_or_else(|| reserve_error("plans", "最多保存 50 个方案"))?
        .iter()
        .enumerate()
    {
        let path = format!("plans[{i}]");
        reserve_fields(p, "id name demands", &path)?;
        unique(p, &path, &mut seen, "方案 ID 不可重复")?;
        let name = s(&p["name"]);
        if name.trim().is_empty() || len(name) > 40 {
            return Err(reserve_error(
                &format!("{path}.name"),
                "方案名称须为 1–40 字符",
            ));
        }
        let mut demands = HashSet::new();
        for (j, d) in p["demands"]
            .as_array()
            .filter(|x| x.len() <= 50)
            .ok_or_else(|| reserve_error(&format!("{path}.demands"), "每个方案最多 50 组需求"))?
            .iter()
            .enumerate()
        {
            let path = format!("{path}.demands[{j}]");
            reserve_fields(d, "id count attribute profession current target", &path)?;
            unique(d, &path, &mut demands, "需求 ID 不可重复")?;
            reserve_int(&d["count"], &format!("{path}.count"), 1, 999)?;
            if !matches!(
                s(&d["attribute"]),
                "风" | "火" | "地" | "水" | "阴" | "阳" | "混沌"
            ) {
                return Err(reserve_error(
                    &format!("{path}.attribute"),
                    "请选择有效属性",
                ));
            }
            if !matches!(
                s(&d["profession"]),
                "破军" | "龙盾" | "岐黄" | "神纪" | "诡道"
            ) {
                return Err(reserve_error(
                    &format!("{path}.profession"),
                    "请选择有效职业",
                ));
            }
            for k in ["current", "target"] {
                let x = &d[k];
                let path = format!("{path}.{k}");
                reserve_fields(
                    x,
                    if k == "current" {
                        "level elite breakthrough_stage"
                    } else {
                        "level elite"
                    },
                    &path,
                )?;
                let level = reserve_int(&x["level"], &format!("{path}.level"), 0, 100)?;
                reserve_int(
                    &x["elite"],
                    &format!("{path}.elite"),
                    0,
                    growth::max_elite(level),
                )?;
                if !x["breakthrough_stage"].is_null() {
                    let key = format!("{path}.breakthrough_stage");
                    if !current::valid(level, reserve_int(&x["breakthrough_stage"], &key, 0, 9)?) {
                        return Err(reserve_error(&key, "突破状态与当前等级不匹配"));
                    }
                }
            }
            for k in ["level", "elite"] {
                if d["target"][k].as_i64() < d["current"][k].as_i64() {
                    return Err(reserve_error(
                        &format!("{path}.target.{k}"),
                        "目标不得低于当前值",
                    ));
                }
            }
        }
    }
    if if seen.is_empty() {
        v.get("active_plan_id") != Some(&Value::Null)
    } else {
        !seen.contains(s(&v["active_plan_id"]))
    } {
        return Err(reserve_error(
            "active_plan_id",
            "请选择当前方案，空工作区须为 null",
        ));
    }
    strip(&mut v, "expected_revision");
    Ok(v)
}
fn truth(x: &Value) -> bool {
    x == true || s(x).trim() == "true" || x.as_i64().is_some_and(|i| i != 0)
}

#[cfg(test)]
mod tests;
