use super::*;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
fn yes() -> bool {
    true
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Purchase {
    pub account_id: String,
    pub game: String,
    pub content_id: i64,
    pub quota_key: String,
    pub purchased_qty: i32,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Package {
    game: String,
    name: String,
    points: i32,
    draws: f64,
    limit: i32,
    price_usd: Option<f64>,
    price_cny: Option<f64>,
    category: String,
    #[serde(default)]
    sort_id: i32,
    #[serde(default)]
    extra: String,
    #[serde(default = "yes")]
    enabled: bool,
    expected_version: Option<i64>,
    quota_batch: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Reward {
    name: String,
    count: i32,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Tier {
    points: i32,
    rewards: Vec<Reward>,
    #[serde(default)]
    sort_id: i32,
    #[serde(default = "yes")]
    enabled: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Campaign {
    game: String,
    name: String,
    starts_at: Option<DateTime<Utc>>,
    ends_at: DateTime<Utc>,
    time_zone: String,
    status: String,
    tiers: Vec<Tier>,
    expected_version: Option<i64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    exchange_rate: f64,
    expected_version: i64,
}
pub fn decode<T: serde::de::DeserializeOwned>(v: &Value) -> Result<T> {
    if !v.is_object() {
        return Err(invalid("请求必须是JSON对象"));
    }
    fn strings(v: &Value) -> Result<()> {
        if let Some(a) = v.as_array() {
            for x in a {
                strings(x)?
            }
        }
        if let Some(o) = v.as_object() {
            for (k, x) in o {
                if matches!(
                    k.as_str(),
                    "game"
                        | "name"
                        | "category"
                        | "extra"
                        | "starts_at"
                        | "ends_at"
                        | "time_zone"
                        | "status"
                        | "quota_batch"
                        | "quota_key"
                        | "account_id"
                ) && !x.is_null()
                    && !x.is_string()
                {
                    return Err(invalid(format!("{k} 必须是字符串")));
                }
                strings(x)?
            }
        }
        Ok(())
    }
    strings(v)?;
    serde_json::from_value(v.clone()).map_err(|_| invalid("字段缺失、未知字段或类型不正确"))
}
pub fn conflict() -> Error {
    err(
        409,
        "conflict",
        "数据已被其他管理员修改，请返回列表刷新后重试",
    )
}
fn expected(old: &Value, ver: Option<i64>) -> Result<i64> {
    if old.is_null() {
        return if ver.is_none() {
            Ok(0)
        } else {
            Err(invalid("新建不接受expected_version"))
        };
    }
    let n = ver
        .filter(|i| *i >= 0)
        .ok_or_else(|| invalid("更新必须提供expected_version"))?;
    if old["version"] != n {
        return Err(conflict());
    }
    n.checked_add(1).ok_or_else(conflict)
}
fn game(g: &str) -> Result<()> {
    if !matches!(g, "daihao" | "ru") {
        return Err(invalid("游戏仅支持daihao或ru"));
    }
    Ok(())
}
fn text(t: &str, n: usize, label: &str) -> Result<()> {
    if t.trim().is_empty() || len(t) > n {
        return Err(invalid(format!("{label} 不能为空且最多{n} 字")));
    }
    Ok(())
}
pub fn package(body: &Value, old: &Value) -> Result<Value> {
    let p: Package = decode(body)?;
    game(&p.game)?;
    text(&p.name, 120, "礼包名称")?;
    text(&p.category, 40, "分类")?;
    if len(&p.extra) > 1000 {
        return Err(invalid("补充说明最多1000字"));
    }
    if p.quota_batch.as_deref().is_some_and(|t| len(t) > 120) {
        return Err(invalid("限购批次最多120字"));
    }
    if !(0..=10000000).contains(&p.points)
        || !(0.0..=1000000.).contains(&p.draws)
        || !(1..=9999).contains(&p.limit)
        || !(0..=1000000).contains(&p.sort_id)
    {
        return Err(invalid("积分、抽数、限购或排序超出范围"));
    }
    let (price, other) = if p.game == "ru" {
        (p.price_cny, p.price_usd)
    } else {
        (p.price_usd, p.price_cny)
    };
    if other.is_some() || !price.is_some_and(|n| (0.0..=10000000.).contains(&n)) {
        return Err(invalid("请填写所属游戏币种的有效价格"));
    }
    let ver = expected(old, p.expected_version)?;
    if !old.is_null() && old["game"] != p.game {
        return Err(invalid("既有礼包不能改变游戏"));
    }
    let quota = if body.get("quota_batch").is_none() {
        old["quota_batch"].clone()
    } else {
        json!(
            p.quota_batch
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        )
    };
    Ok(
        json!({"id":old["id"],"game":p.game,"content_id":old["content_id"],"name":p.name.trim(),"points":p.points,"draws":p.draws,"limit":p.limit,"price_usd":p.price_usd,"price_cny":p.price_cny,"category":p.category.trim(),"sort_id":p.sort_id,"extra":p.extra.trim(),"enabled":p.enabled,"version":ver,"updated_at":timestamp(),"quota_batch":quota}),
    )
}
pub fn campaign(body: &Value, old: &Value, preview: bool) -> Result<Value> {
    let mut p: Campaign = decode(body)?;
    let ver = if preview {
        None
    } else {
        Some(expected(old, p.expected_version)?)
    };
    if !old.is_null() && old["game"] != p.game {
        return Err(invalid("既有活动不能改变游戏"));
    }
    game(&p.game)?;
    text(&p.name, 120, "活动名称")?;
    if p.time_zone.parse::<chrono_tz::Tz>().is_err() {
        return Err(invalid("请选择有效的IANA时区"));
    }
    let historical = !s(&old["source_note"]).is_empty() && instant(&old["ends_at"])? == p.ends_at;
    if p.starts_at.map_or(!historical, |t| t >= p.ends_at) {
        return Err(invalid("开始时间必填且必须早于结束时间"));
    }
    if !matches!(p.status.as_str(), "draft" | "published" | "disabled") {
        return Err(invalid("不支持的活动状态"));
    }
    if !(1..=100).contains(&p.tiers.len()) {
        return Err(invalid("活动必须有1至100个档位"));
    }
    if p.status == "published" && !p.tiers.iter().any(|t| t.enabled) {
        return Err(invalid("发布至少需要一个启用档位"));
    }
    let mut seen = HashSet::new();
    if p.tiers.iter().any(|t| !seen.insert(t.points)) {
        return Err(invalid("档位积分不能重复"));
    }
    for t in &p.tiers {
        if !(1..=10000000).contains(&t.points)
            || !(0..=1000000).contains(&t.sort_id)
            || !(1..=30).contains(&t.rewards.len())
        {
            return Err(invalid("档位积分、顺序或奖励条数不正确"));
        }
        for r in &t.rewards {
            text(&r.name, 120, "奖励名称")?;
            if !(1..=10000000).contains(&r.count) {
                return Err(invalid("奖励数量必须在1至10000000之间"));
            }
        }
    }
    p.tiers.sort_by_key(|t| (t.sort_id, t.points));
    Ok(
        json!({"id":if preview{json!("preview")}else if old.is_null(){json!(uuid::Uuid::new_v4().to_string())}else{old["id"].clone()},"game":p.game,"name":p.name.trim(),"starts_at":p.starts_at,"ends_at":p.ends_at,"time_zone":p.time_zone,"status":p.status,"tiers":p.tiers,"source_note":s(&old["source_note"]),"version":ver,"updated_at":timestamp()}),
    )
}
pub fn settings(body: &Value, old: &Value) -> Result<Value> {
    let p: Settings = decode(body)?;
    if !(0.0001..=10000.).contains(&p.exchange_rate) {
        return Err(invalid("默认汇率必须大于0且不超过10000"));
    }
    let v = expected(old, Some(p.expected_version))?;
    Ok(json!({"id":"default","exchange_rate":p.exchange_rate,"version":v,"updated_at":timestamp()}))
}
pub fn fill(row: &mut Value, seed: bool) {
    if row["updated_at"].is_null() {
        row["updated_at"] = timestamp()
    }
    if seed {
        row["version"] = json!(0)
    }
    if row.get("content_id").is_some() {
        for (k, x) in [
            ("enabled", json!(true)),
            ("extra", json!("")),
            ("sort_id", json!(0)),
            ("price_usd", Value::Null),
            ("price_cny", Value::Null),
            ("quota_batch", Value::Null),
        ] {
            if row[k].is_null() {
                row[k] = x
            }
        }
        for k in ["price_usd", "price_cny", "draws"] {
            if let Some(n) = row[k].as_f64() {
                row[k] = json!(n)
            }
        }
    } else if let Some(tiers) = row["tiers"].as_array_mut() {
        for t in tiers {
            if t["enabled"].is_null() {
                t["enabled"] = json!(true)
            }
            if t["sort_id"].is_null() {
                t["sort_id"] = json!(0)
            }
        }
        if row["source_note"].is_null() {
            row["source_note"] = json!("")
        }
        if row.get("starts_at").is_none() {
            row["starts_at"] = Value::Null
        }
    } else if row["exchange_rate"].is_null() {
        row["exchange_rate"] = json!(6.7)
    }
}
pub fn quantity(input: &Purchase, pkg: &Value) -> Result<()> {
    if pkg["enabled"] == false || pkg["game"] != input.game || pkg["content_id"] != input.content_id
    {
        return Err(err(404, "missing", "公共礼包不存在或已停用"));
    }
    if input.quota_key != s(&pkg["quota_batch"]) {
        return Err(err(409, "quota", "礼包限购批次已变化，请重新读取目录"));
    }
    let cap = pkg["limit"].as_i64().ok_or_else(storage)?;
    if !(0..=cap).contains(&i64::from(input.purchased_qty)) {
        return Err(err(
            400,
            "quantity",
            format!("已购数量必须为 0 至 {cap} 的整数"),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_batch_is_recordable_but_not_interchangeable() {
        let mut p: Purchase = decode(
            &json!({"account_id":"a","game":"ru","content_id":5,"quota_key":"","purchased_qty":1}),
        )
        .unwrap();
        let mut pkg = json!({"game":"ru","content_id":5,"limit":1,"enabled":true});
        assert!(quantity(&p, &pkg).is_ok());
        pkg["quota_batch"] = json!("b");
        assert_eq!(quantity(&p, &pkg).unwrap_err().0, 409);
        p.quota_key = "b".into();
        p.purchased_qty = 2;
        assert_eq!(quantity(&p, &pkg).unwrap_err().0, 400);
        p.purchased_qty = 0;
        assert!(quantity(&p, &pkg).is_ok());
    }
    #[test]
    fn omitted_quota_preserves_explicit_null_clears() {
        let old = json!({"version":1,"game":"ru","quota_batch":"old"});
        let mut input = json!({"expected_version":1,"game":"ru","name":"a","category":"b","points":0,"draws":0,"limit":1,"price_cny":1});
        assert_eq!(package(&input, &old).unwrap()["quota_batch"], "old");
        input["quota_batch"] = Value::Null;
        assert!(package(&input, &old).unwrap()["quota_batch"].is_null());
        input["points"] = json!(0.5);
        assert!(package(&input, &old).is_err());
    }
}
