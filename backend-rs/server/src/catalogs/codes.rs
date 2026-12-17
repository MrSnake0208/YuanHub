use super::*;
use redeem::*;
use std::collections::HashSet;
pub(super) fn day(v: &Value) -> Option<String> {
    let d = s(v);
    if d.contains('T') {
        return instant(v)
            .ok()
            .map(|t| t.with_timezone(&chrono::Local).date_naive().to_string());
    }
    d.parse::<chrono::NaiveDate>().ok().map(|x| x.to_string())
}
pub(super) fn title(t: &str) -> String {
    t.chars()
        .filter(|c| !c.is_whitespace() && *c != '·')
        .collect()
}
fn window(r: &Value) -> Option<(String, Option<String>)> {
    Some((day(&r["start_date"])?, day(&r["end_date"])))
}
pub(super) fn level_window(row: &Value, g: &str) -> Option<(String, Option<String>)> {
    let items = row["calendar_schedules"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    if items.is_empty() && row["cat_one"] == "白鹄" && (row["game"] == g || row["game"] == "通用")
    {
        let t = s(&row["name"]).trim();
        t.strip_suffix('月')
            .and_then(|t| t.split_once('年'))
            .and_then(|(y, m)| {
                if y.len() != 4 || m.len() > 2 || y == "0000" {
                    return None;
                }
                let a = chrono::NaiveDate::from_ymd_opt(y.parse().ok()?, m.parse().ok()?, 1)?;
                let b = a.checked_add_months(chrono::Months::new(1))?;
                Some((a.to_string(), Some(b.to_string())))
            })
    } else {
        items.iter().find(|r| r["game"] == g).and_then(window)
    }
}
impl Catalogs {
    async fn event_window(
        &self,
        g: &str,
        id: &str,
        public: bool,
    ) -> Result<Option<(String, Option<String>)>> {
        if let Some(pool) = id.strip_prefix("recruitment:") {
            let Some(row) = self
                .one(
                    "recruitment_catalog",
                    doc! {"_id":pool,"game":g,"hidden":{"$ne":true},"enabled":{"$ne":false}},
                )
                .await?
            else {
                return Ok(None);
            };
            return Ok(window(&row).filter(|(a, b)| b.as_ref().is_some_and(|end| end >= a)));
        }
        if !id.starts_with("level:") {
            let mut q = doc! {"_id":id,"game":g};
            if public {
                q.insert("enabled", true);
            }
            return Ok(self
                .one("activity_calendar_events", q)
                .await?
                .as_ref()
                .and_then(window));
        }
        let Some(key) = id.strip_prefix(&format!("level:{g}:")) else {
            return Ok(None);
        };
        let Some(row)=self.one(LEVEL,doc!{"levelKey":key,"status":"ACTIVE","catOne":{"$in":["活动","地宫","洞窟","家具","白鹄"]}}).await?else{return Ok(None)};
        let range = level_window(&row, g);
        if let Some((a, Some(b))) = &range {
            let name = title(s(&row["name"]));
            for r in self
                .list("activity_calendar_events", doc! {"game":g}, doc! {})
                .await?
            {
                if title(s(&r["title"])) == name
                    && window(&r).is_some_and(|(x, y)| x <= *b && y.is_none_or(|end| end >= *a))
                {
                    return Ok(None);
                }
            }
        }
        Ok(range)
    }
    async fn linked(&self, g: &str, v: &Value) -> Result<Value> {
        if v.is_null() {
            return Ok(Value::Null);
        }
        let id = event(
            v.as_str()
                .ok_or_else(|| invalid("event_id 必须为活动 ID 或 null"))?,
        )?;
        if self.event_window(g, id, false).await?.is_none() {
            return Err(invalid("关联活动不存在或与兑换码游戏不符"));
        }
        Ok(json!(id))
    }
    pub(super) async fn mark(&self, c: Command) -> Result<Value> {
        let result = self.mark_attempt(&c).await;
        if c.op == Mark && let Err(e) = &result && matches!(s(&e.1["code"]), "conflict" | "duplicate") {
            let a = c.param("account_id").ok_or_else(malformed)?;
            for ms in [0, 10, 30, 60] {
                if ms > 0 { tokio::time::sleep(std::time::Duration::from_millis(ms)).await; }
                let mut tx = self.begin().await?;
                let game = self.account(&c.actor, a, Some(&mut tx)).await?;
                let mut q = owner_filter(&c.actor, a);
                q.insert("codeId", &c.id);
                q.insert("game", &game);
                if self.rows(RECORD).find_one(q).session(&mut tx).await.map_err(mongo)?.is_some() {
                    let code = self.rows(CODE).find_one(doc! {"_id":&c.id,"game":game})
                        .session(&mut tx).await.map_err(mongo)?.map(read).transpose()?.unwrap_or_default();
                    if status(&code, Utc::now())? == "available" {
                        return Ok(json!({"code_id":c.id,"redeemed":true}));
                    }
                    break;
                }
            }
        }
        result
    }

    async fn mark_attempt(&self, c: &Command) -> Result<Value> {
        let a = c.param("account_id").ok_or_else(malformed)?;
        let mut tx = self.begin().await?;
        let g = self.account(&c.actor, a, Some(&mut tx)).await?;
        let mut q = doc! {"userId":&c.actor,"accountId":a};
        self.fence(&q, &g, &mut tx).await?;
        q.insert("codeId", &c.id);
        if c.op == Mark {
            let now = Utc::now();
            let row = self
                .rows(CODE)
                .find_one(doc! {"_id":&c.id,"game":&g})
                .session(&mut tx)
                .await
                .map_err(mongo)?
                .map(read)
                .transpose()?
                .unwrap_or_default();
            if status(&row, now)? != "available" {
                return Err(err(404, "redeem_code_unavailable", "该兑换码当前不可用"));
            }
            self.rows(RECORD).update_one(q,doc!{"$setOnInsert":{"_id":format!("rcr_{}",Uuid::new_v4()),"game":g,"redeemedAt":DateTime::from_millis(now.timestamp_millis())}}).upsert(true).session(&mut tx).await.map_err(mongo)?;
        } else {
            q.insert("game", g);
            self.rows(RECORD)
                .delete_many(q)
                .session(&mut tx)
                .await
                .map_err(mongo)?;
        }
        tx.commit_transaction().await.map_err(mongo)?;
        Ok(json!({"code_id":c.id,"redeemed":c.op==Mark}))
    }
    async fn available(&self, c: &Command) -> Result<Value> {
        let g = c.param("game").ok_or_else(malformed)?;
        game(g)?;
        let owner = c.param("account_id").filter(|_| !c.actor.is_empty());
        if let Some(a) = owner
            && self.account(&c.actor, a, None).await? != g
        {
            return Err(invalid("兑换码与当前账号游戏不符"));
        }
        let now = Utc::now();
        let dt = DateTime::from_millis(now.timestamp_millis());
        let mut q = doc! {"game":g,"enabled":true,"$and":[{"$or":[{"startAt":null},{"startAt":{"$lte":dt}}]},{"$or":[{"expireAt":null},{"expireAt":{"$gt":dt}}]}]};
        if let Some(id) = c.param("event_id") {
            q.insert("eventId", event(id)?);
        }
        let mut rows = self.list(CODE, q, doc! {}).await?;
        rows.sort_by_cached_key(|r| {
            (
                instant(&r["expire_at"]).unwrap_or(chrono::DateTime::<Utc>::MAX_UTC),
                s(&r["code"]).encode_utf16().collect::<Vec<_>>(),
            )
        });
        let mut marked = HashSet::new();
        if let Some(a) = owner {
            let ids = rows.iter().map(|r| s(&r["id"])).collect::<Vec<_>>();
            for r in self
                .list(
                    RECORD,
                    doc! {"userId":&c.actor,"accountId":a,"game":g,"codeId":{"$in":ids}},
                    doc! {},
                )
                .await?
            {
                marked.insert(s(&r["code_id"]).to_owned());
            }
        }
        let mut events = std::collections::HashMap::new();
        for r in &mut rows {
            let mut item = fields(r, "id game code rewards expire_at");
            if owner.is_some() {
                item["redeemed"] = json!(marked.contains(s(&r["id"])))
            }
            item["event_id"] = r["event_id"].clone();
            item["event_date"] = Value::Null;
            if let Some(id) = r["event_id"].as_str() {
                if !events.contains_key(id) {
                    events.insert(id.to_owned(), self.event_window(g, id, true).await?);
                }
                if let Some((a, b)) = &events[id] {
                    let d = today(now).max(a.clone());
                    item["event_date"] = json!(b.as_ref().map_or(&d, |end| end.min(&d)))
                }
            }
            *r = item
        }
        Ok(json!({"items":rows}))
    }
    pub(super) async fn codes(&self, c: Command) -> Result<Value> {
        if c.op == Codes {
            return self.available(&c).await;
        }
        let now = Utc::now();
        if c.op == AdminCodes {
            let mut q = doc! {};
            if let Some(g) = c.param("game") {
                game(g)?;
                q.insert("game", g);
            }
            let rows = self.list(CODE, q, doc! {"createdAt":-1,"_id":-1}).await?;
            return Ok(
                json!({"items":rows.iter().map(|r|admin(r,now)).collect::<Result<Vec<_>>>()?}),
            );
        }
        let b = &c.body;
        if !b.is_object() {
            return Err(malformed());
        }
        if matches!(c.op, Enable | UpdateCode) {
            let ver = b["expected_version"]
                .as_i64()
                .filter(|n| *n >= 0)
                .ok_or_else(|| invalid("需要有效的 expected_version"))?;
            let mut item = self
                .one(CODE, doc! {"_id":&c.id})
                .await?
                .ok_or_else(|| err(404, "redeem_code_not_found", "兑换码不存在"))?;
            if item["version"] != ver {
                return Err(conflict());
            }
            if c.op == Enable {
                item["enabled"] = json!(enabled(b, false)?)
            } else {
                let rewards = b
                    .get("rewards")
                    .map_or(Ok(""), |v| v.as_str().ok_or_else(malformed))?
                    .trim();
                if len(rewards) > 1000 {
                    return Err(invalid("奖励说明不能超过 1000 字"));
                }
                item["rewards"] = json!(rewards);
                let d = details(b)?;
                for k in ["source_note", "source_url", "start_at", "expire_at"] {
                    item[k] = d[k].clone()
                }
                if let Some(link) = b.get("event_id") {
                    item["event_id"] = self.linked(s(&item["game"]), link).await?
                }
            }
            item["version"] = json!(ver.checked_add(1).ok_or_else(conflict)?);
            item["updated_at"] = json!(now);
            item["updated_by"] = json!(c.actor);
            self.save(CODE, "RedeemCode", &item, Some(ver))
                .await
                .map_err(|e| if e.0 == 409 { conflict() } else { e })?;
            return admin(&item, now);
        }
        let g = b["game"].as_str().ok_or_else(malformed)?;
        game(g)?;
        let single = c.op == CreateCode;
        let lines = if single {
            if !b["code"].is_string() || b.get("rewards").is_some_and(|v| !v.is_string()) {
                return Err(malformed());
            }
            std::slice::from_ref(b)
        } else {
            b["items"].as_array().ok_or_else(malformed)?.as_slice()
        };
        if !(1..=200).contains(&lines.len()) {
            return Err(invalid("每批须包含 1 至 200 行"));
        }
        if lines.iter().any(|r| {
            !r.is_null()
                && (!r.is_object()
                    || ["code", "rewards"]
                        .iter()
                        .any(|k| !r[*k].is_null() && !r[*k].is_string()))
        }) {
            return Err(malformed());
        }
        if single && let Some(e) = check(s(&b["code"]).trim(), s(&b["rewards"]).trim()) {
            return Err(invalid(e));
        }
        let mut base = details(b)?;
        base["enabled"] = json!(enabled(b, true)?);
        base["event_id"] = self.linked(g, &b["event_id"]).await?;
        base["game"] = json!(g);
        base["created_by"] = json!(c.actor);
        base["updated_by"] = json!(c.actor);
        base["created_at"] = json!(now);
        base["updated_at"] = json!(now);
        base["version"] = json!(0);
        let mut existing = HashSet::new();
        if !single {
            let codes = lines
                .iter()
                .map(|r| s(&r["code"]).trim())
                .filter(|t| (1..=120).contains(&len(t)))
                .collect::<Vec<_>>();
            for r in self
                .list(CODE, doc! {"game":g,"code":{"$in":codes}}, doc! {})
                .await?
            {
                existing.insert(s(&r["code"]).to_string());
            }
        }
        let mut seen = HashSet::new();
        let mut results = vec![];
        let dup = "该游戏已有相同兑换码";
        for (i, r) in lines.iter().enumerate() {
            let code = s(&r["code"]).trim();
            let rewards = s(&r["rewards"]).trim();
            let (status, id, msg) = if existing.contains(code) {
                ("duplicate", None, Some(dup))
            } else if let Some(e) = check(code, rewards) {
                ("invalid", None, Some(e))
            } else if !seen.insert(code) {
                ("duplicate", None, Some("本批前面已有相同兑换码"))
            } else if c.op == PreviewCodes {
                ("ready", None, None)
            } else {
                let id = format!("rc_{}", Uuid::new_v4());
                let mut item = base.clone();
                item["id"] = json!(id);
                item["code"] = json!(code);
                item["rewards"] = json!(rewards);
                match self.save(CODE, "RedeemCode", &item, None).await {
                    Ok(()) if single => return admin(&item, now),
                    Ok(()) => ("created", Some(id), None),
                    Err(e) if e.1["code"] == "duplicate" => {
                        if single {
                            return Err(err(409, "duplicate_redeem_code", dup));
                        }
                        ("duplicate", None, Some(dup))
                    }
                    Err(e) => return Err(e),
                }
            };
            results.push(json!({"row":i+1,"code":code,"rewards":rewards,"status":status,"id":id,"message":msg}));
        }
        Ok(json!({"items":results}))
    }
}
