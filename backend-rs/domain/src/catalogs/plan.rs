use super::*;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
fn bad(msg: impl AsRef<str>) -> Error {
    err(400, "invalid", msg)
}
fn validation(msg: &str) -> Error {
    bad(format!("参数校验错误: {msg}"))
}
fn currency() -> String {
    "CNY".into()
}
fn percent() -> f64 {
    100.
}
fn limit() -> i32 {
    999
}
fn yes() -> bool {
    true
}
#[derive(Deserialize, Serialize)]
struct Pricing {
    #[serde(default = "currency")]
    currency: String,
    #[serde(default)]
    rates: IndexMap<String, f64>,
    #[serde(default = "percent")]
    discount_percent: f64,
    #[serde(default)]
    custom_only: bool,
}
#[derive(Deserialize, Serialize)]
struct Package {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<i64>,
    name: String,
    category: Option<String>,
    #[serde(default)]
    points: i32,
    #[serde(default)]
    draws: f64,
    #[serde(default = "limit")]
    limit: i32,
    price_usd: Option<f64>,
    price_cny: Option<f64>,
    sort_id: Option<i32>,
    extra: Option<String>,
    price_amount: Option<f64>,
    price_currency: Option<String>,
    #[serde(default = "yes")]
    discount_eligible: bool,
}
#[derive(Deserialize)]
struct Item {
    content_id: i64,
    quantity: i32,
    package_snapshot: Package,
}
#[derive(Deserialize)]
struct Input {
    name: String,
    version: String,
    exchange_rate: Option<f64>,
    #[serde(default)]
    initial_points: i32,
    #[serde(default)]
    cart_items: Vec<Item>,
    #[serde(default)]
    custom_packages: Vec<Package>,
    pricing: Option<Pricing>,
    account_id: Option<String>,
}
fn supported(c: &str) -> bool {
    matches!(c, "CNY" | "USD" | "HKD" | "JPY")
}
fn rate(c: &str, p: &Pricing) -> Result<f64> {
    if c == "CNY" {
        return Ok(1.);
    }
    p.rates
        .get(c)
        .copied()
        .ok_or_else(|| bad(format!("请填写有效的 {c} 兑人民币参考汇率")))
}
impl Package {
    fn check(&mut self, daihao: bool, pricing: Option<&Pricing>, custom: bool) -> Result<()> {
        self.name = self.name.trim().into();
        if self.name.is_empty() {
            return Err(validation("礼包名不能为空"));
        }
        if self.points < 0 {
            return Err(validation("积分不能为负"));
        }
        if self.draws < 0. {
            return Err(validation("抽数不能为负"));
        }
        if self.limit < 1 {
            return Err(validation("限购数至少为 1"));
        }
        if self.price_amount.is_some() != self.price_currency.is_some() {
            return Err(bad("标价金额与币种必须同时填写"));
        }
        if (self.price_amount.is_some() || !self.discount_eligible) && pricing.is_none() {
            return Err(bad("请使用新版计价设置保存个人价格或折扣"));
        }
        if self
            .price_currency
            .as_deref()
            .is_some_and(|c| !supported(c))
        {
            return Err(bad("不支持的标价币种"));
        }
        if [self.price_amount, self.price_usd, self.price_cny]
            .into_iter()
            .flatten()
            .any(|n| !(0.0..=1e9).contains(&n))
        {
            return Err(bad("礼包价格须为 0 至 1000000000 的有限数字"));
        }
        if !custom && let Some(p) = pricing {
            rate(
                self.price_currency
                    .as_deref()
                    .unwrap_or(if daihao { "USD" } else { "CNY" }),
                p,
            )?;
        }
        if daihao {
            self.price_cny = None
        } else {
            self.price_usd = None
        }
        if self
            .price_amount
            .or(self.price_usd)
            .or(self.price_cny)
            .is_none()
        {
            let label = if custom {
                "自定义礼包"
            } else {
                "礼包快照"
            };
            return Err(bad(if daihao {
                format!("代号鸢(daihao){label}必须填写 price_usd")
            } else {
                format!("如鸢(ru){label}必须填写 price_cny")
            }));
        }
        Ok(())
    }
}
pub fn normalize(body: &Value, now: i64) -> Result<Value> {
    let mut r: Input =
        serde_json::from_value(body.clone()).map_err(|_| bad("请求字段或类型不正确"))?;
    if r.name.trim().is_empty() {
        return Err(validation("方案名不能为空"));
    }
    if len(&r.name) > 50 {
        return Err(validation("方案名最长 50 个字符"));
    }
    if !matches!(r.version.as_str(), "daihao" | "ru") {
        return Err(validation("版本仅支持 daihao 或 ru"));
    }
    if r.initial_points < 0 {
        return Err(validation("初始积分不能为负"));
    }
    if r.cart_items.len() > 200 {
        return Err(validation("购物车条目最多 200 条"));
    }
    if r.custom_packages.len() > 50 {
        return Err(validation("自定义礼包最多 50 个"));
    }
    if r.exchange_rate.is_some_and(|n| n < 0.) {
        return Err(validation("汇率不能为负"));
    }
    if let Some(p) = &mut r.pricing {
        if r.exchange_rate.is_some_and(|n| n > 1e6) {
            return Err(bad("参考汇率不能超过 1000000"));
        }
        if !supported(&p.currency) {
            return Err(bad("不支持的预算币种"));
        }
        if p.discount_percent <= 0. || p.discount_percent > 100. {
            return Err(bad("折扣须大于 0 且不超过 100%"));
        }
        for (c, n) in &p.rates {
            if !supported(c) || c == "CNY" || !(0.0..=1e6).contains(n) || (c != "USD" && *n == 0.) {
                return Err(bad(format!("参考汇率无效: {c}")));
            }
        }
        if let Some(n) = r.exchange_rate {
            p.rates.entry("USD".into()).or_insert(n);
        }
        if rate(&p.currency, p)? <= 0. {
            return Err(bad("预算显示币种的汇率必须大于 0"));
        }
    }
    let daihao = r.version == "daihao";
    let mut ids = HashMap::new();
    let mut names = HashMap::new();
    let mut customs = IndexMap::new();
    for (i, mut pkg) in r.custom_packages.into_iter().enumerate() {
        pkg.check(daihao, r.pricing.as_ref(), true)?;
        let id = now + i as i64;
        if let Some(old) = pkg.id {
            if r.pricing.is_some() && ids.contains_key(&old) {
                return Err(bad("自定义礼包 ID 重复"));
            }
            ids.entry(old).or_insert(id);
        }
        if r.pricing.is_none()
            && let Some(kept) = names.get(&pkg.name)
        {
            if let Some(old) = pkg.id {
                ids.insert(old, *kept);
            }
            continue;
        }
        names.insert(pkg.name.clone(), id);
        pkg.id = Some(id);
        customs.insert(id, pkg);
    }
    let mut merged = IndexMap::new();
    for mut item in r.cart_items {
        if item.content_id < 1 {
            return Err(validation("礼包 id 非法"));
        }
        if !(1..=9999).contains(&item.quantity) {
            return Err(validation(if item.quantity < 1 {
                "数量至少 1"
            } else {
                "数量超出上限"
            }));
        }
        item.package_snapshot
            .check(daihao, r.pricing.as_ref(), false)?;
        let id = *ids.get(&item.content_id).unwrap_or(&item.content_id);
        let entry = merged.entry(id).or_insert((0, item.package_snapshot));
        entry.0 = (entry.0 + item.quantity).min(9999);
    }
    let (mut cny, mut pts, mut draws) = (0., 0_i64, 0.);
    let mut cart = vec![];
    for (id, (qty, snap)) in merged {
        let custom = customs.get(&id);
        let pkg = custom.filter(|_| r.pricing.is_some()).unwrap_or(&snap);
        let price = if let Some(p) = &r.pricing {
            let amount = pkg
                .price_amount
                .or(pkg.price_usd)
                .or(pkg.price_cny)
                .unwrap_or_default();
            let discount = if pkg.discount_eligible {
                p.discount_percent / 100.
            } else {
                1.
            };
            amount
                * discount
                * rate(
                    pkg.price_currency
                        .as_deref()
                        .unwrap_or(if daihao { "USD" } else { "CNY" }),
                    p,
                )?
        } else if daihao {
            pkg.price_usd.unwrap_or_default() * r.exchange_rate.unwrap_or_default()
        } else {
            pkg.price_cny.unwrap_or_default()
        };
        cny += price * f64::from(qty);
        pts += i64::from(pkg.points) * i64::from(qty);
        draws += pkg.draws * f64::from(qty);
        let mut snapshot = json!(pkg);
        snapshot.as_object_mut().ok_or_else(storage)?.remove("id");
        snapshot["custom"] = json!(custom.is_some());
        cart.push(json!({"content_id":id,"quantity":qty,"package_snapshot":snapshot}));
    }
    let total = if let Some(p) = &r.pricing {
        Some(cny / rate(&p.currency, p)?)
    } else {
        None
    };
    if !cny.is_finite() || total.is_some_and(|v| !v.is_finite()) || !draws.is_finite() {
        return Err(bad("预算金额或抽数超出计算范围"));
    }
    Ok(
        json!({"name":r.name.trim(),"version":r.version,"exchange_rate":r.exchange_rate.filter(|_|daihao),"initial_points":r.initial_points,"cart_items":cart,"custom_packages":customs.into_values().collect::<Vec<_>>(),"summary":{"total_cny":cny,"total_points":pts,"total_draws":draws,"total_amount":total,"currency":r.pricing.as_ref().map_or("CNY",|p|&p.currency)},"pricing":r.pricing,"account_id":r.account_id}),
    )
}
pub fn response(v: &Value, list: bool) -> Value {
    let mut out = fields(
        v,
        if list {
            "id name version exchange_rate initial_points summary created_at updated_at account_id"
        } else {
            "id user_id name version exchange_rate initial_points cart_items custom_packages summary created_at updated_at pricing account_id"
        },
    );
    if out["initial_points"].is_null() {
        out["initial_points"] = json!(0)
    }
    if !out["summary"].is_null() {
        out["summary"] = fields(
            &out["summary"],
            "total_cny total_points total_draws total_amount currency",
        );
        for (key, default) in [
            ("currency", json!("CNY")),
            ("total_cny", json!(0.0)),
            ("total_draws", json!(0.0)),
            ("total_points", json!(0)),
        ] {
            if out["summary"][key].is_null() {
                out["summary"][key] = default
            }
        }
    }
    if !list {
        if !out["pricing"].is_null() {
            out["pricing"] = fields(
                &out["pricing"],
                "currency rates discount_percent custom_only",
            );
            for (key, default) in [
                ("currency", json!("CNY")),
                ("rates", json!({})),
                ("discount_percent", json!(100.0)),
                ("custom_only", json!(false)),
            ] {
                if out["pricing"][key].is_null() {
                    out["pricing"][key] = default
                }
            }
        }
        for k in ["cart_items", "custom_packages"] {
            if out[k].is_null() {
                out[k] = json!([])
            }
            for row in out[k].as_array_mut().into_iter().flatten() {
                let p = if k == "cart_items" {
                    *row = fields(row, "content_id quantity package_snapshot");
                    &mut row["package_snapshot"]
                } else {
                    row
                };
                *p = fields(
                    p,
                    if k == "cart_items" {
                        "name category points draws limit price_usd price_cny sort_id extra custom price_amount price_currency discount_eligible"
                    } else {
                        "id name category points draws limit price_usd price_cny sort_id extra price_amount price_currency discount_eligible"
                    },
                );
                for (key, default) in [
                    ("points", json!(0)),
                    ("draws", json!(0.0)),
                    ("limit", json!(999)),
                    ("custom", json!(false)),
                    ("discount_eligible", json!(true)),
                ] {
                    if p.get(key).is_some_and(Value::is_null) {
                        p[key] = default
                    }
                }
            }
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_merge() {
        let p = json!({"id":1,"name":"a","price_cny":3});
        let b = json!({"name":" x ","version":"ru","custom_packages":[p,{"id":2,"name":" a ","price_cny":4}],"cart_items":[{"content_id":1,"quantity":9998,"package_snapshot":p},{"content_id":2,"quantity":3,"package_snapshot":p}]});
        let v = normalize(&b, 100).unwrap();
        assert_eq!(v["cart_items"][0]["quantity"], 9999);
        assert_eq!(v["summary"]["total_cny"], 29997.);
        assert_eq!(v["custom_packages"][0]["id"], 100)
    }
}
