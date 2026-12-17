use super::*;
use chrono::NaiveDate;
use sha2::{Digest, Sha256};
const MAX: i64 = 9007199254740991;
pub fn revision(v: &Value) -> Result<i64> {
    if v.is_null() {
        return Ok(0);
    }
    v["revision"]
        .as_i64()
        .filter(|r| *r >= 0)
        .ok_or_else(storage)
}
pub fn annotation(v: &Value) -> Value {
    let mut out = fields(v, "operator_id growth_state note revision updated_at");
    if out["growth_state"].is_null() || out["growth_state"] == "discarded" {
        out["growth_state"] = json!("active")
    }
    out
}
pub fn annotation_conflict() -> Error {
    err(409, "annotation_revision_conflict", "Revision conflict")
}
pub fn annotate(id: &str, old: &Value, body: &Value) -> Result<(Value, bool)> {
    let map = body.as_object().ok_or_else(|| invalid("Invalid request"))?;
    if let Some(k) = map
        .keys()
        .find(|k| !matches!(k.as_str(), "expected_revision" | "growth_state" | "note"))
    {
        return Err(invalid(format!("Unknown field: {k}")));
    }
    let exp = body["expected_revision"]
        .as_i64()
        .filter(|n| *n >= 0)
        .ok_or_else(|| invalid("expected_revision must be a non-negative integer"))?;
    if map.len() == 1 {
        return Err(invalid("annotation update has no fields"));
    }
    let mut out = annotation(old);
    if let Some(g) = map.get("growth_state") {
        match s(g) {
            "discarded" => {}
            "active" | "graduated" | "skip" => out["growth_state"] = g.clone(),
            _ => return Err(err(422, "invalid_growth_state", "Invalid growth_state")),
        }
    }
    if let Some(n) = map.get("note") {
        if !n.is_null() && n.as_str().is_none_or(|v| len(v) > 1000) {
            return Err(invalid(
                "note must be null or a string with at most 1000 characters",
            ));
        }
        out["note"] = n.clone();
    }
    if !old.is_null() && annotation(old) == out {
        return Ok((out, false));
    }
    if revision(old)? != exp {
        return Err(annotation_conflict());
    }
    out["operator_id"] = json!(id);
    let change =
        !(old.is_null() && body["growth_state"] == "discarded" && !map.contains_key("note"));
    out["revision"] = json!(if change {
        exp.checked_add(1).ok_or_else(annotation_conflict)?
    } else {
        0
    });
    out["updated_at"] = if change {
        timestamp()
    } else {
        json!("1970-01-01T00:00:00Z")
    };
    Ok((out, change))
}
pub fn org_error(field: &str) -> Error {
    located(
        err(
            422,
            "invalid_operator_organization",
            format!("分类设置无效：{field}"),
        ),
        None,
        Some(field),
    )
}
pub fn org_conflict() -> Error {
    err(
        409,
        "operator_organization_revision_conflict",
        "分类已在其他设备修改，请重新读取后再保存",
    )
}
fn ids(v: &Value, k: &str, max: usize) -> Result<Vec<String>> {
    let list = v
        .as_array()
        .filter(|a| a.len() <= max)
        .ok_or_else(|| org_error(k))?;
    let mut seen = HashSet::new();
    list.iter()
        .map(|x| {
            let id = s(x);
            if !(1..=128).contains(&len(id)) || !seen.insert(id) {
                Err(org_error(k))
            } else {
                Ok(id.to_owned())
            }
        })
        .collect()
}
pub fn retire(v: &mut Value) {
    if let Some(order) = v["status_order"].as_array_mut() {
        order.retain(|x| x != "discarded")
    }
}
pub fn organization(mut body: Value) -> Result<(i64, Value, Vec<String>)> {
    if !only(
        &body,
        "schema_version status_order pinned_ids tags expected_revision",
    ) {
        return Err(org_error("unknown field"));
    }
    if body["schema_version"] != 1 {
        return Err(org_error("schema_version"));
    }
    let rev = body["expected_revision"]
        .as_i64()
        .filter(|r| (0..MAX).contains(r))
        .ok_or_else(|| org_error("expected_revision"))?;
    let mut order = ids(&body["status_order"], "status_order", 4)?;
    order.retain(|x| x != "discarded");
    order.sort();
    if order != ["active", "graduated", "skip"] {
        return Err(org_error("status_order"));
    }
    let mut refs = ids(&body["pinned_ids"], "pinned_ids", 1000)?;
    let mut names = HashSet::new();
    let mut keys = HashSet::new();
    for tag in body["tags"]
        .as_array_mut()
        .filter(|a| a.len() <= 20)
        .ok_or_else(|| org_error("tags"))?
    {
        if !only(tag, "id name operator_ids") {
            return Err(org_error("unknown field"));
        }
        let id = s(&tag["id"]);
        if !(1..=80).contains(&id.len())
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            || !keys.insert(id.to_owned())
        {
            return Err(org_error("tags.id"));
        }
        let name = s(&tag["name"]).trim().to_owned();
        if !(1..=40).contains(&len(&name)) || !names.insert(name.clone()) {
            return Err(org_error("tags.name"));
        }
        tag["name"] = json!(name);
        refs.extend(ids(&tag["operator_ids"], "tags.operator_ids", 1000)?);
    }
    body.as_object_mut()
        .ok_or_else(storage)?
        .shift_remove("expected_revision");
    retire(&mut body);
    Ok((rev, body, refs))
}
pub fn validate_rules(v: &Value) -> Result<()> {
    let mut names = HashSet::new();
    if !exact(v, "version source verified_on milestones subjects")
        || s(&v["version"]).trim().is_empty()
        || s(&v["source"]).trim().is_empty()
        || s(&v["verified_on"]).parse::<NaiveDate>().is_err()
        || !(1..=1000).contains(&array(&v["subjects"]).len())
        || array(&v["subjects"]).iter().any(|x| {
            !exact(x, "name max")
                || s(&x["name"]).trim().is_empty()
                || !names.insert(s(&x["name"]))
                || !matches!(x["max"].as_i64(), Some(2000 | 10000))
        })
    {
        return Err(storage());
    }
    let mut previous = -1;
    for m in v["milestones"]
        .as_array()
        .filter(|a| a.len() <= 1000)
        .ok_or_else(storage)?
    {
        if !exact(m, "at rewards") {
            return Err(storage());
        }
        previous = m["at"]
            .as_i64()
            .filter(|n| *n > previous && *n <= 10000)
            .ok_or_else(storage)?;
        let mut keys = HashSet::new();
        for r in m["rewards"]
            .as_array()
            .filter(|a| a.len() <= 100)
            .ok_or_else(storage)?
        {
            if !exact(r, "item_key name quantity")
                || s(&r["item_key"]).trim().is_empty()
                || s(&r["name"]).trim().is_empty()
                || !keys.insert(s(&r["item_key"]))
                || !matches!(r["quantity"].as_i64(), Some(1..=MAX))
            {
                return Err(storage());
            }
        }
    }
    Ok(())
}
pub fn relationship_error(msg: impl AsRef<str>) -> Error {
    err(422, "invalid_operator_relationship", msg)
}
pub fn relationship_conflict() -> Error {
    err(
        409,
        "operator_relationship_conflict",
        "记录或规则已变化，请重新读取并核对后保存",
    )
}
pub fn snapshot(game: &str, document: &Value, rows: &[Value]) -> Result<Value> {
    if !game_ok(game) {
        return Err(relationship_error("请选择有效游戏"));
    }
    let mut eligible = rows
        .iter()
        .filter(|v| array(&v["games"]).iter().any(|g| g == game))
        .collect::<Vec<_>>();
    eligible.sort_by_key(|v| s(&v["operator_id"]));
    let roots = eligible
        .iter()
        .filter(|v| v["sp_of"].is_null())
        .map(|v| (s(&v["operator_id"]), *v))
        .collect::<HashMap<_, _>>();
    let mut names = HashMap::new();
    for root in roots.values() {
        *names.entry(s(&root["name"])).or_insert(0) += 1;
    }
    let caps = array(&document["subjects"])
        .iter()
        .map(|v| (s(&v["name"]), v["max"].as_i64()))
        .collect::<HashMap<_, _>>();
    let mut resolved = json!({});
    for v in eligible {
        let id = s(&v["operator_id"]);
        let owner = v["sp_of"].as_str().unwrap_or(id);
        let Some(root) = roots.get(owner) else {
            continue;
        };
        let name = s(&root["name"]);
        let trust = caps
            .get(name)
            .filter(|_| names.get(name) == Some(&1))
            .map(|max| {
                let milestones = array(&document["milestones"])
                    .iter()
                    .filter(|m| m["at"].as_i64() <= *max)
                    .collect::<Vec<_>>();
                json!({"max":max,"complete":true,"source":document["source"],
                "verified_on":document["verified_on"],"milestones":milestones})
            });
        resolved[id] = json!({"trust_owner_id":owner,"trust":trust,"rumors":null});
    }
    let digest = hex::encode(Sha256::digest(format!("{document}{resolved}")));
    Ok(
        json!({"game":game,"version":format!("{}:{digest}",s(&document["version"])),"operators":resolved}),
    )
}
pub fn relationships(
    body: &Value,
    rules: &Value,
    old: &Value,
    eligible: &HashSet<&str>,
) -> Result<Value> {
    let bad = |msg: &str| relationship_error(msg);
    if !exact(body, "expected_revision catalog_version entries") {
        return Err(bad("请提供记录版本、规则版本和修改内容"));
    }
    let rev = body["expected_revision"]
        .as_i64()
        .filter(|n| (0..MAX).contains(n))
        .ok_or_else(|| bad("记录版本无效"))?;
    if body["catalog_version"] != rules["version"] {
        return Err(relationship_conflict());
    }
    let updates = body["entries"]
        .as_object()
        .filter(|v| (1..=1000).contains(&v.len()) && body.to_string().len() <= 1048576)
        .ok_or_else(|| bad("修改内容无效或过大"))?;
    let operators = rules["operators"].as_object().ok_or_else(storage)?;
    let mut canonical = serde_json::Map::new();
    for (id, patch) in updates {
        if !eligible.contains(id.as_str()) {
            return Err(relationship_error(format!(
                "密探不存在或不属于当前游戏：{id}"
            )));
        }
        let changes = patch
            .as_object()
            .filter(|m| !m.is_empty() && only(patch, "trust rumors"))
            .ok_or_else(|| bad("仅支持信赖值和传闻数量"))?;
        for (k, v) in changes {
            let owner = if k == "trust" {
                rules["operators"][id]["trust_owner_id"]
                    .as_str()
                    .unwrap_or(id)
            } else {
                id
            };
            if !eligible.contains(owner) {
                return Err(bad("共享信赖主体无效"));
            }
            if !v.is_null() {
                let value = v
                    .as_i64()
                    .filter(|n| (0..=MAX).contains(n))
                    .ok_or_else(|| bad("进度必须为非负安全整数，留空表示未记录"))?;
                if rules["operators"][owner][k]["max"]
                    .as_i64()
                    .is_some_and(|m| value > m)
                {
                    return Err(bad("进度超过已核准上限"));
                }
            }
            let entry = canonical.entry(owner).or_insert(json!({}));
            if entry.get(k).is_some_and(|x| x != v) {
                return Err(bad("共享信赖值冲突，请先核对"));
            }
            entry[k] = v.clone();
        }
    }
    if revision(old)? != rev {
        return Err(relationship_conflict());
    }
    let mut entries = if old.is_null() {
        json!({})
    } else {
        old["entries"].clone()
    };
    let map = entries.as_object_mut().ok_or_else(storage)?;
    for (id, rule) in operators {
        let owner = s(&rule["trust_owner_id"]);
        if owner != id
            && canonical
                .get(owner)
                .is_some_and(|p| p.get("trust").is_some())
            && let Some(e) = map.get_mut(id).and_then(Value::as_object_mut)
        {
            e.shift_remove("trust");
            if e.is_empty() {
                map.shift_remove(id);
            }
        }
    }
    for (id, patch) in canonical {
        let e = map
            .entry(id.clone())
            .or_insert(json!({}))
            .as_object_mut()
            .ok_or_else(storage)?;
        for (k, v) in patch.as_object().ok_or_else(storage)? {
            if v.is_null() {
                e.shift_remove(k);
            } else {
                e.insert(k.clone(), v.clone());
            }
        }
        if e.is_empty() {
            map.shift_remove(&id);
        }
    }
    if map.len() > 1000 {
        return Err(bad("记录数量超过上限"));
    }
    Ok(entries)
}
pub fn milestone_keys(c: &Value) -> Vec<String> {
    let mut keys = (1..=1 + (maximum(c) - 1) / 6)
        .map(|i| format!("star_{i}"))
        .collect::<Vec<_>>();
    if awakening(c) {
        keys.push("awakening".into())
    }
    keys
}
pub fn milestone_error(msg: &str) -> Error {
    err(400, "invalid_milestone", msg)
}
pub fn milestone_conflict() -> Error {
    err(
        409,
        "milestone_revision_conflict",
        "记录已变化，请重新读取后保存",
    )
}
pub fn dates(body: &Value, keys: &[String], today: NaiveDate) -> Result<(i64, Value)> {
    if !exact(body, "expected_revision dates") {
        return Err(milestone_error("请提供日期与记录版本"));
    }
    let rev = body["expected_revision"]
        .as_i64()
        .filter(|r| (0..i64::MAX).contains(r))
        .ok_or_else(|| milestone_error("记录版本无效"))?;
    let values = body["dates"]
        .as_object()
        .filter(|m| m.keys().all(|k| keys.contains(k)))
        .ok_or_else(|| milestone_error("不支持的化极阶段"))?;
    let mut result = json!({});
    let mut last = None;
    for k in keys {
        let Some(v) = values.get(k).filter(|x| !x.is_null()) else {
            continue;
        };
        let raw = s(v);
        if raw.len() != 10
            || !raw.bytes().enumerate().all(|(i, b)| {
                if i == 4 || i == 7 {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
        {
            return Err(milestone_error("日期须为 YYYY-MM-DD"));
        }
        let date = raw
            .parse::<NaiveDate>()
            .map_err(|_| milestone_error("日期不存在"))?;
        if raw.starts_with("0000") || date > today {
            return Err(milestone_error("日期不能晚于今天"));
        }
        if last.is_some_and(|d| d > date) {
            return Err(milestone_error("后续星级日期不能早于前一阶段"));
        }
        last = Some(date);
        result[k] = v.clone();
    }
    Ok((rev, result))
}
