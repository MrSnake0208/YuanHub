use super::*;
pub(super) fn available(ops: &[Value], ids: &[Value], game: &str) -> bool {
    ids.iter().all(|id| {
        ops.iter()
            .any(|o| o["operator_id"] == *id && array(&o["games"]).contains(&json!(game)))
    })
}
fn distinct(v: &[Value]) -> bool {
    v.iter().collect::<HashSet<_>>().len() == v.len()
}
pub(super) fn validate_bonds(rows: &Value, g: &str) -> Result<()> {
    let mut seen = HashSet::new();
    let mut ids = HashSet::new();
    for r in rows
        .as_array()
        .filter(|a| a.len() <= 5000)
        .ok_or_else(|| invalid("含历史身份的目录最多5000条"))?
    {
        only(r, "bond_id game members action weather effect status")?;
        let id = s(&r["bond_id"]);
        let members = array(&r["members"]);
        if !id.strip_prefix("bond_").is_some_and(|x| {
            x.len() == 32
                && x.bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        }) || r["game"] != g
            || !ids.insert(id)
            || !seen.insert(identity(r))
        {
            return Err(invalid("目录 ID 或成员＋行动＋天气重复或非法"));
        }
        if !(2..=3).contains(&members.len())
            || !distinct(members)
            || members.iter().any(|m| s(m).trim().is_empty())
        {
            return Err(invalid("需要2或3名不同密探"));
        }
        if !matches!(
            s(&r["action"]),
            "arson"
                | "rumor"
                | "poison"
                | "undercover"
                | "gather"
                | "extinguish"
                | "purify"
                | "rescue"
        ) || !matches!(
            s(&r["weather"]),
            "sunny"
                | "rain"
                | "fog"
                | "wind"
                | "light_snow"
                | "heavy_snow"
                | "hurricane"
                | "thunder"
        ) || !matches!(s(&r["effect"]), "positive" | "negative")
            || !matches!(s(&r["status"]), "active" | "retired" | "invalid")
        {
            return Err(invalid("行动、天气、效果或状态非法"));
        }
    }
    Ok(())
}
fn check_text(v: &Value, max: usize) -> bool {
    v.as_str()
        .is_some_and(|t| !t.trim().is_empty() && len(t) <= max)
}
fn safe(x: &Value) -> bool {
    x.as_i64()
        .is_some_and(|n| (1..=9007199254740991).contains(&n))
}
fn sort(v: &Value) -> bool {
    v.as_i64().is_some_and(|n| i32::try_from(n).is_ok())
}
pub(in crate::catalogs) fn validate(v: &Value, ops: &[Value], publishing: bool) -> Result<()> {
    only(
        v,
        "game data_status coverage categories entries retired_ids catalog_version reward_items point_tracks reward_filter_keys",
    )?;
    let g = s(&v["game"]);
    validate_game(g)?;
    for (k, max) in [
        ("categories", 100),
        ("entries", 5000),
        ("retired_ids", 5000),
        ("reward_items", 512),
        ("point_tracks", 100),
        ("reward_filter_keys", 20),
    ] {
        if !v[k].is_array() || array(&v[k]).len() > max {
            return Err(invalid(format!("{k} 类型或条数非法")));
        }
    }
    if !matches!(s(&v["data_status"]), "empty" | "partial" | "complete")
        || !v["coverage"].is_string()
        || len(s(&v["coverage"])) > 2000
    {
        return Err(invalid("资料范围状态非法"));
    }
    let mut rewards = HashMap::new();
    for r in array(&v["reward_items"]) {
        only(r, "item_key name games")?;
        let key = s(&r["item_key"]);
        let games = array(&r["games"]);
        if key.len() > 100
            || !key.starts_with(|x: char| x.is_ascii_lowercase())
            || !key
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            || !check_text(&r["name"], 200)
            || games.is_empty()
            || !distinct(games)
            || games.iter().any(|x| validate_game(s(x)).is_err())
            || rewards.insert(key, r).is_some()
        {
            return Err(invalid("奖励物品键、名称或适用游戏非法"));
        }
    }
    let reward = |k: &Value| {
        rewards
            .get(s(k))
            .filter(|r| array(&r["games"]).contains(&json!(g)))
    };
    if !distinct(array(&v["reward_filter_keys"]))
        || array(&v["reward_filter_keys"])
            .iter()
            .any(|k| reward(k).is_none())
    {
        return Err(invalid("奖励筛选重复或引用未知物品"));
    }
    let mut cats = HashMap::new();
    for c in array(&v["categories"]) {
        only(c, "category_id name sort enabled")?;
        let id = s(&c["category_id"]);
        if !valid_id(id, 100)
            || !check_text(&c["name"], 100)
            || c.get("sort").is_some_and(|n| !sort(n))
            || c.get("enabled").is_some_and(|n| !n.is_boolean())
            || cats.insert(id, c["enabled"] != false).is_some()
        {
            return Err(invalid("分类 ID 或名称非法"));
        }
    }
    let mut tracks = HashSet::new();
    for t in array(&v["point_tracks"]) {
        only(t, "category_id item_key tiers")?;
        let cat = s(&t["category_id"]);
        if !tracks.insert(cat)
            || !cats.contains_key(cat)
            || reward(&t["item_key"]).is_none()
            || !(1..=20).contains(&array(&t["tiers"]).len())
        {
            return Err(invalid("积分配置非法"));
        }
        let mut last = 0;
        for tier in array(&t["tiers"]) {
            only(tier, "at quantity name icon")?;
            let n = tier["at"].as_i64().unwrap_or(0);
            if n <= last
                || !safe(&tier["at"])
                || !safe(&tier["quantity"])
                || !check_text(&tier["name"], 200)
                || !matches!(s(&tier["icon"]), "coins" | "ticket" | "title" | "frame")
            {
                return Err(invalid("积分档位非法"));
            }
            last = n
        }
    }
    let mut seen = HashSet::new();
    for e in array(&v["entries"]) {
        only(
            e,
            "achievement_id game category_id name condition sort is_hidden rewards target linked_metric operator_ids",
        )?;
        let id = s(&e["achievement_id"]);
        let active = !array(&v["retired_ids"]).contains(&e["achievement_id"]);
        let cat = s(&e["category_id"]);
        if !id.strip_prefix("yh_").is_some_and(|x| {
            (1..=96).contains(&x.len())
                && x.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        }) || !seen.insert(id)
            || e["game"] != g
            || !cats.contains_key(cat)
            || active && !cats[cat]
            || !sort(&e["sort"])
        {
            return Err(invalid("成就 ID、分类、顺序或游戏非法"));
        }
        if !e["name"].is_string()
            || len(s(&e["name"])) > 200
            || publishing && active && !check_text(&e["name"], 200)
            || !e["condition"].is_string()
            || len(s(&e["condition"])) > 4000
            || !e["is_hidden"].is_null() && !e["is_hidden"].is_boolean()
        {
            return Err(invalid("成就名称或条件不正确"));
        }
        if !e["target"].is_null()
            && e["target"]
                .as_i64()
                .is_none_or(|n| !(1..=1000000000000).contains(&n))
            || !e["linked_metric"].is_null()
                && (e["linked_metric"] != "yuan_bond_variants" || e["target"].is_null())
        {
            return Err(invalid("目标或联动指标不正确"));
        }
        let ids = array(&e["operator_ids"]);
        if e.get("operator_ids").is_some_and(|x| !x.is_array())
            || ids.len() > 100
            || !distinct(ids)
            || ids
                .iter()
                .any(|id| !id.is_string() || !ops.iter().any(|o| o["operator_id"] == *id))
            || publishing && active && !available(ops, ids, g)
        {
            return Err(invalid("关联密探不存在、重复或不支持当前游戏"));
        }
        if !e["rewards"].is_null() && !e["rewards"].is_array() {
            return Err(invalid("奖励须为数组"));
        }
        let mut keys = HashSet::new();
        let mut total = 0;
        for r in array(&e["rewards"]) {
            only(r, "item_key name quantity")?;
            if !keys.insert(s(&r["item_key"]))
                || !safe(&r["quantity"])
                || reward(&r["item_key"]).is_none_or(|x| x["name"] != r["name"])
            {
                return Err(invalid("奖励物品键、名称、数量或适用游戏不匹配"));
            }
            total += r["quantity"].as_i64().unwrap_or(0);
            if total > 9007199254740991 {
                return Err(invalid("奖励数量合计超过安全整数"));
            }
        }
    }
    if array(&v["retired_ids"])
        .iter()
        .any(|id| !seen.contains(s(id)))
    {
        return Err(invalid("退役 ID 必须存在于草稿"));
    }
    Ok(())
}
pub(super) fn preview(v: &Value, next: &Value, restore: &Value, errors: Vec<String>) -> Value {
    let old = &v["published"]["content"];
    let mut changes = vec![];
    let mut categories = vec![];
    let mut progress = vec![];
    for (list, key) in [("entries", "achievement_id"), ("categories", "category_id")] {
        let find = |data: &Value| {
            array(&data[list])
                .iter()
                .filter(|e| list != "entries" || !array(&data["retired_ids"]).contains(&e[key]))
                .map(|e| (s(&e[key]).to_string(), e.clone()))
                .collect::<indexmap::IndexMap<_, _>>()
        };
        let left = find(old);
        let right = find(next);
        let mut seen = HashSet::new();
        for id in left.keys().chain(right.keys()) {
            if !seen.insert(id) {
                continue;
            }
            let a = left.get(id);
            let b = right.get(id);
            if a == b {
                continue;
            }
            if list == "entries" {
                changes.push(json!({"achievement_id":id,"name":b.or(a).map(|row| &row["name"]),"kind":if a.is_none(){"add"}else if b.is_none(){"retire"}else{"update"}}))
            } else {
                let desc = |row: Option<&Value>| {
                    row.map_or("未收录".into(), |x| {
                        format!(
                            "{}（顺序{}，{}）",
                            s(&x["name"]),
                            x["sort"],
                            if x["enabled"] == false {
                                "停用"
                            } else {
                                "启用"
                            }
                        )
                    })
                };
                categories.push(format!("{id}：{} → {}", desc(a), desc(b)))
            }
        }
    }
    for e in array(&next["entries"]) {
        let id = s(&e["achievement_id"]);
        let x = &v["identities"][id];
        if !x.is_null() && x["target"] != e["target"] {
            progress.push(format!("{id}：{} → {}", x["target"], e["target"]))
        }
    }
    let k = "reward_items point_tracks reward_filter_keys";
    compact(
        json!({"expected_revision":v["revision"],"changes":changes,"category_changes":categories,"errors":errors,"progress_changes":progress,"restored_from":restore,"settings_changed":fields(old,k)!=fields(next,k)}),
    )
}
pub(super) fn import(v: &mut Value, b: &Value, ops: &[Value]) -> Result<Vec<Value>> {
    let update = b["strategy"] == "update";
    if !update && b["strategy"] != "keep" {
        return Err(invalid("strategy 只允许 keep 或 update"));
    }
    let mut data = &b["document"];
    if data.get("format").is_some() {
        if data["format"] != "yuanhub-achievement-catalog"
            || data["schema_version"].as_i64() != Some(1)
        {
            return Err(invalid("不支持的目录导入格式"));
        }
        data = &data["catalog"]
    }
    if data["game"] != v["game"]
        || !data["categories"].is_array()
        || array(&data["categories"]).len() > 100
        || !data["entries"].is_array()
        || array(&data["entries"]).len() > 5000
    {
        return Err(invalid("导入目录的游戏或条数不匹配"));
    }
    let mut items = vec![];
    let mut mapped = HashMap::new();
    for (list, key, ids) in [
        ("categories", "category_id", "category_ids"),
        ("entries", "achievement_id", "issued_ids"),
    ] {
        let cats = list == "categories";
        let mut seen = HashSet::new();
        if !cats {
            for k in ["reward_items", "point_tracks", "reward_filter_keys"] {
                if data.get(k).is_some() && (update || array(&v["draft"][k]).is_empty()) {
                    v["draft"][k] = data[k].clone()
                }
            }
            if let Some(tracks) = v["draft"]["point_tracks"].as_array_mut() {
                for t in tracks {
                    if let Some(id) = mapped.get(s(&t["category_id"])) {
                        t["category_id"] = json!(id)
                    }
                }
            }
        }
        for (i, row) in array(&data[list]).iter().enumerate() {
            let supplied = s(&row[key]);
            let index = if cats { -(i as i64) - 1 } else { i as i64 };
            let out = (|| -> Result<(&str, String)> {
                if !row.is_object()
                    || row.get(key).is_some_and(|x| !x.is_string())
                    || !supplied.is_empty() && !seen.insert(supplied)
                    || cats && supplied.is_empty()
                {
                    return Err(invalid("条目或 ID 非法"));
                }
                let mut x = row.clone();
                if cats {
                    defaults(&mut x, &json!({"enabled":true,"sort":0}))
                } else {
                    defaults(&mut x, &json!({"condition":"","sort":i,"operator_ids":[]}));
                    if let Some(id) = mapped.get(s(&x["category_id"])) {
                        x["category_id"] = json!(id)
                    }
                }
                let pos = array(&v["draft"][list])
                    .iter()
                    .position(|x| x[key] == supplied);
                if let Some(n) = pos {
                    if cats {
                        mapped.insert(supplied.to_string(), supplied.to_string());
                    }
                    if v["draft"][list][n] == x {
                        return Ok(("same", "无变化".into()));
                    }
                    if update {
                        v["draft"][list][n] = x
                    }
                    return Ok((
                        "conflict",
                        if update {
                            "资料冲突；更新草稿"
                        } else {
                            "资料冲突；保留当前"
                        }
                        .into(),
                    ));
                }
                if cats && (supplied.starts_with("cat_") || array(&v[ids]).contains(&row[key]))
                    || !cats && !supplied.trim().is_empty()
                {
                    return Ok(("unmatched", "未知或历史 ID，不按名称合并".into()));
                }
                let id = if cats { uid("cat") } else { aid(s(&v["game"])) };
                if cats {
                    mapped.insert(supplied.into(), id.clone());
                }
                x[key] = json!(id);
                push(&mut v["draft"][list], x)?;
                push(&mut v[ids], json!(id))?;
                Ok(("add", "新增草稿（系统发号）".into()))
            })();
            let (outcome, message) =
                out.unwrap_or_else(|e| ("invalid", s(&e.1["message"]).to_string()));
            if !cats || outcome != "same" {
                items.push(compact(json!({"index":index,"achievement_id":row[key],"outcome":outcome,"message":message})))
            }
        }
    }
    coverage(&mut v["draft"]);
    if let Err(e) = validate(&v["draft"], ops, false) {
        items.push(json!({"index":-101,"outcome":"invalid","message":e.1["message"]}))
    }
    Ok(items)
}
