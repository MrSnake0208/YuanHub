use super::*;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use yuanhub_application::diagnostics::Unique;
const TARGETS: [(&str, &str, &str); 8] = [
    ("活动", "活动/周年", "LARGE_EVENT"),
    ("活动", "地宫/鸢会", "UNDERGROUND"),
    ("活动", "签到/查岗", "SIGN_IN"),
    ("常驻", "当季星图", "SEASONAL_STAR_CHART"),
    ("常驻", "白鹄", "WHITE_PIGEON"),
    ("常驻", "密探特训", "AGENT_TRAINING"),
    ("常驻", "历练/洞窟", "TRIAL_CAVE"),
    ("其他", "其他", "OTHER"),
];
fn label(a: &str, b: &str) -> Value {
    json!({"level1":a,"level2":b})
}
fn classification(v: &Value) -> Value {
    let sub = match (s(&v["category"]), s(&v["subtype"])) {
        ("LOGIN", "" | "SIGN_IN") => "SIGN_IN",
        ("ACTIVITY", "FURNITURE_TRIAL" | "MYSTERIOUS_CAVE") => "TRIAL_CAVE",
        ("ACTIVITY", "FURNITURE") if v["subtype_detail"] == "MYSTERIOUS_CAVE" => "TRIAL_CAVE",
        ("ACTIVITY", k) if k != "OTHER" => k,
        ("OTHER", "OTHER") => "OTHER",
        _ => return Value::Null,
    };
    TARGETS
        .iter()
        .find(|x| x.2 == sub)
        .map_or(Value::Null, |x| label(x.0, x.1))
}
fn target(x: &Value) -> Option<(&'static str, &'static str, &'static str)> {
    let pair = match (s(&x["level1"]), s(&x["level2"])) {
        ("常驻", "白鸽") => ("常驻", "白鹄"),
        ("活动", "大型/周年") => ("活动", "活动/周年"),
        ("活动", "地宫") => ("活动", "地宫/鸢会"),
        ("活动", "签到/楼主查岗") => ("活动", "签到/查岗"),
        ("家具", "历练" | "神秘洞窟") => ("常驻", "历练/洞窟"),
        p => p,
    };
    TARGETS.into_iter().find(|t| (t.0, t.1) == pair)
}
fn hash(v: &Value) -> String {
    hex::encode(Sha256::digest(tree_bytes(v)))
}
// Jackson serializes the DTOs in declaration order, including nulls. The
// digest covers that representation, not the input object or the BSON order.
fn event_fields(row: &Value, stored: bool) -> Value {
    let mut v = if stored {
        fields(row, "id game title category start_date end_date start_time end_time time_zone description source_url source_note enabled created_by created_at updated_by updated_at version subtype subtype_detail")
    } else {
        fields(row, "game title category start_date end_date start_time end_time time_zone description source_url source_note enabled expected_version subtype subtype_detail")
    };
    if row.get("time_zone").is_none() {
        v["time_zone"] = json!("Asia/Shanghai");
    }
    if row.get("enabled").is_none() {
        v["enabled"] = json!(true);
    }
    v
}
fn key(x: &Value) -> String {
    format!(
        "evt_import_{}",
        hash(&json!([
            x["game"],
            x["category"],
            s(&x["title"]).trim(),
            x["start_date"],
            x["end_date"].as_str().unwrap_or("null"),
            x["start_time"],
            x["end_time"],
            x["time_zone"]
        ]))
    )
}
fn same(a: &Value, b: &Value) -> bool {
    let k = "subtype subtype_detail description source_url source_note enabled";
    fields(a, k) == fields(b, k)
}
fn classify(n: &Value, x: &Value, seen: &mut HashSet<String>) -> Result<(&'static str, Value)> {
    only(n, "id expected_version original classification")?;
    let id = s(&n["id"]);
    if id.trim().is_empty()
        || !seen.insert(id.into())
        || id.starts_with("level:")
        || id.starts_with("recruitment:")
        || x.is_null()
        || x["category"] == "RECRUITMENT"
    {
        return Err(invalid("活动不存在、重复或是只读卡池，不能更新"));
    }
    let ver = n["expected_version"]
        .as_i64()
        .filter(|v| (0..i64::MAX).contains(v))
        .ok_or_else(|| invalid("expected_version须为非负整数"))?;
    let t = n
        .get("classification")
        .ok_or_else(|| invalid("缺少classification，保留null表示不更新"))?;
    if t.is_null() {
        return Ok(("SKIPPED", Value::Null));
    }
    only(t, "level1 level2")?;
    if let Some((a, b, _)) = target(t) {
        let after = label(a, b);
        return Ok((
            if classification(x) == after {
                "UNCHANGED"
            } else if x["version"].as_i64().unwrap_or(0) != ver {
                "CONFLICT"
            } else {
                "READY"
            },
            after,
        ));
    }
    let legacy = match (s(&x["category"]), s(&x["subtype"])) {
        ("ACTIVITY", "FIRST_MEETING_ROULETTE") => label("活动", "初见日/转盘"),
        ("MAINTENANCE", "") | ("MAINTENANCE" | "OTHER", "MAINTENANCE") => label("其他", "维护"),
        ("SHOP", "" | "ACTIVITY_SHOP" | "RECRUITMENT_SHOP") => label("其他", "商店"),
        ("OTHER", "STAR_POOL") => label("其他", "星池"),
        _ => Value::Null,
    };
    if t == &legacy && x["subtype_detail"].is_null() {
        return Ok(("UNCHANGED", legacy));
    }
    Err(invalid("分类组合不合法或旧分类已停用"))
}
impl Catalogs {
    pub(super) async fn exchange(&self, c: Command) -> Result<Value> {
        if c.op == ExportEvents {
            let mut items = vec![];
            let mut refs = vec![];
            for x in self.events(None).await? {
                if x["read_only"] == true {
                    refs.push(x)
                } else {
                    items.push(json!({"id":x["item"]["id"],"expected_version":x["version"].as_i64().unwrap_or(0),"original":x,"classification":classification(&x["item"])}))
                }
            }
            let out = json!({"document_type":"activity-calendar-classification","schema_version":1,"exported_at":timestamp(),"classification_options":{"活动":["活动/周年","地宫/鸢会","签到/查岗"],"常驻":["当季星图","白鹄","密探特训","历练/洞窟"],"卡池":["限定","复刻","照影","自选"],"其他":["其他"]},"items":items,"reference_items":refs});
            if items.len() + refs.len() > 10000 || tree_bytes(&out).len() > 20971520 {
                return Err(invalid(
                    "全量资料超过10000条或20 MiB，未导出；请先联系维护者调整容量",
                ));
            }
            return Ok(out);
        }
        let class = matches!(c.op, ClassPreview | ClassCommit);
        let commit = matches!(c.op, ClassCommit | EventCommit);
        only(&c.body, "json preview_token")?;
        let text = c.body["json"]
            .as_str()
            .filter(|x| x.len() <= if class { 20971520 } else { 1048576 })
            .ok_or_else(|| invalid("JSON原文格式错误或过大"))?;
        let root = serde_json::from_str::<Unique>(text)
            .map_err(|_| invalid("JSON格式错误，请检查重复字段、括号和引号"))?
            .0;
        let refs = array(&root["reference_items"]).len();
        if class {
            only(
                &root,
                "document_type schema_version exported_at classification_options items reference_items",
            )?;
            if root["document_type"] != "activity-calendar-classification"
                || !root["reference_items"].is_array()
            {
                return Err(invalid("分类文件不正确"));
            }
        } else if root.is_object() {
            only(&root, "schema_version items")?
        }
        let nodes = if !class && root.is_array() {
            &root
        } else {
            if root["schema_version"].as_i64() != Some(1) {
                return Err(invalid("只支持 schema_version=1"));
            }
            &root["items"]
        };
        let nodes = nodes
            .as_array()
            .filter(|a| {
                if class {
                    a.len() + refs <= 10000
                } else {
                    (1..=200).contains(&a.len())
                }
            })
            .ok_or_else(|| invalid("活动数组条数不正确"))?;
        let mut existing = self.list(EVENTS, doc! {}, doc! {"_id":1}).await?;
        for x in &mut existing {
            for k in ["start_date", "end_date"] {
                x[k] = local_day(&x[k])?
            }
        }
        let mut touched = HashSet::new();
        let mut seen = HashSet::new();
        let mut previous = HashMap::<String, Value>::new();
        let mut rows = vec![];
        let by_id: HashMap<_, _> = existing.iter().map(|x| (s(&x["id"]), x)).collect();
        for (index, n) in nodes.iter().enumerate() {
            if class {
                let id = s(&n["id"]);
                touched.insert(id.to_string());
                let x = by_id.get(id).copied().unwrap_or(&Value::Null);
                let mut r = json!({"row":index+1,"id":id,"title":x["title"].as_str().unwrap_or(id),"before":classification(x)});
                match classify(n, x, &mut seen) {
                    Ok((status, after)) => {
                        r["status"] = json!(status);
                        r["after"] = after;
                        if status == "CONFLICT" {
                            r["issue"] = json!("导出后活动已修改，请重新导出核对")
                        }
                    }
                    Err(e) => {
                        r["status"] = json!("INVALID");
                        r["issue"] = e.1["message"].clone()
                    }
                }
                rows.push(fields(&r, "row id title status before after issue"));
                continue;
            }
            let mut r = json!({"row":index+1,"status":"INVALID","title":s(&n["title"]),"game":s(&n["game"]),"issues":[]});
            match if n.get("expected_version").is_some() {
                Err(invalid("导入不接受服务器字段 expected_version"))
            } else {
                event_body(n)
            } {
                Err(e) => r["issues"] = json!([{"field":"items","message":e.1["message"]}]),
                Ok(data) => {
                    let id = key(&data);
                    touched.insert(id.clone());
                    r["title"] = data["title"].clone();
                    r["data"] = event_fields(&data, false);
                    if let Some(prev) = previous.get(&id) {
                        r["status"] = json!(if same(prev, &data) {
                            "DUPLICATE"
                        } else {
                            "CONFLICT"
                        });
                        r["issues"] = json!([{"field":"items","message":"文件内活动重复或冲突"}])
                    } else {
                        let matched: Vec<_> = existing
                            .iter()
                            .filter(|x| x["category"] != "RECRUITMENT" && key(x) == id)
                            .collect();
                        if let Some(x) = matched.first() {
                            r["status"] = json!("EXISTS");
                            r["event_id"] = x["id"].clone();
                            for k in [
                                "subtype",
                                "subtype_detail",
                                "description",
                                "source_url",
                                "source_note",
                                "enabled",
                            ] {
                                if matched.iter().any(|x| x[k] != data[k]) {
                                    r["issues"].as_array_mut().ok_or_else(storage)?.push(json!({"field":k,"message":format!("已存在活动的 {k} 不一致；保留数据库内容，跳过导入")}))
                                }
                            }
                        } else if by_id.contains_key(id.as_str()) {
                            r["status"] = json!("CONFLICT")
                        } else {
                            r["status"] = json!("READY")
                        }
                        previous.insert(id, data);
                    }
                }
            }
            rows.push(fields(&r, "row status title game data issues event_id"))
        }
        let snapshot: Vec<_> = existing
            .iter()
            .filter(|x| touched.contains(s(&x["id"])) || !class && touched.contains(&key(x)))
            .map(|x| event_fields(x, true))
            .collect();
        let token = hash(&json!([text, rows, snapshot]));
        if commit {
            if rows
                .iter()
                .any(|r| r["status"] == "INVALID" || !class && r["status"] == "CONFLICT")
            {
                return Err(invalid("整批未写入，请修正无效条目"));
            }
            if c.body["preview_token"] != token || rows.iter().any(|x| x["status"] == "CONFLICT") {
                return Err(if class {
                    stale()
                } else {
                    err(
                        409,
                        "calendar_import_preview_expired",
                        "JSON或活动目录已变化，整批未写入，请重新预览",
                    )
                });
            }
            if class {
                let mut tx = self.begin().await?;
                for r in rows.iter_mut().filter(|x| x["status"] == "READY") {
                    let (_, _, sub) = target(&r["after"]).ok_or_else(storage)?;
                    let id = s(&r["id"]);
                    let ver = by_id[id]["version"].as_i64();
                    let changes = doc! {"category":if sub=="OTHER"{"OTHER"}else{"ACTIVITY"},
                    "subtype":sub,"subtypeDetail":null,"updatedBy":&c.actor,"updatedAt":DateTime::now(),
                    "version":ver.unwrap_or(0).checked_add(1).ok_or_else(stale)?};
                    if self
                        .rows(EVENTS)
                        .update_one(doc! {"_id":id,"version":ver}, doc! {"$set":changes})
                        .session(&mut tx)
                        .await
                        .map_err(mongo)?
                        .matched_count
                        != 1
                    {
                        return Err(stale());
                    }
                    r["status"] = json!("UPDATED")
                }
                tx.commit_transaction().await.map_err(mongo)?
            } else {
                for r in rows.iter_mut().filter(|r| r["status"] == "READY") {
                    let id = key(&r["data"]);
                    let v = create_event(r["data"].clone(), &id, &c.actor, &Value::Null)?;
                    let status = match self.save(EVENTS, "ActivityCalendarEvent", &v, None).await {
                        Ok(()) => "CREATED",
                        Err(e)
                            if e.1["code"] == "duplicate"
                                && self
                                    .one(EVENTS, doc! {"_id":&id})
                                    .await
                                    .ok()
                                    .flatten()
                                    .is_some_and(|x| key(&x) == id && same(&x, &v)) =>
                        {
                            "EXISTS"
                        }
                        Err(_) => "FAILED",
                    };
                    r["status"] = json!(status);
                    if status != "FAILED" {
                        r["event_id"] = json!(id)
                    } else {
                        r["issues"] = json!([{"field":"items","message":"写入未确认，请重新预览原JSON后安全重试"}])
                    }
                }
            }
        }
        let count = |k: &str| rows.iter().filter(|r| r["status"] == k).count();
        let mut out = json!({"total":rows.len(),"ready":count("READY"),"invalid":count("INVALID"),"conflicts":count("CONFLICT"),"rows":rows});
        out["preview_token"] = if class || !commit { json!(token) } else { Value::Null };
        if class {
            out["reference_count"] = json!(refs);
            out["unchanged"] = json!(count("UNCHANGED"));
            out["updated"] = json!(count("UPDATED"));
            out["skipped"] = json!(count("SKIPPED"))
        } else {
            out["existing"] = json!(count("EXISTS"));
            out["duplicates"] = json!(count("DUPLICATE"));
            out["created"] = json!(count("CREATED"));
            out["failed"] = json!(count("FAILED"));
            out["public_count"] = json!(
                rows.iter()
                    .filter(|r| matches!(s(&r["status"]), "CREATED" | "READY")
                        && r["data"]["enabled"] == true)
                    .count()
            )
        }
        Ok(out)
    }
}
