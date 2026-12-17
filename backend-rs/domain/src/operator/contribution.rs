use super::*;
use crate::catalogs::instant;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
pub const KINDS: [&str; 4] = ["level", "xiuwei", "star", "oddity"];
pub const MAX: i64 = 8 * 1024 * 1024;
pub const IMAGE_ERROR: &str = "每张截图须为 8 MiB 以内的 JPG、PNG 或 WebP";
pub const DIRECT_ERROR: &str = "截图没有传完整或格式不对，请重新选择";
pub const MODE_ERROR: &str = "截图上传方式已变更，请刷新";
pub const UPDATED: &str = "共建资料有更新，请刷新后重试";
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Action {
    Window,
    Overview,
    Mine,
    Submit,
    Uploads,
    Direct,
    Withdraw,
    Reviews,
    Review,
    Reference,
    Configure,
    Progress,
}
impl Action {
    pub fn management(self) -> bool {
        matches!(
            self,
            Self::Reviews | Self::Review | Self::Reference | Self::Configure | Self::Progress
        )
    }
}
pub fn bad(m: impl AsRef<str>) -> Error {
    err(400, "bad_request", m)
}
pub fn missing(m: &str) -> Error {
    err(404, "missing", m)
}
pub fn conflict(m: &str) -> Error {
    err(409, "conflict", m)
}
#[derive(Deserialize, Serialize)]
struct Cultivation {
    level: Option<i32>,
    elite: Option<i32>,
    stage: Option<i32>,
    level_breakthrough_stage: Option<i32>,
    awakened: Option<bool>,
    oddity_attack: Option<i32>,
    oddity_hp: Option<i32>,
}
#[derive(Deserialize, Serialize)]
struct Reuse {
    kind: String,
    submission_id: String,
    index: Option<i32>,
}
#[derive(Deserialize, Serialize)]
struct Uploaded {
    asset_id: String,
    kind: String,
}
#[derive(Deserialize, Serialize)]
struct Submit {
    request_id: String,
    game: String,
    operator_id: String,
    target_id: String,
    cultivation: Cultivation,
    #[serde(default)]
    image_kinds: Vec<String>,
    #[serde(default)]
    reused_images: Vec<Reuse>,
    #[serde(default)]
    uploaded_assets: Vec<Uploaded>,
}
#[derive(Deserialize, Serialize)]
struct File {
    kind: String,
    mime: String,
    size: i64,
}
#[derive(Deserialize, Serialize)]
struct Uploads {
    request_id: String,
    game: String,
    operator_id: String,
    target_id: String,
    files: Vec<File>,
}
#[derive(Deserialize, Serialize)]
struct Entry {
    operator_id: String,
    game: String,
    preset: String,
    #[serde(default)]
    target_ids: Vec<String>,
}
#[derive(Deserialize, Serialize)]
struct Config {
    #[serde(default)]
    expected_revision: i64,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    game: String,
    entries: Vec<Entry>,
}
#[derive(Deserialize, Serialize)]
struct Progress {
    game: String,
    operator_id: String,
    target_ids: Vec<String>,
    organized: Option<bool>,
}
#[derive(Deserialize, Serialize)]
struct Mark {
    image: i32,
    x: f64,
    y: f64,
}
#[derive(Deserialize, Serialize)]
struct Review {
    decision: String,
    #[serde(default)]
    target_ids: Vec<String>,
    reason: Option<String>,
    problem: Option<Mark>,
    cultivation: Option<Cultivation>,
}
pub fn bind(action: Action, body: Value) -> Option<Value> {
    fn dto<T: serde::de::DeserializeOwned + Serialize>(v: Value) -> Option<Value> {
        serde_json::to_value(serde_json::from_value::<T>(v).ok()?).ok()
    }
    match action {
        Action::Configure => dto::<Config>(body),
        Action::Progress => dto::<Progress>(body),
        Action::Review => dto::<Review>(body),
        Action::Reference => dto::<Cultivation>(body),
        Action::Uploads => dto::<Uploads>(body),
        Action::Submit | Action::Direct => dto::<Submit>(body),
        _ => Some(body),
    }
}
pub fn cultivation(v: &Value) -> Value {
    fields(
        v,
        "level elite stage level_breakthrough_stage awakened oddity_attack oddity_hp",
    )
}
pub fn validate(v: &Value) -> Result<()> {
    let level = v["level"].as_i64();
    if level.is_some_and(|n| !(1..=100).contains(&n))
        || v["elite"].as_i64().is_some_and(|n| !(1..=17).contains(&n))
        || v["stage"].as_i64().is_some_and(|n| !(1..=25).contains(&n))
        || v["level_breakthrough_stage"]
            .as_i64()
            .is_some_and(|n| !current::valid(level.unwrap_or(0), n))
        || v["awakened"] == true && v["stage"] != 25
    {
        return Err(bad("请核对等级、修为、突破和化极状态"));
    }
    if ["oddity_hp", "oddity_attack"]
        .iter()
        .any(|&k| v[k].as_i64().is_some_and(|n| n < 0))
    {
        return Err(bad("攻击蝶和生命蝶须为 0 到 2147483647 的整数"));
    }
    Ok(())
}
pub fn key(e: &Value) -> String {
    format!("{}:{}", s(&e["game"]), s(&e["operator_id"]))
}
pub fn target(e: &Value, t: &Value) -> String {
    format!("{}:{}", key(e), s(t))
}
pub fn entry<'a>(campaign: &'a Value, v: &Value) -> Result<&'a Value> {
    array(&campaign["entries"])
        .iter()
        .find(|e| e["game"] == v["game"] && e["operator_id"] == v["operator_id"])
        .ok_or_else(|| conflict("这位密探已从征集名单移除，请刷新"))
}
pub fn open(c: &Value, now: DateTime<Utc>) -> Result<bool> {
    Ok(instant(&c["starts_at"])? <= now && now < instant(&c["ends_at"])?)
}
pub fn covered(v: &Value, e: &Value) -> Value {
    let t = s(&v["target_id"]);
    let mut ids = vec![];
    if let Some((k, n)) = t.split_once('-')
        && let Ok(n) = n.parse::<i32>()
    {
        if k == "break" {
            ids.push(json!(format!("level-{n}")))
        }
        if k == "level" && n > 1 {
            ids.push(json!(format!("level-{}", n - 1)))
        }
    }
    ids.push(json!(t));
    ids.retain(|x| array(&e["target_ids"]).contains(x));
    Value::Array(ids)
}
fn unique(v: &[Value]) -> bool {
    v.iter().map(s).collect::<HashSet<_>>().len() == v.len()
}
fn resolve(e: &Value) -> Option<Value> {
    let full: Vec<_> = (1..=100)
        .map(|n| json!(format!("level-{n}")))
        .chain((10..=90).step_by(10).map(|n| json!(format!("break-{n}"))))
        .chain((2..=17).map(|n| json!(format!("xiuwei-{n}"))))
        .collect();
    let high: Vec<_> = (13..=19)
        .map(|n| json!(format!("current-high-{n}")))
        .collect();
    let max: Vec<_> = [1, 7, 13, 19]
        .map(|n| json!(format!("current-max-{n}")))
        .into();
    let ids = match s(&e["preset"]) {
        "full" => full,
        "high" => high,
        "max" => max,
        "custom" => {
            let ids = array(&e["target_ids"]);
            if ids.is_empty()
                || ids.len() > full.len() + high.len() + max.len()
                || !unique(ids)
                || ids
                    .iter()
                    .any(|t| !full.contains(t) && !high.contains(t) && !max.contains(t))
            {
                return None;
            }
            ids.to_vec()
        }
        _ => return None,
    };
    Some(Value::Array(ids))
}
pub fn config(v: &Value, catalog: &HashMap<String, Value>) -> Result<Value> {
    let duration = instant(&v["ends_at"])? - instant(&v["starts_at"])?;
    if duration <= Duration::zero() || duration > Duration::days(3) {
        return Err(bad("征集结束时间应晚于开始时间，且征集最多持续 3 天"));
    }
    if !game_ok(s(&v["game"])) || array(&v["entries"]).len() > 50 {
        return Err(bad("请检查游戏与征集名单（最多 50 位）"));
    }
    let mut keys = HashSet::new();
    let mut entries = vec![];
    for mut e in array(&v["entries"]).iter().cloned() {
        let c = catalog
            .get(s(&e["operator_id"]))
            .ok_or_else(|| bad("密探不在图鉴中"))?;
        let name = s(&c["name"]);
        if !game_ok(s(&e["game"]))
            || !array(&c["games"]).contains(&e["game"])
            || !c["sp_of"].is_null()
        {
            return Err(bad(format!("请为 {name} 选择图鉴支持的游戏与普通形态")));
        }
        e["target_ids"] = resolve(&e).ok_or_else(|| bad(format!("请检查 {name} 的目标")))?;
        keys.insert(key(&e));
        entries.push(e);
    }
    if keys.len() != entries.len() {
        return Err(bad("同一游戏中的密探只能添加一次"));
    }
    Ok(
        json!({"id":"campaign","starts_at":v["starts_at"],"ends_at":v["ends_at"],"game":v["game"],"entries":entries,"revision":1,"confirmations":{},"version":0}),
    )
}
pub fn organize(c: &mut Value, v: &Value) -> Result<()> {
    let organized = v["organized"]
        .as_bool()
        .ok_or_else(|| bad("请选择标记或撤回整理"))?;
    let e = entry(c, v)?;
    let ids = array(&v["target_ids"]);
    if ids.is_empty() || !unique(ids) || ids.iter().any(|x| !array(&e["target_ids"]).contains(x)) {
        return Err(bad("请检查要整理的项目"));
    }
    let now = timestamp();
    let map = c["confirmations"].as_object_mut().ok_or_else(storage)?;
    for id in ids {
        let k = target(v, id);
        if organized {
            map.entry(k).or_insert_with(|| json!({"at":now}));
        } else if map.get(&k).is_some_and(|x| x["submission_id"].is_null()) {
            map.remove(&k);
        }
    }
    Ok(())
}
pub fn retained(row: &Value) -> bool {
    let at = match s(&row["status"]) {
        "pending" => return true,
        "withdrawn" => "withdrawn_at",
        "accepted" | "reshoot" | "duplicate" => "reviewed_at",
        _ => return false,
    };
    instant(&row[at]).is_ok_and(|t| t > Utc::now() - Duration::days(180))
}
pub fn image_kind(row: &Value, i: usize) -> &str {
    match row["image_kinds"][i].as_str() {
        None | Some("panel") => "level",
        Some(k) => k,
    }
}
pub fn receipt(row: &Value) -> Value {
    let keep = retained(row);
    let n = if keep {
        array(&row["media_ids"]).len()
    } else {
        0
    };
    let mut out = json!({"id":row["id"],"game":row["entry"]["game"],"operator_id":row["entry"]["operator_id"],"operator_name":row["operator_name"],
        "target_id":row["target_id"],"image_count":n,"image_kinds":(0..n).map(|i|image_kind(row,i)).collect::<Vec<_>>(),
        "image_reused":(0..n).map(|i|i<array(&row["reused_images"]).len()).collect::<Vec<_>>(),"created_at":row["created_at"],"status":row["status"]});
    for k in [
        "suggested_ids",
        "adopted_ids",
        "repeated_ids",
        "staff_repeated_ids",
    ] {
        out[k] = json!(array(&row[k]))
    }
    for k in ["reason", "problem", "reviewed_at", "withdrawn_at"] {
        out[k] = if keep || k.ends_with("_at") {
            row[k].clone()
        } else {
            Value::Null
        }
    }
    out
}
pub fn submission_id(user: &str, v: &Value) -> Result<String> {
    use md5::{Digest, Md5};
    let id = s(&v["request_id"]);
    if !Uuid::parse_str(id).is_ok_and(|u| u.to_string() == id) {
        return Err(bad("投稿编号无效"));
    }
    Ok(
        uuid::Builder::from_md5_bytes(Md5::digest(format!("{user}:{id}")).into())
            .into_uuid()
            .to_string(),
    )
}
pub fn upload_key(id: &str, v: &Value) -> String {
    format!("{id}:{}:{}", key(v), s(&v["target_id"]))
}
pub fn kinds(v: &Value, files: Option<usize>) -> Result<Vec<Value>> {
    let mut kinds: Vec<_> = array(&v["reused_images"])
        .iter()
        .map(|r| r["kind"].clone())
        .collect();
    let specified = array(&v["image_kinds"]);
    let assets = array(&v["uploaded_assets"]);
    let new = if let Some(n) = files {
        if n != specified.len() || !assets.is_empty() {
            return Err(bad("每张新上传的截图都须指定一个类别"));
        }
        specified.to_vec()
    } else {
        let new: Vec<_> = assets.iter().map(|a| a["kind"].clone()).collect();
        if !specified.is_empty() && specified != new {
            return Err(bad("每张新上传的截图都须指定一个类别"));
        }
        new
    };
    if new.is_empty() {
        return Err(bad("四张都是上次的，至少换一张新图"));
    }
    kinds.extend(new);
    Ok(kinds)
}
pub fn validate_kinds(kinds: &[Value], reused: usize) -> Result<()> {
    if kinds.iter().any(|k| !KINDS.contains(&s(k))) {
        return Err(bad("截图类别须为等级、修为、星级、漆园蝶"));
    }
    if reused > kinds.len() {
        return Err(bad("每张新上传的截图都须指定一个类别"));
    }
    if kinds.len() > 4 {
        return Err(bad("一次最多可提交 4 张截图"));
    }
    if !unique(&kinds[..reused]) {
        return Err(bad("同一类别最多沿用 1 张截图"));
    }
    if kinds.len() != 4 || !unique(kinds) {
        return Err(bad("等级、修为、星级、漆园蝶截图各须提交 1 张"));
    }
    Ok(())
}
pub fn replay(row: &Value, v: &Value, kinds: &[Value]) -> Result<Value> {
    if row["entry"]["game"] != v["game"]
        || row["entry"]["operator_id"] != v["operator_id"]
        || row["target_id"] != v["target_id"]
        || cultivation(&row["cultivation"]) != v["cultivation"]
        || array(&row["image_kinds"]) != kinds
        || array(&row["reused_images"]) != array(&v["reused_images"])
    {
        return Err(conflict("同一投稿编号的内容已改变，请重新提交"));
    }
    Ok(receipt(row))
}
pub fn review_input(v: &Value) -> Result<()> {
    match s(&v["decision"]) {
        "reshoot" if !(1..=120).contains(&len(s(&v["reason"]).trim())) => {
            Err(bad("请输入 120 字以内的补拍原因"))
        }
        "accepted" if !v["cultivation"].is_null() => validate(&v["cultivation"]),
        "accepted" | "reshoot" | "duplicate" => Ok(()),
        _ => Err(bad("请选择核对结果")),
    }
}
pub fn review(c: &mut Value, row: &mut Value, user: &str, v: &Value) -> Result<bool> {
    let decision = s(&v["decision"]);
    if row["status"] != "pending" {
        return Err(conflict("这份投稿已核对，请刷新"));
    }
    let problem = &v["problem"];
    if decision == "reshoot"
        && !problem.is_null()
        && (problem["image"]
            .as_u64()
            .is_none_or(|n| n >= array(&row["media_ids"]).len() as u64)
            || ["x", "y"].iter().any(|&k| {
                problem[k]
                    .as_f64()
                    .is_none_or(|x| !(0.0..=1.0).contains(&x))
            }))
    {
        return Err(bad("截图标记无效"));
    }
    let e = &row["entry"];
    let confirmations = &mut c["confirmations"];
    let mut targets = array(&v["target_ids"]).to_vec();
    if targets.is_empty()
        && decision == "duplicate"
        && array(&row["suggested_ids"])
            .iter()
            .chain([&row["target_id"]])
            .all(|t| !confirmations[target(e, t)].is_null())
    {
        targets.push(row["target_id"].clone())
    }
    if !unique(&targets)
        || targets.iter().any(|t| !array(&e["target_ids"]).contains(t))
        || decision != "reshoot" && targets.is_empty()
    {
        return Err(bad("请选择这批截图实际对应的项目"));
    }
    let now = timestamp();
    let mut adopted = vec![];
    let mut repeated = vec![];
    let mut staff = vec![];
    if decision != "reshoot" {
        for t in targets {
            let k = target(e, &t);
            let winner = &confirmations[&k];
            if winner.is_null() && decision == "accepted" {
                confirmations[k] = json!({"at":now,"submission_id":row["id"],"owner_user_id":row["owner_user_id"]});
                adopted.push(t);
            } else {
                if !winner.is_null() && winner["submission_id"].is_null() {
                    staff.push(t.clone())
                }
                repeated.push(t)
            }
        }
    }
    let changed = !adopted.is_empty();
    let status = if decision == "accepted" && !changed {
        "duplicate"
    } else {
        decision
    };
    row["status"] = json!(status);
    row["adopted_ids"] = json!(adopted);
    row["repeated_ids"] = json!(repeated);
    row["staff_repeated_ids"] = json!(staff);
    row["reason"] = json!((status == "reshoot").then(|| s(&v["reason"]).trim()));
    row["problem"] = if status == "reshoot" {
        problem.clone()
    } else {
        Value::Null
    };
    row["reviewed_at"] = now;
    row["reviewer_user_id"] = json!(user);
    row["reviewed_cultivation"] = if status == "accepted" {
        v["cultivation"].clone()
    } else {
        Value::Null
    };
    Ok(changed)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adoption_and_withdrawal_do_not_override_other_contributors() {
        let e = json!({"game":"如鸢","operator_id":"char_A","target_ids":["level-9","level-10"]});
        let mut c = json!({"entries":[e],"confirmations":{}});
        let mut row = json!({"entry":e,"status":"pending","id":"r","owner_user_id":"u","target_id":"level-10"});
        let mut v =
            json!({"operator_id":"char_A","game":"如鸢","target_ids":["level-9"],"organized":true});
        organize(&mut c, &v).unwrap();
        let ids = covered(&row, &e);
        assert_eq!(ids, e["target_ids"]);
        assert!(
            review(
                &mut c,
                &mut row,
                "staff",
                &json!({"decision":"accepted","target_ids":ids})
            )
            .unwrap()
        );
        assert_eq!(row["adopted_ids"], json!(["level-10"]));
        assert_eq!(row["staff_repeated_ids"], json!(["level-9"]));
        v["target_ids"] = ids;
        v["organized"] = json!(false);
        organize(&mut c, &v).unwrap();
        assert_eq!(
            c["confirmations"]["如鸢:char_A:level-10"]["submission_id"],
            "r"
        );
        assert!(c["confirmations"]["如鸢:char_A:level-9"].is_null());
    }
    #[test]
    fn replay_is_owner_bound_and_expired_receipts_hide_images() {
        let v = json!({"request_id":"00000000-0000-4000-8000-000000000000"});
        let id = submission_id("u", &v).unwrap();
        assert_eq!(id, submission_id("u", &v).unwrap());
        assert_ne!(id, submission_id("v", &v).unwrap());
        assert_eq!(Uuid::parse_str(&id).unwrap().get_version_num(), 3);
        let row = json!({"status":"reshoot","media_ids":["a"],"reason":"private","reviewed_at":"2000-01-01T00:00:00Z"});
        assert_eq!(receipt(&row)["image_count"], 0);
        assert!(receipt(&row)["reason"].is_null());
    }
}
