use serde_json::Value;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind { Nav, Today }

pub struct Change {
    pub expected: i64,
    pub hidden: Vec<String>,
    pub shown: Option<Vec<String>>,
    pub columns: Option<Vec<Vec<String>>>,
}

const ITEMS: &[&str] = &["operator","recruitment","inventory","star","cart","stronghold","taishan",
    "battle_images","battle_panel","calendar","achievement","bonds"];
const MODULES: &[&str] = &["daily_rewards","highlights","key_resources","checklist","activities","redeem_codes","training","private_items"];
type Check<T> = Result<T, &'static str>;

pub fn mode(value: &str) -> Check<()> {
    if matches!(value, "desktop" | "mobile") { Ok(()) } else { Err("布局类型必须为desktop或mobile") }
}

fn ids(value: &Value, allowed: &[&str], invalid: &'static str, duplicate: &'static str) -> Check<Vec<String>> {
    let values = value.as_array().filter(|v| v.len() <= allowed.len()).ok_or(invalid)?;
    let mut list = values.iter().map(|v| v.as_str().filter(|s| allowed.contains(s))
        .map(String::from).ok_or(invalid)).collect::<Check<Vec<_>>>()?;
    list.sort();
    if list.windows(2).any(|w| w[0] == w[1]) { return Err(duplicate); }
    Ok(list)
}

fn columns(value: &Value, count: usize) -> Check<Vec<Vec<String>>> {
    let list = value.as_array().filter(|v| (v.is_empty() || v.len() == count) && v.iter().all(Value::is_array))
        .ok_or("模块排序列数或格式不正确")?;
    let mut seen = HashSet::new();
    list.iter().map(|c| c.as_array().ok_or("模块排序列数或格式不正确")?.iter().map(|item| {
        let id = item.as_str().filter(|id| MODULES[2..].contains(id) || *id == "recent_harvest").ok_or("排序模块不正确")?;
        if !seen.insert(id) { return Err("排序模块不能重复"); }
        Ok(id.into())
    }).collect()).collect()
}

pub fn validate(kind: Kind, layout: &str, body: &Value) -> Check<Change> {
    mode(layout)?;
    let nav = kind == Kind::Nav;
    let hidden_key = if nav { "hidden_items" } else { "hidden_modules" };
    let required = ["schema_version", "expected_version", hidden_key];
    if !body.as_object().is_some_and(|o| required.iter().all(|k| o.contains_key(*k))
        && o.keys().all(|k| required.contains(&k.as_str()) || (!nav && matches!(k.as_str(),"shown_modules"|"module_columns"))))
    { return Err("请求字段不正确"); }
    if body["schema_version"].as_i64() != Some(1) {
        return Err(if nav { "不支持的导航配置版本" } else { "不支持的首页配置版本" });
    }
    let expected = body["expected_version"].as_i64().filter(|v| (0..9007199254740991).contains(v))
        .ok_or("expected_version必须为有效的非负整数")?;
    let hidden = if nav { ids(&body[hidden_key], ITEMS, "隐藏入口不正确", "隐藏入口不能重复")? }
        else { ids(&body[hidden_key], MODULES, "隐藏模块不正确", "隐藏模块不能重复")? };
    let shown = body.get("shown_modules").map(|v| ids(v, &["recent_harvest"], "显示模块不正确", "显示模块不能重复")).transpose()?;
    let columns = body.get("module_columns").map(|v| columns(v, if layout == "desktop" {2} else {1})).transpose()?;
    Ok(Change { expected, hidden, shown, columns })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn optional_columns_and_safe_versions() {
        let mut v = json!({"schema_version":1,"expected_version":9007199254740990_i64,"hidden_modules":["training","activities"]});
        let save = |v: &Value| validate(Kind::Today, "desktop", v);
        let change = save(&v).unwrap();
        assert_eq!(change.hidden, ["activities","training"]);
        assert_eq!(change.columns, None);
        v["module_columns"] = json!([]);
        assert_eq!(save(&v).unwrap().columns, Some(vec![]));
        v["module_columns"] = json!([["training"],["training"]]);
        assert!(save(&v).is_err());
        v["module_columns"] = json!([[],["recent_harvest"]]);
        assert!(save(&v).is_ok());
        v["expected_version"] = json!(9007199254740991_i64);
        assert!(save(&v).is_err());
    }
}
