use super::*;
use std::sync::LazyLock;
fn items(v: &Value) -> Vec<&Value> {
    array(&v["groups"])
        .iter()
        .flat_map(|g| array(&g["items"]))
        .collect()
}
fn parse(text: &str, old: &Value) -> Result<(Value, Vec<Value>)> {
    static RE: LazyLock<Option<regex::Regex>> = LazyLock::new(|| {
        regex::Regex::new(r"^(?:[〔【\[［(（]\s*([^〕】\]］)）]+?)\s*[〕】\]］)）])?\s*([^\r\n\u2028\u2029]*?)(?:\s*[×xX*＊]\s*([0-9]+(?:\s*\S+)?))?$").ok()
    });
    let pattern = RE.as_ref().ok_or_else(storage)?;
    let mut groups: Vec<Value> = vec![];
    let mut errors = vec![];
    let mut count = 0;
    let mut old_rows: Vec<_> = array(&old["groups"])
        .iter()
        .flat_map(|g| {
            array(&g["items"])
                .iter()
                .map(move |i| (&g["title"], fields(i, "type name amount"), &i["id"]))
        })
        .collect();
    let trim = |ch: char| ch.is_whitespace() || ch == '\u{feff}';
    for (i, line) in text.split('\n').enumerate() {
        let line = line.trim_matches(trim);
        if line.is_empty() {
            continue;
        }
        let error = |msg: &str| json!({"line":i+1,"message":msg});
        if line.starts_with('#') {
            let t = line.trim_start_matches('#').trim_matches(trim);
            if t.is_empty() {
                errors.push(error("分组标题为空"))
            } else if len(t) > 30 {
                errors.push(error("分组标题超过 30 字"))
            } else {
                groups.push(json!({"title":t,"items":[]}))
            }
            continue;
        }
        let Some(m) = pattern.captures(line) else {
            errors.push(error("奖励名称为空"));
            continue;
        };
        let ty = m.get(1).map_or("", |x| x.as_str().trim_matches(trim));
        let name = m[2].trim_matches(trim);
        let amount = m.get(3).map_or(String::new(), |x| {
            x.as_str().split_whitespace().collect::<Vec<_>>().join(" ")
        });
        if name.is_empty() || len(ty) > 12 || len(name) > 40 {
            errors.push(error(if name.is_empty() {
                "奖励名称为空"
            } else if len(ty) > 12 {
                "奖励类型超过 12 字"
            } else {
                "奖励名称超过 40 字"
            }));
            continue;
        }
        if groups.is_empty() {
            groups.push(json!({"title":"奖励","items":[]}))
        }
        let g = groups.last_mut().ok_or_else(storage)?;
        let mut item = json!({"type":ty,"name":name,"amount":amount});
        if let Some(pos) = old_rows
            .iter()
            .position(|(title, k, _)| **title == g["title"] && k == &item)
        {
            item["id"] = old_rows.remove(pos).2.clone()
        }
        g["items"].as_array_mut().ok_or_else(storage)?.push(item);
        count += 1
    }
    groups.retain(|g| !array(&g["items"]).is_empty());
    if groups.len() > 30 {
        errors.push(json!({"line":1,"message":"分组数超过上限（最多 30 组）"}))
    }
    if count > 200 {
        errors.push(json!({"line":1,"message":"奖励总数超过上限（最多 200 项）"}))
    }
    if !errors.is_empty() {
        return Ok((json!([]), errors));
    }
    let unmatched: Vec<_> = groups
        .iter()
        .flat_map(|g| array(&g["items"]))
        .filter(|i| i["id"].is_null())
        .cloned()
        .collect();
    for g in &mut groups {
        for i in g["items"].as_array_mut().ok_or_else(storage)? {
            if i["id"].is_null() {
                let found: Vec<_> = old_rows.iter().filter(|(_, k, _)| k == i).collect();
                i["id"] = if found.len() == 1 && unmatched.iter().filter(|x| *x == i).count() == 1 {
                    found[0].2.clone()
                } else {
                    json!(format!("rwd_{}", Uuid::new_v4()))
                }
            }
        }
    }
    Ok((json!(groups), errors))
}
impl Catalogs {
    pub(super) async fn rewards(&self, c: Command) -> Result<Value> {
        let rows = self.events(None).await?;
        let find = |id: &str| {
            rows.iter()
                .find(|v| v["enabled"] == true && v["item"]["id"] == id)
                .map(|x| &x["item"])
                .ok_or_else(missing)
        };
        let event = find(&c.id)?;
        let old = self
            .one(REWARDS, doc! {"_id":&c.id})
            .await?
            .unwrap_or(json!({"groups":[],"text":""}));
        if c.op == Rewards {
            return Ok(fields(&old, "groups updated_at"));
        }
        if c.op == CopyRewards {
            let id = c.param("@source").ok_or_else(missing)?;
            if id == c.id || find(id)?["game"] != event["game"] {
                return Err(invalid("请选择同游戏的其他活动"));
            }
            return self
                .one(REWARDS, doc! {"_id":id,"groups.0":{"$exists":true}})
                .await?
                .map(|r| fields(&r, "text"))
                .ok_or_else(missing);
        }
        if c.op == EditRewards {
            let lists = self
                .list(REWARDS, doc! {"groups.0":{"$exists":true}}, doc! {})
                .await?;
            let mut sources = vec![];
            for r in &rows {
                let x = &r["item"];
                if r["enabled"] != true || x["game"] != event["game"] || x["id"] == c.id {
                    continue;
                }
                if let Some(l) = lists.iter().find(|l| l["id"] == x["id"]) {
                    let n = items(l).len();
                    if n > 0 {
                        sources.push(json!({"event":x,"count":n}))
                    }
                }
            }
            let k = "category subtype subtype_detail pool_type";
            sources.sort_by_key(|x| {
                let e = &x["event"];
                (
                    fields(e, k) != fields(event, k),
                    std::cmp::Reverse(s(&e["start_date"]).to_string()),
                    s(&e["id"]).to_string(),
                )
            });
            let mut v = fields(&old, "text version updated_at");
            v["updated_by"] = Value::Null;
            if let Some(user) = old["updated_by"].as_str() {
                v["updated_by"] = json!(
                    self.accounts
                        .users
                        .store
                        .profile(user)
                        .await
                        .map_err(|_| storage())?
                        .map(|x| x.name)
                )
            }
            v["event"] = event.clone();
            v["copy_sources"] = json!(sources);
            return Ok(fields(&v, "event text version updated_by updated_at copy_sources"));
        }
        only(&c.body, "text expected_version")?;
        let text = c.body["text"]
            .as_str()
            .filter(|x| len(x) <= 65536)
            .ok_or_else(|| invalid("奖励文本须为纯文本且不超过 65536 字"))?;
        expected(&c.body, &old)?;
        let (groups, errors) = parse(text, &old)?;
        if c.op == PreviewRewards {
            if !errors.is_empty() {
                return Ok(
                    json!({"errors":errors,"added_count":0,"removed":[],"affected_players":0}),
                );
            }
            let new = json!({"groups":groups});
            let ids: HashSet<_> = items(&new).iter().map(|x| s(&x["id"])).collect();
            let prev = items(&old);
            let removed: Vec<_> = prev.iter().filter(|x| !ids.contains(s(&x["id"]))).collect();
            let players = if removed.is_empty() {
                0
            } else {
                self.rows(SUB).distinct("userId",doc!{"eventId":&c.id,"rewardCollectedIds":{"$in":removed.iter().map(|x|s(&x["id"])).collect::<Vec<_>>()}}).await.map_err(mongo)?.len()
            };
            return Ok(
                json!({"errors":[],"added_count":ids.len()+removed.len()-prev.len(),"removed":removed,"affected_players":players}),
            );
        }
        if let Some(e) = errors.first() {
            return Err(invalid(format!(
                "第 {} 行：{}",
                e["line"],
                s(&e["message"])
            )));
        }
        if array(&groups).is_empty() && array(&old["groups"]).is_empty() {
            return Err(invalid("请输入至少一项奖励"));
        }
        let mut tx = self.begin().await?;
        let version = old["version"].as_i64().unwrap_or(-1) + 1;
        let mut row = json!({"id":c.id,"text":if array(&groups).is_empty(){""}else{text},"groups":groups,"updated_by":c.actor,"updated_at":timestamp(),"version":version});
        self.versioned(
            REWARDS,
            "ActivityCalendarRewardList",
            &row,
            doc! {},
            &mut tx,
        )
        .await?;
        row["event_id"] = json!(c.id);
        row["id"] = json!(format!("{}:{version}", c.id));
        self.rows("activity_calendar_reward_revisions")
            .insert_one(write(&row, "ActivityCalendarRewardRevision")?)
            .session(&mut tx)
            .await
            .map_err(mongo)?;
        tx.commit_transaction().await.map_err(mongo)?;
        Ok(fields(&row, "version text updated_at"))
    }
    pub(super) async fn subscriptions(
        &self,
        max_days: i64,
        c: &Command,
        mut q: Document,
        g: &str,
        tx: &mut ClientSession,
    ) -> Result<(Value, bool)> {
        let listing = matches!(c.op, Subscriptions | Summary);
        let mut rows = vec![];
        if listing {
            q.insert("subscribed", true);
            rows = self.list(SUB, q.clone(), doc! {"eventId":1}).await?;
        }
        let ids: HashSet<_> = if listing {
            rows.iter().map(|r| s(&r["event_id"])).collect()
        } else {
            HashSet::from([c.id.as_str()])
        };
        let events = if ids.is_empty() {
            vec![]
        } else {
            self.events(Some(g)).await?
        };
        let lists = if listing {
            self.list(
                REWARDS,
                doc! {"_id":{"$in":ids.into_iter().collect::<Vec<_>>()}},
                doc! {},
            )
            .await?
        } else {
            self.in_tx(REWARDS, doc! {"_id":&c.id}, tx)
                .await?
                .into_iter()
                .collect()
        };
        let source = |id: &str| {
            events
                .iter()
                .find(|r| r["enabled"] == true && r["item"]["id"] == id)
                .map(|r| &r["item"])
        };
        let valid = |id: &str| {
            lists
                .iter()
                .find(|r| r["id"] == id)
                .map(items)
                .unwrap_or_default()
                .into_iter()
                .map(|i| i["id"].clone())
                .collect::<HashSet<_>>()
        };
        let response = |row: &Value| {
            let id = s(&row["event_id"]);
            let item = source(id).filter(|_| row["game"] == g);
            let ids = if item.is_some() {
                valid(id)
            } else {
                HashSet::new()
            };
            let mut v = fields(
                row,
                "event_id version subscribed checklist memo_title memo_note manual_completed",
            );
            v["item"] = json!(item);
            v["completed"] = json!(row["manual_completed"] == true);
            v["legacy_completed"] = json!(row["completed"] == true);
            v["reward_total"] = json!(ids.len());
            v["reward_collected_ids"] = json!(
                array(&row["reward_collected_ids"])
                    .iter()
                    .filter(|i| ids.contains(*i))
                    .collect::<Vec<_>>()
            );
            v
        };
        if listing {
            for r in &mut rows {
                defaults(r);
                *r = response(r)
            }
            let pending = rows.iter().filter(|x| x["completed"] != true).count();
            let count = rows.len();
            if c.op == Summary {
                let now = Utc::now();
                let mut reminders = vec![];
                for r in rows {
                    let i = &r["item"];
                    if i.is_null() || r["completed"] == true {
                        continue;
                    }
                    let end = deadline(i)?;
                    let started = if i["start_at"].is_null() {
                        date(s(&i["start_date"]))? <= today()
                    } else {
                        instant(&i["start_at"])? <= now
                    };
                    if end > now && (started || end <= now + Duration::days(3)) {
                        reminders.push((end, r))
                    }
                }
                reminders.sort_by_key(|x| x.0);
                return Ok((
                    json!({"items":reminders.into_iter().take(3).map(|x|x.1).collect::<Vec<_>>(),"total_pending":pending,"subscribed_count":count}),
                    false,
                ));
            }
            let from = c
                .param("from")
                .filter(|x| !x.is_empty())
                .map(date)
                .transpose()?
                .unwrap_or_else(today);
            let to = c
                .param("to")
                .filter(|x| !x.is_empty())
                .map(date)
                .transpose()?
                .unwrap_or(from + Duration::days(90));
            if !(0..=max_days).contains(&(to - from).num_days()) {
                return Err(invalid(format!("日期范围须在{max_days}天以内")));
            }
            let cat = c.param("category");
            if cat.is_some_and(|x| !category(x)) {
                return Err(invalid("不支持的活动类别"));
            }
            let (unavailable, mut available): (Vec<_>, Vec<_>) =
                rows.into_iter().partition(|r| r["item"].is_null());
            available.retain(|r| {
                overlap(&r["item"], &from.to_string(), &to.to_string())
                    && cat.is_none_or(|k| r["item"]["category"] == k)
            });
            return Ok((
                json!({"items":available,"unavailable_items":unavailable,"subscribed_count":count,"total_pending":pending,"game":g}),
                false,
            ));
        }
        q.insert("eventId", &c.id);
        let old = self.in_tx(SUB, q.clone(), tx).await?;
        if old.is_none() && !matches!(c.op, Subscribe | Collect) {
            return Err(err(404, "subscription_not_found", "订阅不存在"));
        }
        let b = &c.body;
        let mut r=old.unwrap_or_else(||json!({"id":format!("acs_{}",Uuid::new_v4()),"user_id":c.actor,"account_id":b["account_id"],"event_id":c.id,"game":g,"created_at":timestamp(),"subscribed":false}));
        defaults(&mut r);
        if c.op == Subscription {
            return Ok((response(&r), false));
        }
        expected(b, &r)?;
        let item = source(&c.id);
        let ended = match item {
            Some(i) => deadline(i)? <= Utc::now(),
            None => true,
        };
        let old = r.clone();
        match c.op {
            Subscribe => {
                only(b, "account_id expected_version subscribed")?;
                let sub = bool_field(b, "subscribed")?;
                if !sub && r["version"].is_null() {
                    return Err(stale());
                }
                if sub && (ended || r["game"] != g) {
                    return Err(invalid("该活动已截止、停用或与当前账号游戏不符，无法订阅"));
                }
                r["subscribed"] = json!(sub)
            }
            Collect => {
                only(b, "account_id expected_version item_id collected")?;
                let collect = bool_field(b, "collected")?;
                if item.is_none()
                    || r["game"] != g
                    || r["subscribed"] != true && (!collect || ended)
                {
                    return Err(invalid("未订阅时只能勾选尚未截止的活动奖励"));
                }
                let ids = valid(&c.id);
                if !ids.contains(&b["item_id"]) {
                    return Err(stale());
                }
                let mut kept: Vec<_> = array(&r["reward_collected_ids"])
                    .iter()
                    .filter(|x| ids.contains(*x) && (collect || **x != b["item_id"]))
                    .cloned()
                    .collect();
                if collect && !kept.contains(&b["item_id"]) {
                    kept.push(b["item_id"].clone())
                }
                r["subscribed"] = json!(true);
                r["reward_collected_ids"] = json!(kept)
            }
            Completion | Progress => {
                if r["subscribed"] != true || r["game"] != g || c.op == Progress && item.is_none() {
                    return Err(invalid("该订阅当前不可编辑"));
                }
                let done = bool_field(b, "completed")?;
                if c.op == Completion {
                    only(b, "account_id expected_version completed")?;
                    r["manual_completed"] = json!(done)
                } else {
                    only(
                        b,
                        "account_id expected_version completed checklist memo_title memo_note manual_completed progress_mode",
                    )?;
                    let checklist = b.get("progress_mode").is_some();
                    if checklist
                        && (b["progress_mode"] != "checklist"
                            || done
                            || ["memo_title", "memo_note", "manual_completed"]
                                .iter()
                                .any(|k| b.get(*k).is_some()))
                    {
                        return Err(invalid("待办保存不能同时修改历史备忘或整期完成状态"));
                    }
                    let mut list = b["checklist"]
                        .as_array()
                        .filter(|x| x.len() <= 50)
                        .ok_or_else(|| invalid("待办清单最多50项"))?
                        .clone();
                    let mut seen = HashSet::new();
                    for x in &mut list {
                        only(x, "id title completed")?;
                        bool_field(x, "completed")?;
                        let title = s(&x["title"]);
                        let t = if checklist
                            && array(&r["checklist"])
                                .iter()
                                .any(|y| y["id"] == x["id"] && y["title"] == title)
                        {
                            title
                        } else {
                            title.trim()
                        };
                        if !valid_id(s(&x["id"]), 80)
                            || !seen.insert(x["id"].clone())
                            || t.trim().is_empty()
                            || len(t) > 80
                        {
                            return Err(invalid("待办名称、标识或完成状态不正确"));
                        }
                        x["title"] = json!(t)
                    }
                    if !list.is_empty() && done && b["manual_completed"].is_null() {
                        return Err(invalid("待办名称、标识或完成状态不正确"));
                    }
                    if !checklist {
                        r["completed"] = json!(list.is_empty() && done)
                    }
                    r["checklist"] = json!(list);
                    if b.get("manual_completed").is_some() {
                        r["manual_completed"] = json!(bool_field(b, "manual_completed")?)
                    }
                    for k in ["memo_title", "memo_note"] {
                        if let Some(v) = b.get(k) {
                            if !v.is_string()
                                || len(s(v)) > if k == "memo_title" { 60 } else { 1000 }
                                || k == "memo_title" && s(v).trim().is_empty()
                            {
                                return Err(invalid("备忘标题或备注不正确"));
                            }
                            r[k] = if k == "memo_title" {
                                json!(s(v).trim())
                            } else {
                                v.clone()
                            }
                        }
                    }
                }
            }
            _ => return Err(storage()),
        }
        if old == r && matches!(c.op, Completion | Collect) {
            return Ok((response(&r), false));
        }
        r["version"] = json!(r["version"].as_i64().unwrap_or(-1) + 1);
        r["updated_at"] = timestamp();
        self.versioned(SUB, "ActivityCalendarSubscription", &r, q, tx)
            .await?;
        Ok((response(&r), true))
    }
}
fn defaults(r: &mut Value) {
    for (k, v) in [
        ("completed", json!(false)),
        ("checklist", json!([])),
        ("memo_title", json!("本期备忘")),
        ("memo_note", json!("")),
        ("reward_collected_ids", json!([])),
    ] {
        if r[k].is_null() {
            r[k] = v
        }
    }
}
fn expected(b: &Value, r: &Value) -> Result<()> {
    if b.get("expected_version").is_none()
        || !b["expected_version"].is_null()
            && b["expected_version"]
                .as_i64()
                .is_none_or(|n| n < 0 || n == i64::MAX)
    {
        return Err(invalid("expected_version不正确"));
    }
    if b["expected_version"] != r["version"] {
        return Err(stale());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moved() {
        let old = json!({"groups":[{"title":"旧","items":[{"id":"keep","type":"甲","name":"乙","amount":"12"}]}]});
        let (g, e) = parse("# 新\n【甲】乙 × 12", &old).unwrap();
        assert!(e.is_empty());
        assert_eq!(g[0]["items"][0]["id"], "keep")
    }
}
