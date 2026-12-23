use super::*;
use crate::account::{Account, digest};
use regex::Regex;
use serde_json::Map;
use std::sync::LazyLock;

pub fn sources(rows: &[Value], game: &str, changed: bool) -> Result<(Map<String, Value>, Value)> {
    let mut updated = Value::Null;
    let mut entries = Map::new();
    for source in ["*", "universal", game] {
        if changed && source != game {
            continue;
        }
        let mut matching = rows.iter().filter(|r| r["game"] == source);
        if let Some(r) = matching.next()
            && matching.next().is_none()
        {
            entries.extend(r["entries"].as_object().ok_or_else(storage)?.clone());
            updated = r["updated_at"].clone();
        }
    }
    Ok((entries, updated))
}

pub fn visible_entry(e: &Value, c: &Value) -> Option<Value> {
    if !matches!(e["level"].as_i64(), Some(0..=100))
        || !matches!(e["elite"].as_i64(), Some(0..=17))
        || !e["star_level"]
            .as_i64()
            .is_some_and(|n| (0..=if c["sp_of"].is_null() { 31 } else { 5 }).contains(&n))
    {
        return None;
    }
    let mut facts = current::display_facts(e, c);
    if facts["owned"] != true {
        return None;
    }
    if !facts["stage"]
        .as_i64()
        .is_some_and(|n| (0..=maximum(c)).contains(&n))
    {
        facts["stage"] = Value::Null
    }
    if !awakening(c) || !facts["awakened"].is_boolean() {
        facts["awakened"] = Value::Null
    }
    // Resolve saved names only against an unambiguous catalog entry when projecting.
    let mut out = current::normalize(e, &Value::Null);
    out["huaji"] = facts;
    if e["combat_stats"].is_object() {
        let mut odd = json!({});
        let limits = current::combat::limits(c).ok()?;
        if let Some(values) = e["combat_stats"]["oddities"].as_object() {
            for (k, v) in values {
                let Some(i) = ["attack", "hp", "special"].iter().position(|n| *n == k) else {
                    continue;
                };
                let Some(n) = v["current"].as_f64() else {
                    continue;
                };
                if n >= 0.0
                    && n <= limits[i] as f64
                    && (n * if i == 2 { 10.0 } else { 1.0 }).fract() == 0.0
                {
                    odd[k] = json!({"current":if n.fract()==0.0{json!(n as i64)}else{json!(n)}});
                }
            }
        }
        out["combat_stats"] = fields(
            &e["combat_stats"],
            "manual_attack manual_hp observed_attack observed_hp display_mode",
        );
        out["combat_stats"]["oddities"] = odd;
    } else {
        out["combat_stats"] = Value::Null
    }
    Some(out)
}
pub(crate) fn stone_name(kind: &str, name: &Value) -> Value {
    let names = match kind {
        "main" => "天府 武曲 天相 太阳 巨门 七杀 破军 贪狼 紫微 天同 太阴 天机 天梁 廉贞",
        "support" => {
            "解神 文曲 擎羊 天钺 右弼 天马 天魁 左辅 三台 阴煞 天巫 文昌 红鸾 地劫 禄存 天刑 陀螺 铃星 天姚 地空 火星 八座 恩光 天贵"
        }
        _ => "",
    };
    json!(names.split_whitespace().find(|n| *n == s(name)))
}
pub(crate) fn valid_stone(v: &Value) -> bool {
    let max = match s(&v["quality"]) {
        "white" => 30,
        "green" => 40,
        "blue" => 50,
        "purple" | "orange" => 60,
        _ => return false,
    };
    matches!(s(&v["kind"]), "main" | "support")
        && v["level"].as_i64().is_some_and(|n| (1..=max).contains(&n))
}
pub fn can_calculate(d: &panel::Snapshot) -> bool {
    let mut ids = HashSet::new();
    !d.entries.is_empty()
        && (d.equipped.is_null() || !d.state.is_null())
        && array(&d.state["inventory"]).iter().all(|v| {
            valid_stone(v)
                && !stone_name(s(&v["kind"]), &v["name"]).is_null()
                && v["instance_id"].as_str().is_some_and(|id| ids.insert(id))
        })
}
fn equipped(d: &panel::Snapshot) -> HashMap<&str, Value> {
    let mut inventory = HashMap::new();
    for v in array(&d.state["inventory"]) {
        inventory
            .entry(s(&v["instance_id"]))
            .and_modify(|v| *v = None)
            .or_insert(Some(v));
    }
    let mut used = HashSet::new();
    let mut duplicate = HashSet::new();
    let rows = array(&d.equipped["loadouts"]);
    for row in rows {
        for key in panel::SLOTS {
            if let Some(id) = row["slots"][key].as_str()
                && !used.insert(id)
            {
                duplicate.insert(id);
            }
        }
    }
    let mut out = HashMap::new();
    for row in rows {
        let id = s(&row["operator_id"]);
        let mut stones = vec![];
        if !out.contains_key(id) {
            for slot in panel::SLOTS {
                let instance = s(&row["slots"][slot]);
                if instance.trim().is_empty() || duplicate.contains(instance) {
                    continue;
                }
                let Some(Some(v)) = inventory.get(instance) else {
                    continue;
                };
                let kind = if slot.starts_with("main") {
                    "main"
                } else {
                    "support"
                };
                if v["kind"] == kind && valid_stone(v) {
                    stones.push(json!({"name":stone_name(kind,&v["name"]),"type":slot.replace("support","assist"),"level":v["level"]}));
                }
            }
        }
        out.insert(id, Value::Array(stones));
    }
    out
}
fn legacy_stones(e: &Value) -> Value {
    let mut groups = indexmap::IndexMap::new();
    for v in array(&e["star_stones"]) {
        let k = s(&v["type"]);
        if matches!(
            k,
            "main1" | "main2" | "main3" | "assist1" | "assist2" | "assist3"
        ) && matches!(v["level"].as_i64(), Some(0..=60))
        {
            groups.entry(k).and_modify(|s| *s = None).or_insert(Some(v));
        }
    }
    Value::Array(
        groups
            .into_iter()
            .filter_map(|(k, v)| {
                let v = v?;
                let kind = if k.starts_with("main") {
                    "main"
                } else {
                    "support"
                };
                Some(json!({"name":stone_name(kind,&v["name"]),"type":k,"level":v["level"]}))
            })
            .collect(),
    )
}
fn discs(e: &Value, c: &Value) -> Value {
    Value::Array(array(&e["disc_loadouts"]).iter().take(2).enumerate().map(|(i,row)|{
        let mut seen=HashSet::new();
        let discs:Vec<_>=array(&row["discs"]).iter().filter_map(|v|{
            let name=v["ot_name"].as_str()?;
            let mut matches=array(&c["discs"]).iter().filter(|d|d["ot_name"]==name||array(&d["aliases"]).contains(&v["ot_name"]));
            let d=matches.next()?;
            if matches.next().is_some()||!seen.insert(d["ot_name"].as_str()?){return None}
            Some(fields(d,"ot_name abbreviation color desp"))
        }).take(3).collect();
        let status=match s(&row["status"]){"perfect"=>"perfect","reroll"=>"reroll",_=>"unmarked"};
        json!({"id":(i+1).to_string(),"name":format!("配置 {}",i+1),"discs":discs,"status":status})
    }).collect())
}
fn display(stats: &Value, p: &Value, auto: bool) -> Value {
    let complete = p["status"] == "calculated" && p["attack"].is_u64() && p["hp"].is_u64();
    let select = |key: &str| {
        let saved = ["manual", "observed"]
            .iter()
            .find_map(|k| stats[format!("{k}_{key}")].as_i64().filter(|n| *n >= 0));
        let mode = s(&stats["display_mode"][key]);
        if complete && (mode == "auto" || mode != "manual" && auto && saved.is_none()) {
            p[key].clone()
        } else {
            json!(saved)
        }
    };
    json!({"attack":select("attack"),"hp":select("hp")})
}
pub fn view(
    row: &Account,
    d: &panel::Snapshot,
    updated: Value,
    growth: &HashMap<String, String>,
    views: &[String],
) -> Value {
    let stones = equipped(d);
    let panels = if d.rules.is_some() {
        d.shared_panels()
    } else {
        Value::Null
    };
    let mut entries = Map::new();
    for (id, e) in &d.entries {
        let state = match growth.get(id).map(String::as_str) {
            Some("graduated") => "graduated",
            Some("skip") => "skip",
            _ => "active",
        };
        let stats = &e["combat_stats"];
        entries.insert(id.clone(),json!({"level":e["level"],"elite":e["elite"],"star_level":e["star_level"],"growth_state":state,
            "disc_loadouts":discs(e,&d.catalog[id]),"star_stones":stones.get(id.as_str()).cloned().unwrap_or_else(||legacy_stones(e)),
            "combat_stats":stats.as_object().map(|_|fields(stats,"oddities")),"huaji":e["huaji"],"level_breakthrough_stage":current::stage(e),
            "display_panel":display(stats,&panels[id],row.auto)}));
    }
    json!({"game":row.game,"catalog_version":d.catalog.values().map(|c|s(&c["catalog_version"])).max().unwrap_or(""),
        "updated_at":updated,"entries":entries,"tags":[],"available_views":views})
}
pub fn tags(tags: &Value, members: &Map<String, Value>) -> Option<(Value, String)> {
    static UNSAFE: LazyLock<Regex> = LazyLock::new(|| {
        crate::fixed_pattern(r"(?i)[\p{Cc}\p{Cf}]|bearer\s|https?://|[0-9a-f]{32}|[0-9a-f]{8}-[0-9a-f-]{27}|(?:token|secret|password)\s*[:=]|[\w.+-]+@[\w.-]+")
    });
    let tags = tags.as_array()?;
    if !(1..=20).contains(&tags.len()) {
        return None;
    }
    let mut safe = vec![];
    for item in tags {
        let name = s(&item["name"]);
        let id = s(&item["id"]);
        if !(1..=80).contains(&id.len())
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            || !(1..=40).contains(&len(name))
            || name.trim() != name
            || UNSAFE.is_match(name)
            || ["id", "name"]
                .iter()
                .any(|&k| tags.iter().filter(|t| t[k] == item[k]).count() != 1)
        {
            continue;
        }
        let mut ids: Vec<_> = array(&item["operator_ids"])
            .iter()
            .filter_map(Value::as_str)
            .filter(|id| members.contains_key(*id))
            .collect();
        ids.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        ids.dedup();
        if !ids.is_empty() {
            safe.push((name, ids))
        }
    }
    if safe.is_empty() {
        return None;
    }
    safe.sort_by_key(|(name, _)| *name);
    let hash = digest(&serde_json::to_string(&safe).ok()?);
    let data = safe
        .into_iter()
        .enumerate()
        .map(|(i, (name, ids))| json!({"id":(i+1).to_string(),"name":name,"operator_ids":ids}))
        .collect();
    Some((Value::Array(data), hash))
}

pub fn annual(entries: &Map<String, Value>, catalog: &HashMap<String, Value>, game: &str) -> Result<Value> {
    let mut ids: Vec<_> = entries.keys().collect();
    ids.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let mut owned = vec![];
    let mut awake = vec![];
    let mut five = 0;
    let mut times = HashMap::new();
    for &id in &ids {
        let e = &entries[id];
        if !e["updated_at"].is_null() {
            times.insert(id, crate::catalogs::instant(&e["updated_at"])?);
        }
        let Some(operator) = catalog.get(id) else { continue };
        if !array(&operator["games"]).iter().any(|g| g == game) {
            continue;
        }
        let h = current::display_facts(e, operator);
        if h["owned"] == true {
            owned.push(id);
            if h["awakened"] == true {
                awake.push(id)
            }
            if h["stage"] == 25 {
                five += 1
            }
        }
    }
    let by_rarity = |id: &&String| {
        std::cmp::Reverse(catalog.get(*id).and_then(|v| v["rarity"].as_i64()).unwrap_or(0))
    };
    owned.sort_by_key(by_rarity);
    awake.sort_by_key(by_rarity);
    let recent = times.len() == ids.len();
    if recent {
        ids.sort_by_key(|id| std::cmp::Reverse(times[id]))
    } else {
        ids.sort_by_key(by_rarity)
    }

    let counts = (ids.len(), owned.len(), awake.len());
    ids.truncate(12);
    owned.truncate(6);
    awake.truncate(6);
    Ok(
        json!({"current_recorded_count":counts.0,"featured_ids":ids,"sort":if recent{"recent"}else{"catalog"},
        "owned":counts.1,"owned_ids":owned,"awakened":counts.2,"awakened_ids":awake,"five_plus":five}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn annual_ownership_requires_current_game_and_features_high_rarity_first() {
        let entry = json!({"huaji":{"owned":true,"stage":25,"awakened":true}});
        let entries = json!({"a":entry,"b":entry,"z":entry,"unknown":entry,"other":entry});
        let catalog = HashMap::from([
            ("a".into(), json!({"games":["如鸢"],"rarity":4})),
            ("b".into(), json!({"games":["如鸢"],"rarity":5})),
            ("z".into(), json!({"games":["如鸢"],"rarity":5})),
            ("other".into(), json!({"games":["代号鸢"],"rarity":5})),
        ]);
        let result = annual(entries.as_object().unwrap(), &catalog, "如鸢").unwrap();
        assert_eq!(result["owned"], 3);
        assert_eq!(result["awakened"], 3);
        assert_eq!(result["five_plus"], 3);
        assert_eq!(result["owned_ids"], json!(["b","z","a"]));
        assert_eq!(result["awakened_ids"], result["owned_ids"]);
    }

    #[test]
    fn public_snapshot_drops_generic_after_switch_and_skips_ambiguous_rows() {
        let mut rows = vec![
            json!({"game":"*","entries":{"a":1,"b":2}}),
            json!({"game":"universal","entries":{"a":3}}),
            json!({"game":"代号鸢","entries":{"c":4}}),
            json!({"game":"如鸢","entries":{"a":5},"updated_at":"current"}),
        ];
        let (before, updated) = sources(&rows, "如鸢", false).unwrap();
        assert_eq!(json!(before), json!({"a":5,"b":2}));
        assert_eq!(updated, "current");
        assert_eq!(
            json!(sources(&rows, "如鸢", true).unwrap().0),
            json!({"a":5})
        );
        rows.push(rows[3].clone());
        assert!(sources(&rows, "如鸢", true).unwrap().0.is_empty());
    }
    #[test]
    fn tags_use_only_visible_members_and_public_sequence() {
        let members = serde_json::from_value(json!({"b":{},"a":{}})).unwrap();
        let (tags, hash) = tags(
            &json!([
                {"id":"original","name":"Z","operator_ids":["other","b","a","a"]},
                {"id":"hidden","name":"A","operator_ids":["other"]},
                {"id":"bad","name":"secret=value","operator_ids":["b"]},
                {"id":"first","name":"B","operator_ids":["b"]}
            ]),
            &members,
        )
        .unwrap();
        assert_eq!(
            tags,
            json!([{"id":"1","name":"B","operator_ids":["b"]},{"id":"2","name":"Z","operator_ids":["a","b"]}])
        );
        assert_eq!(hash, digest(r#"[["B",["b"]],["Z",["a","b"]]]"#));
    }
    #[test]
    fn conceal_notes_and_use_only_safe_panel_values() {
        let e = json!({"level":1,"star_level":1,"elite":0,"note":"private","combat_stats":{"manual_attack":88,"observed_hp":-1,"oddities":{"attack":{"current":3.5},"hp":{"current":2.0},"custom":{"current":1}}}});
        let v = visible_entry(&e, &json!({"rarity":5})).unwrap();
        assert!(v.get("note").is_none());
        let stats = &v["combat_stats"];
        assert_eq!(stats["oddities"], json!({"hp":{"current":2}}));
        assert_eq!(
            display(stats, &Value::Null, true),
            json!({"attack":88,"hp":null})
        );
        assert_eq!(
            display(
                stats,
                &json!({"status":"calculated","attack":123,"hp":12}),
                true
            ),
            json!({"attack":88,"hp":12})
        );
    }
}
