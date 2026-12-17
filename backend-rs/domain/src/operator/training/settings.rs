use super::*;
const ROUTINE: &str =
    "luoyang shouchun purchase_count luoyang_hours shouchun_hours feiyun_location";
pub(super) fn number(v: &Value, k: &str) -> Result<()> {
    if !v.as_f64().is_some_and(|n| n.is_finite() && n >= 0.) {
        return Err(bad(k, "Expected a finite non-negative number"));
    }
    Ok(())
}
pub(super) fn quantities(v: &Value) -> Result<()> {
    for (k, n) in obj(v, "quantities")? {
        number(n, k)?;
    }
    Ok(())
}
pub(super) fn outputs(v: &Value, k: &str, cat: &Catalog) -> Result<()> {
    for id in obj(v, "quantities")?.keys() {
        if id != "__xp__" && !cat.items.contains(id) {
            return Err(bad(k, format!("Unknown custom output: {id}")));
        }
    }
    Ok(())
}
pub(super) fn custom_id(id: &str) -> Result<()> {
    if !id.strip_prefix("custom-spend-").is_some_and(|x| {
        (1..=100).contains(&x.len()) && x.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }) {
        return Err(bad("id", "Invalid custom spend id"));
    }
    Ok(())
}
fn item(v: &mut Value, with_id: bool, cat: &Catalog) -> Result<()> {
    allowed(
        v,
        if with_id {
            "id label cost_per yield"
        } else {
            "label cost_per yield"
        },
    )?;
    if with_id {
        custom_id(string(&v["id"], "id")?)?;
    }
    let label = string(&v["label"], "label")?.trim();
    if len(label) > 32 {
        return Err(bad("label", "名称须为1至32字"));
    }
    v["label"] = json!(label);
    number(&v["cost_per"], "cost_per")?;
    quantities(&v["yield"])?;
    outputs(&v["yield"], "yield", cat)
}
pub fn templates(mut v: Value, cat: &Catalog) -> Result<Value> {
    allowed(&v, "schema_version expected_revision templates")?;
    version(&v)?;
    let mut seen = HashSet::new();
    if list(&v["templates"], "templates")?.len() > 32 {
        return Err(bad("templates", "最多保存32项常用支出"));
    }
    for x in v["templates"].as_array_mut().ok_or_else(storage)? {
        item(x, true, cat)?;
        if !seen.insert(s(&x["id"])) {
            return Err(bad("templates", "Duplicate template id"));
        }
    }
    strip(&mut v, "expected_revision");
    Ok(v)
}
fn flag(v: &Value, k: &str) -> Result<bool> {
    v[k].as_bool().ok_or_else(|| bad(k, "Expected boolean"))
}
pub(super) fn sources(v: &Value) -> Result<()> {
    allowed(v, "monthly_card fixed_sources")?;
    let card = &v["monthly_card"];
    allowed(
        card,
        "tier daily_enabled shop_enabled daily_amount shop_amount start_date end_date",
    )?;
    if !matches!(
        s(&card["tier"]),
        "none" | "yinghuo" | "xingguang" | "yuehua" | "zhaoyang" | "custom"
    ) {
        return Err(bad("monthly_card.tier", "Invalid monthly card tier"));
    }
    for k in ["daily_enabled", "shop_enabled"] {
        flag(card, k)?;
    }
    for k in ["daily_amount", "shop_amount"] {
        int(&card[k], k, 0, 99999)?;
    }
    for k in ["start_date", "end_date"] {
        let d = card[k]
            .as_str()
            .ok_or_else(|| bad(k, "Expected date or empty string"))?;
        if !d.is_empty() {
            date(d)?;
        }
    }
    if card["end_date"] != "" && s(&card["start_date"]) > s(&card["end_date"]) {
        return Err(bad("monthly_card", "Invalid monthly card date range"));
    }
    let mut seen = HashSet::new();
    let fixed = list(&v["fixed_sources"], "fixed_sources")?;
    if fixed.len() > 32 {
        return Err(bad("fixed_sources", "At most 32 daily sources"));
    }
    for x in fixed {
        allowed(x, "id label value enabled start_date end_date")?;
        for k in ["start_date", "end_date"] {
            if let Some(d) = x.get(k) {
                date(string(d, k)?)?;
            }
        }
        if x.get("end_date").is_some() && s(&x["start_date"]) > s(&x["end_date"]) {
            return Err(bad("fixed_sources", "Invalid source date range"));
        }
        let id = string(&x["id"], "source.id")?;
        if len(id) > 96
            || matches!(
                id,
                "buy"
                    | "reserve"
                    | "required-extra"
                    | "diagnostic-budget"
                    | "monthly-card-daily"
                    | "monthly-card-shop"
            )
            || id.starts_with("planner-reserve-")
            || !seen.insert(id)
        {
            return Err(bad("source.id", "Invalid or duplicate daily source"));
        }
        if len(string(&x["label"], "source.label")?.trim()) > 32 {
            return Err(bad(
                "source.label",
                "Source name must contain 1..32 characters",
            ));
        }
        int(&x["value"], "source.value", 0, 99999)?;
        flag(x, "enabled").map_err(|_| bad("source.enabled", "Expected boolean"))?;
    }
    Ok(())
}
fn routine(v: &Value) -> Result<()> {
    for k in ["luoyang", "shouchun"] {
        int(&v[k], k, 0, 4)?;
        let key = format!("{k}_hours");
        if let Some(n) = v.get(&key) {
            int(n, &key, 1, 24)?;
        }
    }
    int(&v["purchase_count"], "purchase_count", 0, 8)?;
    if let Some(x) = v.get("feiyun_location")
        && !matches!(
            string(x, "feiyun_location")?,
            "luoyang" | "shouchun" | "none"
        )
    {
        return Err(bad("feiyun_location", "Invalid Feiyun location"));
    }
    Ok(())
}
pub(super) fn defaults(v: &Value) -> Result<()> {
    allowed(v, ROUTINE)?;
    if !exact(v, ROUTINE) {
        return Err(bad("routine_defaults", "Expected all routine settings"));
    }
    routine(v)
}
fn ordered(x: &Value, prev: &mut String, k: &str, msg: &str) -> Result<()> {
    let d = date(string(&x["from_date"], "from_date")?)?;
    if d <= prev.as_str() {
        return Err(bad(k, msg));
    }
    *prev = d.to_owned();
    Ok(())
}
pub(super) fn preferences(v: &mut Value, cat: &Catalog) -> Result<()> {
    allowed(
        v,
        &format!("{ROUTINE} source_periods custom_spend_rules routine_periods"),
    )?;
    routine(v)?;
    if let Some(periods) = v.get("routine_periods") {
        let periods = list(periods, "routine_periods")?;
        if periods.len() > 366 {
            return Err(bad("routine_periods", "Too many routine periods"));
        }
        let mut prev = String::new();
        for x in periods {
            allowed(x, &format!("{ROUTINE} from_date"))?;
            ordered(
                x,
                &mut prev,
                "routine_periods",
                "Routine periods must be ordered and unique",
            )?;
            routine(x)?;
        }
    }
    if let Some(rules) = v.get_mut("custom_spend_rules") {
        let rules = rules
            .as_array_mut()
            .ok_or_else(|| bad("custom_spend_rules", "Expected array"))?;
        if rules.len() > 32 {
            return Err(bad("custom_spend_rules", "最多保存32项每日安排"));
        }
        let mut seen = HashSet::new();
        for r in rules {
            allowed(r, "id versions")?;
            let id = string(&r["id"], "id")?;
            custom_id(id)?;
            if !seen.insert(id.to_owned()) {
                return Err(bad("custom_spend_rules", "Duplicate rule id"));
            }
            let vs = r["versions"]
                .as_array_mut()
                .ok_or_else(|| bad("versions", "Expected array"))?;
            if !(1..=366).contains(&vs.len()) {
                return Err(bad("versions", "每日安排版本数量无效"));
            }
            let mut prev = String::new();
            for x in vs {
                let full = flag(x, "enabled")? || x.get("item").is_some();
                allowed(
                    x,
                    if full {
                        "from_date enabled count item"
                    } else {
                        "from_date enabled"
                    },
                )?;
                ordered(
                    x,
                    &mut prev,
                    "versions",
                    "Rule versions must be ordered and unique",
                )?;
                if full {
                    int(&x["count"], "count", 0, 9999)?;
                    item(&mut x["item"], false, cat)?;
                }
            }
        }
    }
    if let Some(periods) = v.get("source_periods") {
        let mut prev = String::new();
        for x in list(periods, "source_periods")? {
            allowed(x, "from_date sources")?;
            ordered(
                x,
                &mut prev,
                "source_periods",
                "Source periods must be ordered and unique",
            )?;
            sources(&x["sources"])?;
        }
    }
    Ok(())
}
fn hours(v: &Value, id: &str) -> i64 {
    v[format!("{id}_hours")].as_i64().unwrap_or(8)
}
fn location(v: &Value) -> &str {
    v["feiyun_location"].as_str().unwrap_or("luoyang")
}
pub(super) fn dispatch(x: &Value, prefs: &Value, d: &str) -> Result<()> {
    let id = s(&x["id"]);
    if matches!(id, "luoyang" | "shouchun") {
        let periods = array(&prefs["routine_periods"]);
        let idx = periods.partition_point(|v| s(&v["from_date"]) <= d);
        let r = if idx == 0 { prefs } else { &periods[idx - 1] };
        let cost = hours(r, id) * if location(r) == id { 9 } else { 10 };
        if x["cost_per"].as_f64() != Some(cost as f64) {
            return Err(bad(
                "spend.cost_per",
                format!("Dispatch cost must match the day's settings ({cost} stamina)"),
            ));
        }
    }
    Ok(())
}
pub(super) fn custom_dispatch(v: &Value) -> bool {
    [&v["preferences"], &v["schedule"]["context"]["preferences"]]
        .into_iter()
        .any(|p| {
            std::iter::once(p)
                .chain(array(&p["routine_periods"]))
                .any(|r| {
                    location(r) != "luoyang"
                        || hours(r, "luoyang") != 8
                        || hours(r, "shouchun") != 8
                })
        })
}
