use super::*;
mod scan;
use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

fn battles() -> Result<Vec<Value>> {
    let v: Value = serde_json::from_str(include_str!(
        "../../../../backend/src/main/resources/bond/battle-bonds.json"
    ))
    .map_err(|_| storage())?;
    let mut rows = array(&v["entries"]).to_vec();
    let mut ids = HashSet::new();
    let mut keys = HashSet::new();
    for r in &mut rows {
        if !ids.insert(r["bond_id"].clone()) || !keys.insert(r["upstream_key"].clone()) {
            return Err(storage());
        }
        if r.get("games").is_none() {
            r["games"] = json!(["代号鸢", "如鸢"])
        }
    }
    Ok(rows)
}
fn conflict(bond: bool) -> Error {
    err(
        409,
        if bond {
            "bond_conflict"
        } else {
            "achievement_conflict"
        },
        "档案或目录已变化，请重新读取或预览",
    )
}
fn rev(v: &Value) -> Result<i64> {
    match v.get("version") {
        None | Some(Value::Null) => Ok(0),
        Some(n) => n
            .as_i64()
            .filter(|n| *n >= 0)
            .and_then(|n| n.checked_add(1))
            .ok_or_else(storage),
    }
}
fn record_map(v: &Value, k: &str) -> IndexMap<String, Value> {
    array(v)
        .iter()
        .map(|x| (s(&x[k]).to_owned(), x.clone()))
        .collect()
}
fn stamp() -> Value {
    json!(chrono::DateTime::from_timestamp_millis(
        Utc::now().timestamp_millis()
    ))
}
fn patch(
    row: &Value,
    old: Option<&Value>,
    entry: &Value,
    import: bool,
    revision: i64,
) -> Result<(String, Value)> {
    let keys = "achievement_id status favorite note progress completed_on";
    only(
        row,
        &if import {
            format!(
                "{keys} updated_at revision source state_source state_updated_at progress_source progress_updated_at"
            )
        } else {
            keys.into()
        },
    )?;
    let id = s(&row["achievement_id"]);
    if !valid_id(id, 100)
        || !keys
            .split_whitespace()
            .skip(1)
            .any(|k| row.get(k).is_some())
    {
        return Err(invalid("achievement_id 无效或未提供个人记录字段"));
    }
    let mut r = old.cloned().unwrap_or_else(
        || json!({"achievement_id":id,"status":"pending","favorite":false,"note":""}),
    );
    let old = r.clone();
    for k in ["status", "favorite", "note", "progress", "completed_on"] {
        if let Some(v) = row.get(k) {
            if import && k == "note" && v == "" {
                continue;
            }
            r[k] = v.clone()
        }
    }
    if !matches!(
        s(&r["status"]),
        "pending" | "incomplete" | "completed" | "abandoned"
    ) || !r["favorite"].is_boolean()
        || !r["note"].is_string()
        || len(s(&r["note"])) > 500
    {
        return Err(invalid("状态、收藏或备注不正确"));
    }
    if !row["progress"].is_null() {
        let p = row["progress"]
            .as_f64()
            .filter(|n| (0.0..=9007199254740991.0).contains(n) && n.fract() == 0.)
            .ok_or_else(|| invalid("进度必须是非负安全整数；旧小数备份请先核对，不能自动截断"))?;
        if !entry.is_null() && entry["target"].is_null() {
            return Err(invalid("此成就不支持该数值口径"));
        }
        r["progress"] = json!(p)
    }
    if r["status"] != "completed" && row.get("completed_on").is_none() {
        r["completed_on"] = Value::Null
    }
    if !r["completed_on"].is_null() {
        date(s(&r["completed_on"]))?;
        if r["status"] != "completed" {
            return Err(invalid("只有已完成状态可以填写实际完成日期"));
        }
    }
    if fields(&r, keys) == fields(&old, keys) {
        return Ok(("same".into(), old));
    }
    let substantive = old["status"] != "pending"
        || old["favorite"] == true
        || old["note"] != ""
        || !old["progress"].is_null()
        || !old["completed_on"].is_null();
    let now = stamp();
    let src = if import { "import" } else { "manual" };
    for (prefix, changed) in [
        (
            "state_",
            old["status"] != r["status"] || old["completed_on"] != r["completed_on"],
        ),
        ("progress_", old["progress"] != r["progress"]),
        ("", true),
    ] {
        if changed {
            r[format!("{prefix}source")] = json!(src);
            r[format!("{prefix}updated_at")] = now.clone()
        }
    }
    r["revision"] = json!(revision);
    Ok((
        if substantive { "conflict" } else { "add" }.into(),
        compact(r),
    ))
}
fn stats(items: &[Value], kind: Option<&str>, bond: bool) -> Value {
    let mut v = json!({});
    for k in [
        "add",
        "same",
        "conflict",
        "unknown",
        "mismatched",
        "invalid",
    ] {
        if bond || k != "mismatched" {
            v[k] = json!(
                items
                    .iter()
                    .filter(|i| i["outcome"] == k && kind.is_none_or(|t| i["kind"] == t))
                    .count()
            )
        }
    }
    v
}
fn source_rows(b: &Value, g: &str) -> Result<Vec<(String, Value, bool)>> {
    let name = b["source_account"]
        .as_str()
        .ok_or_else(|| invalid("请选择一个来源账号"))?;
    let src = b["document"][name]
        .as_object()
        .ok_or_else(|| invalid("来源账号不存在"))?;
    let mut hints = vec![];
    for (prefix, game) in [
        ("ry::", "如鸢"),
        ("如鸢 - ", "如鸢"),
        ("如鸢-", "如鸢"),
        ("dyy::", "代号鸢"),
        ("代号鸢 - ", "代号鸢"),
        ("代号鸢-", "代号鸢"),
    ] {
        if name.starts_with(prefix) {
            hints.push(game)
        }
    }
    if let Some(x) = src.get("__server__") {
        hints.push(match s(x) {
            "ry" => "如鸢",
            "dyy" => "代号鸢",
            _ => return Err(invalid("旧账号服别字段非法")),
        })
    }
    if let Some(x) = b["source_game"].as_str() {
        hints.push(x)
    }
    if hints.is_empty() || hints.iter().any(|x| *x != g) {
        return Err(invalid("来源游戏与目标账号不匹配"));
    }
    let mut rows: Vec<_> = src
        .iter()
        .filter(|(k, _)| {
            !matches!(
                k.as_str(),
                "__missing__"
                    | "__server__"
                    | "__server_overrides__"
                    | "yuan_server_overrides"
                    | "__battle__"
            )
        })
        .map(|(k, x)| (k.clone(), x.clone(), false))
        .collect();
    if rows.len() > 5000 {
        return Err(invalid("单个来源账号最多5000条记录"));
    }
    if let Some(battle) = src.get("__battle__") {
        let m = battle
            .as_object()
            .filter(|m| m.len() <= 5000)
            .ok_or_else(|| invalid("__battle__ 必须是最多5000条记录的对象"))?;
        rows.extend(m.iter().map(|(k, x)| (k.clone(), x.clone(), true)))
    }
    Ok(rows)
}
pub(super) fn legacy_label(k: &str) -> Option<&'static str> {
    Some(match k {
        "arson" => "纵火",
        "rumor" => "传谣",
        "poison" => "下毒",
        "undercover" => "卧底",
        "gather" => "搜集",
        "extinguish" => "灭火",
        "purify" => "净水",
        "rescue" => "营救",
        "sunny" => "晴天",
        "rain" => "雨天",
        "fog" => "大雾",
        "wind" => "狂风",
        "light_snow" => "小雪",
        "heavy_snow" => "大雪",
        "hurricane" => "飓风",
        "thunder" => "雷鸣",
        _ => return None,
    })
}
impl Catalogs {
    pub(super) async fn operators(&self, tx: &mut ClientSession) -> Result<Vec<Value>> {
        let mut rows = self
            .rows("operator_catalog")
            .find(doc! {})
            .projection(doc! {"_id":0,"operatorId":1,"name":1,"games":1})
            .sort(doc! {"operatorId":1})
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        let mut out = vec![];
        while let Some(row) = rows.next(&mut *tx).await {
            let op = read(row.map_err(mongo)?)?;
            if !op["operator_id"].is_string() || !op["games"].is_array() {
                return Err(storage());
            }
            out.push(op)
        }
        Ok(out)
    }
    pub(super) async fn player(&self, g: &str, bond: bool) -> Result<Value> {
        validate_game(g)?;
        let mut tx = self.begin().await?;
        self.publication(g, bond, true, &mut tx).await
    }
    pub(super) async fn publication(
        &self,
        g: &str,
        bond: bool,
        filter_operators: bool,
        tx: &mut ClientSession,
    ) -> Result<Value> {
        let ops = if filter_operators {
            self.operators(tx).await?
        } else {
            vec![]
        };
        let supported: HashSet<_> = ops
            .iter()
            .filter(|x| array(&x["games"]).contains(&json!(g)))
            .map(|x| s(&x["operator_id"]))
            .collect();
        let visible =
            |ids: &Value| !filter_operators || array(ids).iter().all(|x| supported.contains(s(x)));
        let mut a = self.published_row(g, false, tx).await?;
        let mut issues = vec![];
        let mut legacy = json!({});
        let ver = a["published"]["version"].clone();
        let p = &mut a["published"];
        let content = &mut p["content"];
        let mut entries = vec![];
        for mut e in array(&content["entries"]).to_vec() {
            if !visible(&e["operator_ids"])
                || array(&content["retired_ids"]).contains(&e["achievement_id"])
            {
                continue;
            }
            if let Some((id, t)) = normalize_entry(&mut e, "published", &mut issues) {
                legacy[id] = json!(t)
            }
            entries.push(manage::entry_response(&e))
        }
        if bond {
            let mut pubn = fields(
                &self.published_row(g, true, tx).await?["published"],
                "catalog_version game entries published_at",
            );
            let mut targets: Vec<_> = entries
                .iter()
                .filter(|e| e["linked_metric"] == "yuan_bond_variants")
                .filter_map(|e| e["target"].as_i64())
                .collect();
            targets.sort();
            targets.dedup();
            pubn["achievement_targets"] = json!(targets);
            pubn["published_by"] = Value::Null;
            pubn["entries"] = json!(
                array(&pubn["entries"])
                    .iter()
                    .filter(|e| visible(&e["members"]))
                    .collect::<Vec<_>>()
            );
            pubn["battle"] = json!(
                battles()?
                    .into_iter()
                    .filter(|x| array(&x["games"]).contains(&json!(g)))
                    .map(|x| fields(&x, "bond_id members type upstream_key display_name games"))
                    .collect::<Vec<_>>()
            );
            return Ok(pubn);
        }
        let mut cats = array(&content["categories"]).to_vec();
        cats.sort_by_key(|x| x["sort"].as_i64().unwrap_or(0));
        entries.sort_by_key(|x| {
            (
                cats.iter()
                    .find(|k| k["category_id"] == x["category_id"])
                    .map_or(i64::MAX, |c| c["sort"].as_i64().unwrap_or(0)),
                x["sort"].as_i64(),
                s(&x["achievement_id"]).to_owned(),
            )
        });
        let cats: Vec<_> = cats
            .iter()
            .filter(|x| x["enabled"] != false)
            .map(|x| fields(x, "category_id name"))
            .collect();
        let reward = |k: &Value| {
            array(&content["reward_items"])
                .iter()
                .find(|x| x["item_key"] == *k && array(&x["games"]).contains(&json!(g)))
                .map(|x| x["name"].clone())
        };
        let tracks: Vec<_> = array(&content["point_tracks"])
            .iter()
            .filter(|x| cats.iter().any(|c| c["category_id"] == x["category_id"]))
            .filter_map(|x| {
                let mut t = x.clone();
                t["item_name"] = reward(&x["item_key"])?;
                Some(t)
            })
            .collect();
        let filters: Vec<_> = array(&content["reward_filter_keys"])
            .iter()
            .filter_map(reward)
            .collect();
        Ok(
            json!({"catalog_version":ver,"game":g,"data_status":content["data_status"],"coverage":content["coverage"],"categories":cats,"entries":entries,"legacy_rewards":legacy,"point_tracks":tracks,"reward_filters":filters}),
        )
    }
    async fn legacy_keys(
        &self,
        data: &Value,
        tx: &mut ClientSession,
    ) -> Result<HashMap<String, Vec<String>>> {
        let ops = self.operators(tx).await?;
        let mut keys: HashMap<String, Vec<String>> = HashMap::new();
        for e in array(&data["entries"]) {
            let mut names = vec![];
            for id in array(&e["members"]) {
                names.push(
                    ops.iter()
                        .find(|x| x["operator_id"] == *id)
                        .and_then(|x| x["name"].as_str())
                        .ok_or_else(|| conflict(true))?,
                )
            }
            names.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            let key = format!(
                "{}_{}_{}",
                names.join("_"),
                legacy_label(s(&e["action"])).ok_or_else(storage)?,
                legacy_label(s(&e["weather"])).ok_or_else(storage)?
            );
            keys.entry(key).or_default().push(s(&e["bond_id"]).into());
        }
        Ok(keys)
    }
    pub(super) async fn archives(&self, mut c: Command) -> Result<Value> {
        let bond = matches!(
            c.op,
            BondCatalog
                | BondArchive
                | BondExport
                | BondRecord
                | BondBatch
                | BattleRecord
                | BattleBatch
                | BondPreview
                | BondConfirm
        );
        if matches!(c.op, BondCatalog | AchievementCatalog) {
            return self.player(c.param("game").unwrap_or_default(), bond).await;
        }
        let import = matches!(
            c.op,
            BondPreview | BondConfirm | AchievementPreview | AchievementConfirm
        );
        let preview = matches!(c.op, BondPreview | AchievementPreview);
        let export = matches!(c.op, BondExport | AchievementExport);
        let reading = matches!(c.op, BondArchive | AchievementArchive) || export;
        let a = if reading {
            c.param("account_id")
        } else {
            c.body["account_id"].as_str()
        }
        .ok_or_else(|| invalid("account_id 必填"))?
        .to_owned();
        if bond && !reading && (a.trim().is_empty() || len(&a) > 200) {
            return Err(invalid("account_id 必须是非空文本，最多200字"));
        }
        let mut tx = self.begin().await?;
        let owner = owner_filter(&c.actor, &a);
        let account = self
            .in_tx("sub_accounts", owner.clone(), &mut tx)
            .await?
            .ok_or_else(|| err(404, "account_not_found", "游戏账号不存在"))?;
        let g = match &account["game"] {
            Value::Null => "代号鸢",
            Value::String(g) => g.as_str(),
            _ => return Err(storage()),
        };
        validate_game(g)?;
        let table = if bond { BOND } else { ACH };
        let mut current = self.archive_row(table, &owner, g, &mut tx).await?;
        let revision = rev(&current)?;
        let data = self.publication(g, bond, true, &mut tx).await?;
        let version = s(&data["catalog_version"]);
        let mut backup = json!({"format":if bond{"yuanhub-bonds"}else{"yuanhub-achievement"},"schema_version":1,"game":g,"catalog_version":version,"exported_at":timestamp(),"source_account":{"name":account["name"]}});
        if !reading {
            let b = &mut c.body;
            let key = if bond { "bond_id" } else { "achievement_id" };
            let mut rows = vec![];
            let mut legacy = false;
            if import {
                let mut allowed = "account_id document strategy".to_string();
                if bond {
                    allowed.push_str(" source_account source_game")
                }
                if !bond || !preview {
                    allowed.push_str(" skip_unknown")
                }
                if !preview {
                    allowed.push_str(" expected_revision catalog_version preview_token")
                }
                only(b, &allowed)?;
                if !bond && b.get("strategy").is_none() {
                    b["strategy"] = json!("keep_current")
                }
                if b["strategy"] != "use_file"
                    && b["strategy"] != if bond { "merge" } else { "keep_current" }
                    || b.get("skip_unknown").is_some_and(|x| !x.is_boolean())
                {
                    return Err(invalid("导入策略无效"));
                }
                for k in ["source_game", "source_account"] {
                    if !b[k].is_null()
                        && (!b[k].is_string() || s(&b[k]).trim().is_empty() || len(s(&b[k])) > 200)
                    {
                        return Err(invalid("来源信息无效"));
                    }
                }
                let doc = &b["document"];
                legacy = bond && doc.get("format").is_none();
                let size = c.file.ok_or_else(storage)?.size;
                if size
                    > if legacy {
                        8388608
                    } else if bond {
                        2097152
                    } else {
                        16777216
                    }
                {
                    return Err(invalid("文件超过大小限制"));
                }
                if legacy {
                    if b["strategy"] != "merge" {
                        return Err(invalid("旧助手只支持合并已记录项"));
                    }
                    rows = source_rows(b, g)?
                } else {
                    only(
                        doc,
                        if bond {
                            "format schema_version game catalog_version exported_at source_account records battle_records"
                        } else {
                            "format schema_version game catalog_version exported_at source_account records"
                        },
                    )?;
                    if doc["format"] != backup["format"]
                        || doc["game"] != g
                        || doc["schema_version"].as_i64() != Some(1)
                        || !bond && !doc["catalog_version"].is_string()
                    {
                        return Err(invalid("不支持的备份格式或游戏"));
                    }
                    for k in ["records", "battle_records"] {
                        if k == "battle_records" && doc.get(k).is_none() {
                            continue;
                        }
                        for r in doc[k]
                            .as_array()
                            .filter(|x| x.len() <= 5000)
                            .ok_or_else(|| invalid("文件记录须为最多5000条的数组"))?
                        {
                            let id = s(&r[key]);
                            if bond && (id.trim().is_empty() || len(id) > 200) {
                                return Err(invalid("bond_id 不正确"));
                            }
                            rows.push((id.to_owned(), r.clone(), k == "battle_records"))
                        }
                    }
                }
            } else {
                let battle = matches!(c.op, BattleBatch | BattleRecord);
                if c.id.is_empty() {
                    only(
                        b,
                        if bond {
                            "account_id expected_revision catalog_version records"
                        } else {
                            "account_id expected_revision records"
                        },
                    )?;
                    for r in b["records"]
                        .as_array()
                        .filter(|x| !x.is_empty() && x.len() <= if bond { 50 } else { 5000 })
                        .ok_or_else(|| invalid("批量条数不正确"))?
                    {
                        if bond && (s(&r[key]).trim().is_empty() || len(s(&r[key])) > 200) {
                            return Err(invalid("bond_id 不正确"));
                        }
                        rows.push((s(&r[key]).to_owned(), r.clone(), battle))
                    }
                } else {
                    only(
                        b,
                        if bond {
                            "account_id expected_revision catalog_version triggered"
                        } else {
                            "account_id expected_revision status favorite note progress completed_on"
                        },
                    )?;
                    let mut r = b.clone();
                    for k in ["account_id", "expected_revision", "catalog_version"] {
                        r.as_object_mut().ok_or_else(storage)?.shift_remove(k);
                    }
                    r[key] = json!(c.id);
                    rows.push((c.id, r, battle))
                }
            }
            let binding = Binding::new(&c.actor, b, g, revision, version, c.file);
            if !preview {
                if b["expected_revision"].as_i64().is_none_or(|n| n < 0)
                    || (bond || import) && !b["catalog_version"].is_string()
                    || import && !b["preview_token"].is_string()
                {
                    return Err(invalid("请提供合法版本和预览标识"));
                }
                if b["expected_revision"].as_i64() != Some(revision)
                    || (bond || import) && b["catalog_version"] != version
                {
                    return Err(match (bond, b["expected_revision"].as_i64() == Some(revision)) {
                        (true, true) => err(409, "bond_conflict", "目录已变化，请重新读取或预览"),
                        (true, false) => err(409, "bond_conflict", "档案已由其他设备修改，请重新读取或预览"),
                        (false, true) => err(409, "achievement_conflict", "目录已变化，请重新预览"),
                        (false, false) => err(409, "achievement_conflict", "档案已由其它设备修改，请读取最新内容后重试"),
                    });
                }
                if import && !binding.matches(bond, s(&b["preview_token"])) {
                    return Err(err(
                        409,
                        if bond {
                            "bond_conflict"
                        } else {
                            "achievement_preview_changed"
                        },
                        if bond {
                            "预览已过期或文件、来源、账号、策略已变化，请重新预览"
                        } else {
                            "预览过期或账号、文件、策略已变化，请重新预览"
                        },
                    ));
                }
            }
            let foreign = if import && rows.iter().any(|r| !r.2) {
                self.publication(
                    if g == "如鸢" { "代号鸢" } else { "如鸢" },
                    bond,
                    true,
                    &mut tx,
                )
                .await?
            } else {
                Value::Null
            };
            let keys = if legacy && rows.iter().any(|r| !r.2) {
                self.legacy_keys(&data, &mut tx).await?
            } else {
                HashMap::new()
            };
            let all = battles()?;
            let mut seen = HashSet::new();
            let mut records = record_map(&current["records"], key);
            let mut battle_records = record_map(&current["battle_records"], key);
            let mut items = vec![];
            let mut affected = 0;
            let now = stamp();
            for (index, (raw, r, battle)) in rows.into_iter().enumerate() {
                let id = if !legacy {
                    Some(raw.clone())
                } else if battle {
                    all.iter()
                        .find(|e| e["upstream_key"] == raw)
                        .map(|e| s(&e[key]).to_owned())
                } else {
                    keys.get(&raw).and_then(|ids| ids.first().cloned())
                };
                let mut item = if bond {
                    json!({"key":raw,"bond_id":id,"kind":if battle{"battle"}else{"yuan"}})
                } else {
                    json!({"index":index,"achievement_id":id})
                };
                let outcome = (|| -> Result<&str> {
                    let mut triggered = false;
                    if bond {
                        if !legacy {
                            only(
                                &r,
                                if import {
                                    "bond_id triggered source updated_at"
                                } else {
                                    "bond_id triggered"
                                },
                            )?
                        }
                        triggered = if legacy { &r } else { &r["triggered"] }
                            .as_bool()
                            .ok_or_else(|| invalid("triggered 必须是布尔值"))?;
                        if legacy && !battle && keys.get(&raw).is_some_and(|v| v.len() > 1) {
                            return Err(invalid("旧键匹配有歧义，请核对目录"));
                        }
                    }
                    let id = id.as_deref().unwrap_or_default();
                    let entry = array(&data[if battle { "battle" } else { "entries" }])
                        .iter()
                        .find(|e| e[key] == id);
                    let map = if battle {
                        &mut battle_records
                    } else {
                        &mut records
                    };
                    let old = map.get(id);
                    let next = if !bond {
                        Some(patch(
                            &r,
                            old,
                            entry.unwrap_or(&Value::Null),
                            import,
                            revision.checked_add(1).ok_or_else(storage)?,
                        )?)
                    } else {
                        None
                    };
                    if (!bond || entry.is_some()) && !seen.insert(id.to_owned()) {
                        return Err(invalid("重复条目"));
                    }
                    if !battle && array(&foreign["entries"]).iter().any(|e| e[key] == id) {
                        if !bond {
                            return Err(invalid("此 ID 属于另一游戏"));
                        }
                        item["message"] = json!("条目属于另一游戏");
                        return Ok("mismatched");
                    }
                    let Some(e) = entry else {
                        if !import {
                            return Err(invalid("当前游戏目录中不存在此条目"));
                        }
                        item["message"] = json!(if bond {
                            "未知、未开放或尚未授权收录；确认后可跳过"
                        } else {
                            "不在当前有效目录，确认后跳过；不会创建假条目"
                        });
                        return Ok("unknown");
                    };
                    if let Some((out, v)) = next {
                        let status = match out.as_str() {
                            "same" => "same",
                            "conflict" => "conflict",
                            _ => "add",
                        };
                        if status != "same"
                            && (!import || status == "add" || b["strategy"] == "use_file")
                        {
                            map.insert(id.into(), v);
                            affected += 1
                        }
                        return Ok(status);
                    }
                    if !battle && e["status"] != "active" {
                        if !import && triggered {
                            return Err(invalid("历史条目仅可保留或取消，不能手动新增触发"));
                        }
                        item["message"] =
                            json!(format!("历史{}记录；invalid不计数", s(&e["status"])))
                    }
                    if old.is_some_and(|x| x["triggered"] == triggered)
                        || import && b["strategy"] == "merge" && !triggered
                    {
                        return Ok("same");
                    }
                    let status = if old.is_none() { "add" } else { "conflict" };
                    map.insert(id.into(),json!({"bond_id":id,"triggered":triggered,"source":if import{"import"}else{"manual"},"updated_at":now}));
                    affected += 1;
                    Ok(status)
                })();
                match outcome {
                    Ok(k) => item["outcome"] = json!(k),
                    Err(e) if import => {
                        item["outcome"] = json!("invalid");
                        item["message"] = e.1["message"].clone();
                        if bond {
                            item["bond_id"] = Value::Null
                        }
                    }
                    Err(e) => return Err(e),
                }
                items.push(fields(&item, if bond {
                    "key bond_id outcome message kind"
                } else {
                    "index achievement_id outcome message"
                }))
            }
            let bad = items
                .iter()
                .any(|i| matches!(s(&i["outcome"]), "invalid" | "mismatched"));
            if preview {
                let mut v = json!({"account_id":a,"game":g,"expected_revision":revision,"catalog_version":version,"strategy":b["strategy"],"items":items,"stats":stats(&items,None,bond),"affected":if bad{0}else{affected},"preview_token":binding.issue(bond)});
                if bond {
                    v["yuan_stats"] = stats(&items, Some("yuan"), true);
                    v["battle_stats"] = stats(&items, Some("battle"), true)
                }
                return Ok(v);
            }
            if bad || items.iter().any(|i| i["outcome"] == "unknown") && b["skip_unknown"] != true {
                return Err(invalid("存在非法或未确认跳过的记录，未写入任何内容"));
            }
            current["records"] = json!(records.into_values().collect::<Vec<_>>());
            if bond {
                current["battle_records"] = json!(battle_records.into_values().collect::<Vec<_>>())
            }
            if affected > 0 || bond {
                backup["records"] = current["records"].clone();
                if bond {
                    backup["battle_records"] = current["battle_records"].clone()
                }
                if array(&current["records"]).len() > 5000
                    || tree_bytes(&backup).len() > if bond { 2097152 } else { 16777216 }
                    || tree_bytes(&current).len() > 15728640
                {
                    return Err(invalid("个人档案超过安全上限"));
                }
                self.fence(&owner, g, &mut tx).await?;
                if bond
                    && !array(&data["entries"]).is_empty()
                    && self
                        .rows("bond_catalogs")
                        .update_one(
                            doc! {"_id":g,"published.catalogVersion":version},
                            doc! {"$inc":{"writeFence":1}},
                        )
                        .session(&mut tx)
                        .await
                        .map_err(mongo)?
                        .matched_count
                        != 1
                {
                    return Err(conflict(true));
                }
                if affected > 0 {
                    current["version"] = json!(revision);
                    self.versioned(
                        table,
                        if bond {
                            "BondArchive"
                        } else {
                            "AchievementArchive"
                        },
                        &current,
                        owner.clone(),
                        &mut tx,
                    )
                    .await?
                }
            }
        }
        if !bond {
            // Null fields are part of the wire DTO but omitted from Mongo.
            for row in current["records"].as_array_mut().ok_or_else(storage)? {
                *row = fields(row, "achievement_id status favorite note progress completed_on updated_at revision source state_source state_updated_at progress_source progress_updated_at");
            }
        }
        let mut response =
            json!({"account_id":a,"game":g,"revision":rev(&current)?,"records":current["records"]});
        if bond {
            let summary = bond_summary(array(&data["entries"]), array(&current["records"]))?;
            let all = battles()?;
            let mut count = 0;
            for x in array(&current["battle_records"]) {
                if !all.iter().any(|e| e["bond_id"] == x["bond_id"]) {
                    return Err(conflict(true));
                }
                if x["triggered"] == true
                    && array(&data["battle"])
                        .iter()
                        .any(|e| e["bond_id"] == x["bond_id"])
                {
                    count += 1
                }
            }
            response["catalog_version"] = json!(version);
            response["summary"] = summary;
            response["battle_records"] = current["battle_records"].clone();
            response["battle_summary"] =
                json!({"triggered_count":count,"available_total":array(&data["battle"]).len()});
            backup["battle_records"] = current["battle_records"].clone()
        } else if !export {
            let bonds = self.archive_row(BOND, &owner, g, &mut tx).await?;
            let cat = self.publication(g, true, true, &mut tx).await?;
            let summary = bond_summary(array(&cat["entries"]), array(&bonds["records"]))?;
            let all = battles()?;
            if array(&bonds["battle_records"])
                .iter()
                .any(|x| !all.iter().any(|e| e["bond_id"] == x["bond_id"]))
            {
                return Err(conflict(true));
            }
            response["linked_metrics"] = json!([{"metric":"yuan_bond_variants","value":summary["triggered_count"],"source_revision":rev(&bonds)?,"source_catalog_version":cat["catalog_version"]}])
        }
        tx.commit_transaction().await.map_err(mongo)?;
        if export {
            backup["records"] = current["records"].clone();
            Ok(backup)
        } else {
            Ok(response)
        }
    }
    async fn archive_row(
        &self,
        t: &str,
        owner: &Document,
        g: &str,
        tx: &mut ClientSession,
    ) -> Result<Value> {
        let u = owner.get_str("userId").map_err(|_| storage())?;
        let a = owner.get_str("accountId").map_err(|_| storage())?;
        let mut v = match self.in_tx(t, owner.clone(), tx).await? {
            Some(row) => row,
            None => {
                let id = if t == BOND {
                    format!("bond_archive:{u}:{a}")
                } else {
                    format!("ach_{}", Uuid::new_v4())
                };
                json!({"id":id,"user_id":u,"account_id":a,"game":g,"records":[]})
            }
        };
        if v["game"] != g {
            return Err(conflict(t == BOND));
        }
        if t == BOND && v.get("battle_records").is_none() {
            v["battle_records"] = json!([])
        }
        if t == BOND && !v["battle_records"].is_array() {
            return Err(storage());
        }
        if let Some(rows) = v["records"].as_array_mut() {
            for r in rows {
                if !r.is_object() {
                    return Err(storage());
                }
                if t == ACH {
                    for (k, x) in [
                        ("status", json!("pending")),
                        ("favorite", json!(false)),
                        ("note", json!("")),
                    ] {
                        if r.get(k).is_none() {
                            r[k] = x
                        }
                    }
                }
                if !r["completed_on"].is_null() {
                    r["completed_on"] = local_day(&r["completed_on"])?
                }
            }
        } else {
            return Err(storage());
        }
        Ok(v)
    }
}
