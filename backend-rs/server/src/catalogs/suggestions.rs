use super::*;
const ORIGINAL: &str = "game title category start_date end_date start_time end_time description source_url subtype subtype_detail";
fn not_ready() -> Error {
    err(
        409,
        "achievement_catalog_not_ready",
        "目录尚未就绪，请联系维护者",
    )
}
fn note(b: &Value, k: &str, required: bool) -> Result<Value> {
    let text = s(&b[k]).trim();
    if !b[k].is_null() && !b[k].is_string() || len(text) > 1000 || required && text.is_empty() {
        return Err(invalid("审核说明或补充说明须不超过1000字，不采纳原因必填"));
    }
    Ok(if text.is_empty() {
        Value::Null
    } else {
        json!(text)
    })
}
fn candidate(v: &Value) -> Result<Value> {
    only(
        v,
        "game category_id name condition is_hidden rewards target linked_metric",
    )?;
    validate_game(s(&v["game"]))?;
    if s(&v["name"]).trim().is_empty() {
        return Err(invalid("成就名称必填"));
    }
    Ok(compact(v.clone()))
}
impl Catalogs {
    async fn suggestion_view(&self, mut v: Value, ach: bool) -> Result<Value> {
        if ach {
            let mut result = json!({"suggestion":v});
            if let Some(id) = v["achievement_id"].as_str()
                && let Some(row) = self
                    .one(
                        "achievement_catalogs",
                        doc! {"_id":s(&v["original"]["game"])},
                    )
                    .await?
            {
                let content = &row["published"]["content"];
                result["currently_published"] = json!(
                    !array(&content["retired_ids"]).contains(&json!(id))
                        && array(&content["entries"])
                            .iter()
                            .any(|e| e["achievement_id"] == id)
                )
            }
            return Ok(result);
        }
        v["original"] = fields(&v["original"], ORIGINAL);
        for k in ["start_date", "end_date"] {
            v["original"][k] = local_day(&v["original"][k])?
        }
        if !v["accepted_snapshot"].is_null() {
            v["accepted_snapshot"] = calendar::manual(&v["accepted_snapshot"])?["item"].clone()
        }
        if let Some(id) = v["event_id"].as_str()
            && let Some(current) = self.one(EVENTS, doc! {"_id":id}).await?
        {
            v["current_event"] = fields(&calendar::manual(&current)?, "item enabled")
        }
        Ok(fields(&v, "id submitter_id created_at original submission_note status version reviewed_by reviewed_at review_note event_id accepted_snapshot current_event"))
    }
    pub(super) async fn suggestions(&self, c: Command) -> Result<Value> {
        let ach = matches!(
            c.op,
            MyAchievements
                | SuggestAchievement
                | SuggestOptions
                | AchievementSuggestion
                | AchievementQueue
                | ReviewOptions
                | ReviewAchievement
                | AcceptAchievement
                | RejectAchievement
        );
        let t = if ach {
            "achievement_suggestions"
        } else {
            "activity_calendar_suggestions"
        };
        let conflict = || {
            err(
                409,
                if ach {
                    "achievement_suggestion_conflict"
                } else {
                    "activity_calendar_suggestion_conflict"
                },
                "建议状态或版本已改变，请刷新状态",
            )
        };
        let missing = || {
            if ach {
                err(404, "achievement_suggestion_not_found", "投稿不存在")
            } else {
                err(404, "activity_calendar_suggestion_not_found", "建议不存在")
            }
        };
        let b = &c.body;
        match c.op {
            ReviewOptions => return self.manage(c).await,
            SuggestOptions => {
                let g = c.param("game").unwrap_or("");
                validate_game(g)?;
                let raw = self
                    .one("achievement_catalogs", doc! {"_id":g})
                    .await?
                    .ok_or_else(not_ready)?;
                let content = &raw["published"]["content"];
                let mut tx = self.begin().await?;
                let catalog = self.publication(g, false, false, &mut tx).await?;
                let items: Vec<_> = array(&content["reward_items"])
                    .iter()
                    .filter(|r| {
                        array(&r["games"]).contains(&json!(g))
                            && array(&content["entries"]).iter().any(|e| {
                                !array(&content["retired_ids"]).contains(&e["achievement_id"])
                                    && array(&e["rewards"])
                                        .iter()
                                        .any(|x| x["item_key"] == r["item_key"])
                            })
                    })
                    .collect();
                return Ok(json!({"catalog":catalog,"reward_items":items}));
            }
            MyEvents | EventQueue | MyAchievements | AchievementQueue => {
                let mine = matches!(c.op, MyEvents | MyAchievements);
                let mut q = doc! {};
                let dir = if mine { -1 } else { 1 };
                if mine {
                    q.insert("submitterId", &c.actor);
                } else if let Some(g) = c.param("game") {
                    validate_game(g)?;
                    q.insert("original.game", g);
                }
                if let Some(status) = c.param("status") {
                    if !matches!(status, "PENDING" | "ACCEPTED" | "REJECTED") {
                        return Err(invalid("不支持的建议状态"));
                    }
                    q.insert("status", status);
                }
                let num = |key, default| {
                    c.param(key)
                        .filter(|x| !x.is_empty())
                        .unwrap_or(default)
                        .parse::<i32>()
                        .unwrap_or(0)
                };
                let page = num("page", "1");
                let size = num("page_size", "20");
                if page < 1 || !(1..=100).contains(&size) {
                    return Err(invalid("page须大于0，page_size须为1至100"));
                }
                let total = self
                    .rows(t)
                    .count_documents(q.clone())
                    .await
                    .map_err(mongo)?;
                let mut cursor = self
                    .rows(t)
                    .find(q)
                    .sort(doc! {"createdAt":dir,"_id":dir})
                    .skip((page - 1) as u64 * size as u64)
                    .limit(size as i64)
                    .await
                    .map_err(mongo)?;
                let mut items = vec![];
                while cursor.advance().await.map_err(mongo)? {
                    items.push(
                        self.suggestion_view(
                            read(cursor.deserialize_current().map_err(|_| storage())?)?,
                            ach,
                        )
                        .await?,
                    )
                }
                return Ok(json!({"items":items,"total":total,"page":page,"page_size":size}));
            }
            SuggestEvent | SuggestAchievement => {
                let request = s(&b["client_request_id"]);
                if !valid_id(request, 128) {
                    return Err(invalid("client_request_id 不正确"));
                }
                let original = if ach {
                    only(b, "client_request_id candidate source_url submission_note")?;
                    candidate(&b["candidate"])?
                } else {
                    only(b, &format!("{ORIGINAL} client_request_id submission_note"))?;
                    compact(fields(
                        &event_body(&compact(fields(b, ORIGINAL)))?,
                        ORIGINAL,
                    ))
                };
                let url = s(&b["source_url"]).trim();
                if !link(url) {
                    return Err(invalid("必须提供有效来源链接"));
                }
                let mut v = compact(
                    json!({"id":format!("{}_{}",if ach{"achs"}else{"sug"},Uuid::new_v4()),"submitter_id":c.actor,"client_request_id":request,"created_at":timestamp(),"original":original,"submission_note":note(b,"submission_note",false)?,"status":"PENDING","version":0}),
                );
                if ach {
                    v["source_url"] = json!(url)
                }
                let q = doc! {"submitterId":&c.actor,"clientRequestId":request};
                let equal = |x: &Value| {
                    fields(x, "original submission_note source_url")
                        == fields(&v, "original submission_note source_url")
                };
                if let Some(existing) = self.one(t, q.clone()).await? {
                    if !equal(&existing) {
                        return Err(conflict());
                    }
                    return self.suggestion_view(existing, ach).await;
                }
                if ach {
                    let g = s(&original["game"]);
                    self.one("achievement_catalogs", doc! {"_id":g})
                        .await?
                        .ok_or_else(not_ready)?;
                    let mut content =
                        self.catalog_row(g, false).await?["published"]["content"].clone();
                    let mut entry = original.clone();
                    entry["achievement_id"] = json!("yh_candidate");
                    entry["sort"] = json!(0);
                    content["entries"] = json!([entry]);
                    content["retired_ids"] = json!([]);
                    manage::validation::validate(&content, &[], false)?
                }
                let mut doc = write(
                    &v,
                    if ach {
                        "AchievementSuggestion"
                    } else {
                        "ActivityCalendarSuggestion"
                    },
                )?;
                if ach {
                    manage::wide(&mut doc)
                }
                if let Err(e) = self.rows(t).insert_one(doc).await.map_err(mongo) {
                    if e.1["code"] != "duplicate" {
                        return Err(e);
                    }
                    let existing = self.one(t, q).await?.ok_or_else(conflict)?;
                    if !equal(&existing) {
                        return Err(conflict());
                    }
                    return self.suggestion_view(existing, ach).await;
                }
                return self.suggestion_view(v, ach).await;
            }
            _ => {}
        }
        let mut q = doc! {"_id":&c.id};
        if c.op == AchievementSuggestion || c.op == EventSuggestion && c.param("@editor").is_none()
        {
            q.insert("submitterId", &c.actor);
        }
        let current = self.one(t, q.clone()).await?.ok_or_else(missing)?;
        if matches!(
            c.op,
            EventSuggestion | AchievementSuggestion | ReviewAchievement
        ) {
            return self.suggestion_view(current, ach).await;
        }
        let accept = matches!(c.op, AcceptEvent | AcceptAchievement);
        only(
            b,
            if !accept {
                "expected_version review_note"
            } else if ach {
                "expected_version expected_catalog_revision candidate review_note"
            } else {
                "expected_version event review_note"
            },
        )?;
        let ver = b["expected_version"]
            .as_i64()
            .filter(|v| (0..i64::MAX).contains(v))
            .ok_or_else(|| invalid("expected_version不正确"))?;
        if accept && current["status"] == "ACCEPTED" {
            return self.suggestion_view(current, ach).await;
        }
        if current["version"] != ver || current["status"] != "PENDING" {
            return Err(conflict());
        }
        let reason = note(b, "review_note", !accept)?;
        let mut set = doc! {"status":if accept{"ACCEPTED"}else{"REJECTED"},"reviewedBy":&c.actor,"reviewedAt":DateTime::now(),"reviewNote":reason.as_str()};
        q.insert("version", ver);
        q.insert("status", "PENDING");
        let mut tx = self.begin().await?;
        let result: Result<Value> = async {
            if accept && ach {
                let x = candidate(&b["candidate"])?;
                if x["game"] != current["original"]["game"] {
                    return Err(invalid("审核不能改变投稿游戏"));
                }
                let revision = b["expected_catalog_revision"]
                    .as_i64()
                    .filter(|v| (0..i64::MAX).contains(v))
                    .ok_or_else(|| invalid("目录版本不正确"))?;
                if self
                    .rows(t)
                    .update_one(q.clone(), doc! {"$inc":{"version":1_i64}})
                    .session(&mut tx)
                    .await
                    .map_err(mongo)?
                    .matched_count
                    != 1
                {
                    return Err(conflict());
                }
                q.insert("version", ver + 1);
                let entry = self.append_achievement(&x, revision, &mut tx).await?;
                let mut snap = write(&entry, "")?;
                snap.remove("_class");
                manage::wide(&mut snap);
                set.insert("achievementId", s(&entry["achievement_id"]));
                set.insert("acceptedSnapshot", snap);
            } else if accept {
                only(
                    &b["event"],
                    &format!("{ORIGINAL} time_zone source_note enabled"),
                )?;
                let mut x = event_body(&b["event"])?;
                if x["source_url"].is_null() || x["time_zone"] != "Asia/Shanghai" {
                    return Err(invalid("采纳活动必须提供来源链接且时区必须为Asia/Shanghai"));
                }
                x["enabled"] = json!(true);
                let id = format!("evt_{}", Uuid::new_v4());
                let event = calendar::create_event(x, &id, &c.actor, &Value::Null)?;
                let mut snap = write(&event, "ActivityCalendarEvent")?;
                self.rows(EVENTS)
                    .insert_one(&snap)
                    .session(&mut tx)
                    .await
                    .map_err(mongo)?;
                snap.remove("_class");
                set.insert("eventId", id);
                set.insert("acceptedSnapshot", snap);
            }
            let mut update = doc! {"$set":set};
            if !(accept && ach) {
                update.insert("$inc", doc! {"version":1_i64});
            }
            let row = self
                .rows(t)
                .find_one_and_update(q, update)
                .return_document(ReturnDocument::After)
                .session(&mut tx)
                .await
                .map_err(mongo)?
                .ok_or_else(conflict)?;
            tx.commit_transaction().await.map_err(mongo)?;
            read(row)
        }
        .await;
        match result {
            Ok(row) => self.suggestion_view(row, ach).await,
            Err(e) if accept && matches!(e.0, 409 | 503) => {
                if let Some(x) = self.one(t, doc! {"_id":&c.id,"status":"ACCEPTED"}).await? {
                    self.suggestion_view(x, ach).await
                } else {
                    Err(e)
                }
            }
            Err(e) => Err(e),
        }
    }
}
