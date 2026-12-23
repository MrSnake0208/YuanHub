use super::*;
use chrono::{Datelike, Duration, NaiveDate, TimeZone};
use std::collections::HashSet;
mod exchange;
mod rewards;

fn stale() -> Error {
    err(
        409,
        "activity_calendar_version_conflict",
        "活动已被修改，请刷新后重试",
    )
}
fn missing() -> Error {
    err(404, "activity_calendar_not_found", "活动不存在或已停用")
}
fn today() -> NaiveDate {
    Utc::now().with_timezone(&shanghai()).date_naive()
}
fn deadline(item: &Value) -> Result<chrono::DateTime<Utc>> {
    if !item["end_at"].is_null() {
        return instant(&item["end_at"]);
    }
    if item["end_date"].is_null() {
        return Ok(chrono::DateTime::<Utc>::MAX_UTC);
    }
    let dt = date(s(&item["end_date"]))?
        .succ_opt()
        .ok_or_else(storage)?
        .and_hms_opt(0, 0, 0)
        .ok_or_else(storage)?;
    Ok(shanghai()
        .from_local_datetime(&dt)
        .earliest()
        .ok_or_else(storage)?
        .with_timezone(&Utc))
}
fn bool_field(v: &Value, k: &str) -> Result<bool> {
    v[k].as_bool()
        .ok_or_else(|| invalid(format!("{k} 必须为布尔值")))
}
fn overlap(v: &Value, from: &str, to: &str) -> bool {
    (to.is_empty() || s(&v["start_date"]) <= to)
        && (v["end_date"].is_null() || s(&v["end_date"]) >= from)
}
pub(super) fn manual(v: &Value) -> Result<Value> {
    let mut item = fields(
        v,
        "id source_type source_ref game title category start_date end_date start_time end_time time_zone description source_url subtype subtype_detail pool_type up_agent_names",
    );
    if item["source_type"].is_null() {
        item["source_type"] = json!("MANUAL")
    }
    if item["time_zone"].is_null() {
        item["time_zone"] = json!("Asia/Shanghai")
    }
    if item["up_agent_names"].is_null() {
        item["up_agent_names"] = json!([])
    }
    for p in ["start", "end"] {
        let k = format!("{p}_date");
        item[&k] = local_day(&item[&k])?;
        item[format!("{p}_at")] =
            event_time(&item[&k], &item[format!("{p}_time")], &item["time_zone"])?;
    }
    let mut admin = fields(
        v,
        "enabled version source_note created_by created_at updated_by updated_at",
    );
    admin["read_only"] = json!(item["source_type"] != "MANUAL");
    admin["item"] = item;
    if admin["enabled"].is_null() {
        admin["enabled"] = json!(true)
    }
    Ok(admin)
}
pub(super) fn create_event(mut v: Value, id: &str, actor: &str, old: &Value) -> Result<Value> {
    let now = timestamp();
    v["id"] = json!(id);
    v["version"] = json!(
        old["version"]
            .as_i64()
            .unwrap_or(-1)
            .checked_add(1)
            .ok_or_else(stale)?
    );
    v["updated_by"] = json!(actor);
    v["updated_at"] = now.clone();
    v["created_at"] = old.get("created_at").cloned().unwrap_or(now);
    v["created_by"] = old.get("created_by").cloned().unwrap_or(json!(actor));
    Ok(v)
}
fn broadcast_item(row: &Value) -> Value {
    let keys = if row["enabled"] == true {
        "id game source_type title category subtype start_date end_date start_at end_at time_zone"
    } else {
        "id game"
    };
    let mut item = fields(&row["item"], keys);
    item["enabled"] = row["enabled"].clone();
    item
}

#[test]
fn calendar_broadcast_only_exports_schedule_and_explicit_tombstones() {
    let mut row = json!({"enabled":true,"created_by":"private","item":{
        "id":"x","game":"如鸢","title":"公开","description":"internal","source_url":"url"
    }});
    let item = broadcast_item(&row);
    assert_eq!(item["title"], "公开");
    for field in ["description", "source_url", "created_by"] {
        assert!(item.get(field).is_none());
    }
    row["enabled"] = json!(false);
    assert_eq!(broadcast_item(&row), json!({"id":"x","game":"如鸢","enabled":false}));
}

impl Catalogs {
    pub(super) async fn broadcast_snapshot(&self) -> Result<Value> {
        let items: Vec<_> = self.events(None).await?.iter().map(broadcast_item).collect();
        Ok(json!({"generated_at":Utc::now(),"complete":true,"items":items}))
    }

    async fn events(&self, g: Option<&str>) -> Result<Vec<Value>> {
        if let Some(game) = g {
            validate_game(game)?
        }
        let mut q = doc! {};
        if let Some(game) = g {
            q.insert("game", game);
        }
        let mut rows = self
            .list(EVENTS, q.clone(), doc! {})
            .await?
            .iter()
            .map(manual)
            .collect::<Result<Vec<_>>>()?;
        q.insert("hidden", doc! {"$ne":true});
        q.insert("enabled", doc! {"$ne":false});
        for p in self.list("recruitment_catalog", q, doc! {}).await? {
            let (Some(a), Some(b)) = (codes::day(&p["start_date"]), codes::day(&p["end_date"]))
            else {
                continue;
            };
            if a > b {
                continue;
            }
            let mut names = vec![];
            if matches!(s(&p["up_status"]), "verified" | "partial") {
                for x in array(&p["up_agents"]) {
                    let n = s(&x["name"]).trim();
                    if x["active"] != false
                        && !s(&x["operator_id"]).trim().is_empty()
                        && !n.is_empty()
                        && !names.contains(&n)
                    {
                        names.push(n)
                    }
                }
            }
            rows.push(manual(&json!({"id":format!("recruitment:{}",s(&p["id"])),"source_type":"RECRUITMENT_POOL","source_ref":p["id"],"game":p["game"],"title":p["name"],"category":"RECRUITMENT","start_date":a,"end_date":b,"source_url":p["source_url"],"pool_type":p["pool_type"],"up_agent_names":names,"source_note":p["source_note"],"updated_by":p["updated_by"],"updated_at":p["updated_at"]}))?)
        }
        for l in self
            .list(
                LEVEL,
                doc! {"status":"ACTIVE","catOne":{"$in":["活动","地宫","洞窟","家具","白鹄"]}},
                doc! {},
            )
            .await?
        {
            let sub = match s(&l["cat_one"]) {
                "活动" => "LARGE_EVENT",
                "地宫" => "UNDERGROUND",
                "白鹄" => "WHITE_PIGEON",
                _ => "TRIAL_CAVE",
            };
            let mut schedules = array(&l["calendar_schedules"]).to_vec();
            let key = s(&l["level_key"]);
            if schedules.is_empty() && sub == "WHITE_PIGEON" {
                for game in ["代号鸢", "如鸢"] {
                    if g.is_some_and(|v| v != game) {
                        continue;
                    }
                    if let Some((a, Some(b))) = codes::level_window(&l, game)
                        && b.len() == 10
                    {
                        schedules.push(json!({"game":game,"start_date":a,"end_date":b,"start_time":"05:00","end_time":"04:59"}))
                    }
                }
            }
            for mut x in schedules {
                let game = s(&x["game"]);
                if g.is_some_and(|v| v != game)
                    || rows.iter().any(|r| {
                        let i = &r["item"];
                        i["source_type"] == "MANUAL"
                            && i["game"] == game
                            && codes::title(s(&i["title"])) == codes::title(s(&l["name"]))
                            && overlap(i, s(&x["start_date"]), s(&x["end_date"]))
                    })
                {
                    continue;
                }
                x["id"] = json!(format!("level:{game}:{key}"));
                x["title"] = l["name"].clone();
                x["source_type"] = json!("LEVEL");
                x["source_ref"] = json!(key);
                x["category"] = json!("ACTIVITY");
                x["updated_at"] = l["updated_at"].clone();
                x["updated_by"] = l["updated_by"].clone();
                if x["subtype"].is_null() {
                    x["subtype"] = json!(sub)
                }
                rows.push(manual(&x)?)
            }
        }
        rows.sort_by(|x, y| {
            ["start_date", "start_time", "id"]
                .iter()
                .map(|k| s(&x["item"][*k]))
                .cmp(
                    ["start_date", "start_time", "id"]
                        .iter()
                        .map(|k| s(&y["item"][*k])),
                )
        });
        Ok(rows)
    }
    pub(super) async fn calendar(&self, c: Command) -> Result<Value> {
        match c.op {
            Events | AdminEvents => {
                let from = c.param("from").unwrap_or("");
                let to = c.param("to").unwrap_or("");
                for d in [from, to] {
                    if !d.is_empty() {
                        date(d)?;
                    }
                }
                if !to.is_empty() && from > to {
                    return Err(invalid("from不能晚于to"));
                }
                let cats: Vec<_> = c
                    .param("category")
                    .into_iter()
                    .flat_map(|t| t.split(','))
                    .map(str::trim)
                    .collect();
                if cats.iter().any(|k| !category(k)) {
                    return Err(invalid("不支持的活动类别"));
                }
                let enabled = if c.op == Events {
                    Some(true)
                } else {
                    match c.param("enabled").unwrap_or("").to_lowercase().as_str() {
                        "" => None,
                        "true" | "on" | "yes" | "1" => Some(true),
                        "false" | "off" | "no" | "0" => Some(false),
                        _ => return Err(invalid("enabled 不正确")),
                    }
                };
                let search = c.param("search").unwrap_or("").trim().to_lowercase();
                let rows: Vec<_> = self
                    .events(c.param("game"))
                    .await?
                    .into_iter()
                    .filter(|r| {
                        let i = &r["item"];
                        enabled.is_none_or(|e| r["enabled"] == e)
                            && overlap(i, from, to)
                            && (cats.is_empty() || cats.contains(&s(&i["category"])))
                            && (c.op == Events || s(&i["title"]).to_lowercase().contains(&search))
                    })
                    .map(|v| if c.op == Events { v["item"].clone() } else { v })
                    .collect();
                Ok(json!({"items":rows}))
            }
            NewEvent | EditEvent => {
                let v = event_body(&c.body)?;
                let old = if c.op == NewEvent {
                    if !c.body["expected_version"].is_null() {
                        return Err(invalid("新建活动不接受expected_version"));
                    }
                    Value::Null
                } else {
                    if c.id.starts_with("level:") || c.id.starts_with("recruitment:") {
                        return Err(invalid("派生项只读"));
                    }
                    let old = self
                        .one(EVENTS, doc! {"_id":&c.id})
                        .await?
                        .ok_or_else(missing)?;
                    if c.body["expected_version"]
                        .as_i64()
                        .is_none_or(|x| x < 0 || old["version"] != x)
                    {
                        return Err(stale());
                    }
                    old
                };
                let id = if c.op == NewEvent {
                    format!("evt_{}", Uuid::new_v4())
                } else {
                    c.id
                };
                let v = create_event(v, &id, &c.actor, &old)?;
                self.save(EVENTS, "ActivityCalendarEvent", &v, old["version"].as_i64())
                    .await
                    .map_err(|e| if e.0 == 409 { stale() } else { e })?;
                manual(&v)
            }
            ExportEvents | EventPreview | EventCommit | ClassPreview | ClassCommit => {
                self.exchange(c).await
            }
            Rewards | CopyRewards | EditRewards | SaveRewards | PreviewRewards => {
                self.rewards(c).await
            }
            _ => self.personal(c).await,
        }
    }
    pub(super) async fn open_calendar(
        &self,
        g: &yuanhub_application::openapi::upload::Grant,
        events: bool,
        mut query: std::collections::HashMap<String, String>,
    ) -> Result<Value> {
        let mut tx = self.begin().await?;
        let game = self.account(&g.user, &g.account, Some(&mut tx)).await?;
        if events {
            let items = self
                .events(Some(&game))
                .await?
                .into_iter()
                .filter(|r| r["enabled"] == true)
                .map(|r| r["item"].clone())
                .collect::<Vec<_>>();
            tx.commit_transaction().await.map_err(mongo)?;
            return Ok(
                json!({"account_id":g.account,"game":game,"generated_at":Utc::now(),"items":items}),
            );
        }
        let include = match query
            .get("include_completed")
            .map(|s| s.trim().to_ascii_lowercase())
            .as_deref()
        {
            None | Some("" | "false" | "off" | "no" | "0") => false,
            Some("true" | "on" | "yes" | "1") => true,
            _ => return Err(invalid("include_completed 不正确")),
        };
        let parse = |k: &str| {
            query
                .get(k)
                .filter(|s| !s.is_empty())
                .map(|s| date(s))
                .transpose()
        };
        let from = parse("from")?.unwrap_or_else(today);
        let to = parse("to")?.unwrap_or(from + Duration::days(30));
        query.insert("from".into(), from.to_string());
        query.insert("to".into(), to.to_string());
        let c = Command {
            op: Subscriptions,
            actor: g.user.clone(),
            id: String::new(),
            query,
            body: Value::Null,
            file: None,
        };
        let (v, _) = self
            .subscriptions(180, &c, owner_filter(&g.user, &g.account), &game, &mut tx)
            .await?;
        tx.commit_transaction().await.map_err(mongo)?;
        let items=array(&v["items"]).iter().filter(|v|!v["item"].is_null()&&(include||v["completed"]!=true)).map(|v|{
            let i=&v["item"];
            json!({"event_id":v["event_id"],"title":i["title"],"category":i["category"],"game":i["game"],"start_date":i["start_date"],"end_date":i["end_date"],"start_time":i["start_time"],"end_time":i["end_time"],"time_zone":i["time_zone"],"subscribed":v["subscribed"],"completed":v["completed"]})
        }).collect::<Vec<_>>();
        Ok(
            json!({"account_id":g.account,"generated_at":Utc::now(),"window":{"from":from,"to":to},"items":items}),
        )
    }
    async fn personal(&self, c: Command) -> Result<Value> {
        let private = matches!(
            c.op,
            PrivateItems | PrivateItem | NewPrivate | EditPrivate | DeletePrivate
        );
        let writing = matches!(
            c.op,
            NewPrivate | EditPrivate | DeletePrivate | Subscribe | Completion | Progress | Collect
        );
        let a = if writing && c.op != DeletePrivate {
            c.body["account_id"].as_str()
        } else {
            c.param("account_id")
        }
        .filter(|x| !x.trim().is_empty() && len(x) <= 128)
        .ok_or_else(|| invalid("account_id 不正确"))?;
        let mut tx = self.begin().await?;
        let g = self.account(&c.actor, a, Some(&mut tx)).await?;
        let owner = owner_filter(&c.actor, a);
        if writing {
            self.fence(&owner, &g, &mut tx).await?
        }
        let (v, changed) = if private {
            self.private(&c, owner, &g, &mut tx).await?
        } else {
            self.subscriptions(100, &c, owner, &g, &mut tx).await?
        };
        tx.commit_transaction().await.map_err(mongo)?;
        if changed {
            self.accounts
                .publish(
                    &c.actor,
                    a,
                    if private {
                        "calendar_private_items_changed"
                    } else {
                        "calendar_subscriptions_changed"
                    },
                    &Uuid::new_v4().to_string(),
                    json!({"origin":c.param("@origin"),"account_id":a}),
                )
                .await
        }
        Ok(v)
    }
    async fn private(
        &self,
        c: &Command,
        mut q: Document,
        g: &str,
        tx: &mut ClientSession,
    ) -> Result<(Value, bool)> {
        q.insert("game", g);
        let b = &c.body;
        let conflict = || {
            err(
                409,
                "private_item_conflict",
                "事项或账号已变化，请读取最新内容后重试",
            )
        };
        if c.op == PrivateItems {
            let from = date(c.param("from").unwrap_or(""))?;
            let to = date(c.param("to").unwrap_or(""))?;
            if !(0..100).contains(&(to - from).num_days()) {
                return Err(invalid("私人事项日期范围须在100天以内"));
            }
            let mut out = vec![];
            let first = local_midnight(&from.to_string())?;
            q.insert("date", doc! {"$lte":local_midnight(&to.to_string())?});
            q.insert(
                "$or",
                vec![
                    doc! {"recurrence":"MONTHLY"},
                    doc! {"endDate":{"$gte":first}},
                    doc! {"endDate":null,"date":{"$gte":first}},
                ],
            );
            let mut cursor = self
                .rows(PRIVATE)
                .find(q)
                .sort(doc! {"date":1,"time":1,"_id":1})
                .limit(1001)
                .await
                .map_err(mongo)?;
            let mut count = 0;
            while cursor.advance().await.map_err(mongo)? {
                count += 1;
                if count > 1000 {
                    return Err(invalid("当前范围私人事项超过1000条，请缩小日期范围"));
                }
                let mut r = read(cursor.deserialize_current().map_err(|_| storage())?)?;
                normalize_private(&mut r)?;
                let start = date(s(&r["date"]))?;
                let last = date(s(&r["end_date"]))?;
                if start > to {
                    continue;
                }
                if r["recurrence"] == "MONTHLY" {
                    let mut m = to.with_day(1).ok_or_else(storage)?;
                    let first_month = start.with_day(1).ok_or_else(storage)?;
                    while m >= first_month {
                        let d = month_date(start, m);
                        if d + (last - start) < from {
                            break;
                        }
                        if d <= to && !array(&r["excluded_dates"]).contains(&json!(d)) {
                            out.push(private_response(&r, Some(d))?)
                        }
                        if out.len() > 1000 {
                            return Err(invalid("当前范围私人事项超过1000条，请缩小日期范围"));
                        }
                        m = m
                            .checked_sub_months(chrono::Months::new(1))
                            .ok_or_else(storage)?
                    }
                } else if last >= from {
                    out.push(private_response(&r, None)?)
                }
                if out.len() > 1000 {
                    return Err(invalid("当前范围私人事项超过1000条，请缩小日期范围"));
                }
            }
            out.sort_by(|x, y| {
                ["date", "time", "id"]
                    .iter()
                    .map(|k| s(&x[*k]))
                    .cmp(["date", "time", "id"].iter().map(|k| s(&y[*k])))
            });
            return Ok((json!({"items":out}), false));
        }
        let mut v = if c.op == NewPrivate {
            json!({"id":format!("pci_{}",Uuid::new_v4()),"user_id":c.actor,"account_id":b["account_id"],"game":g,"created_at":timestamp(),"excluded_dates":[]})
        } else {
            if !c
                .id
                .strip_prefix("pci_")
                .is_some_and(|id| Uuid::parse_str(id).is_ok_and(|v| v.to_string() == id))
            {
                return Err(err(404, "private_item_not_found", "私人事项不存在"));
            }
            q.insert("_id", &c.id);
            self.in_tx(PRIVATE, q.clone(), tx)
                .await?
                .ok_or_else(|| err(404, "private_item_not_found", "私人事项不存在"))?
        };
        normalize_private(&mut v)?;
        if c.op == PrivateItem {
            return Ok((private_response(&v, None)?, false));
        }
        if c.op != NewPrivate {
            let expected = if c.op == DeletePrivate {
                c.param("expected_version")
                    .and_then(|x| x.parse::<i64>().ok())
            } else {
                b["expected_version"].as_i64()
            };
            if expected.is_none_or(|x| x < 0 || x == i64::MAX || v["version"] != x) {
                return Err(conflict());
            }
        }
        if c.op == DeletePrivate {
            if let Some(d) = c.param("occurrence_date") {
                let day = date(d)?;
                let start = date(s(&v["date"]))?;
                if v["recurrence"] != "MONTHLY"
                    || day < start
                    || month_date(start, day) != day
                    || array(&v["excluded_dates"]).contains(&json!(day))
                {
                    return Err(invalid("该期私人事项不存在"));
                }
                v["excluded_dates"]
                    .as_array_mut()
                    .ok_or_else(storage)?
                    .push(json!(day))
            } else {
                q.insert("version", v["version"].as_i64().ok_or_else(storage)?);
                if self
                    .rows(PRIVATE)
                    .delete_one(q)
                    .session(tx)
                    .await
                    .map_err(mongo)?
                    .deleted_count
                    != 1
                {
                    return Err(conflict());
                }
                return Ok((json!(true), true));
            }
        } else {
            only(
                b,
                "account_id title date start_date end_date time note reminder_on reminder_days_before recurrence expected_version",
            )?;
            if c.op == NewPrivate && b.get("expected_version").is_some() {
                return Err(invalid("新建不接受expected_version"));
            }
            let range = b.get("start_date").is_some() || b.get("end_date").is_some();
            let start = date(s(&b[if range { "start_date" } else { "date" }]))?;
            let end = if range {
                date(s(&b["end_date"]))?
            } else {
                if v["date"] != v["end_date"] {
                    return Err(invalid(
                        "多日事项请使用start_date/end_date编辑，原区间已保留",
                    ));
                }
                start
            };
            if end < start || b.get("date").is_some_and(|d| d != &json!(start)) {
                return Err(invalid("日期范围不正确"));
            }
            v["date"] = json!(start);
            v["end_date"] = json!(end);
            v["title"] = json!(s(&b["title"]).trim());
            for k in [
                "time",
                "note",
                "recurrence",
                "reminder_days_before",
                "reminder_on",
            ] {
                if b.get(k).is_some() {
                    v[k] = b[k].clone()
                }
            }
            event_time(&v["date"], &v["time"], &json!("Asia/Shanghai"))?;
            if !(1..=100).contains(&len(s(&v["title"])))
                || !v["note"].is_string()
                || len(s(&v["note"])) > 1000
                || !matches!(s(&v["recurrence"]), "NONE" | "MONTHLY")
                || !matches!(v["reminder_days_before"].as_i64(), Some(0 | 1))
                || !v["reminder_on"].is_null() && !matches!(s(&v["reminder_on"]), "START" | "END")
            {
                return Err(invalid("标题、说明或提醒不正确"));
            }
        }
        v["updated_at"] = timestamp();
        v["version"] = json!(v["version"].as_i64().unwrap_or(-1) + 1);
        self.versioned(PRIVATE, "CalendarPrivateItem", &v, q, tx)
            .await?;
        Ok((
            if c.op == DeletePrivate {
                json!(true)
            } else {
                private_response(&v, None)?
            },
            true,
        ))
    }
}
fn normalize_private(v: &mut Value) -> Result<()> {
    for (k, d) in [
        ("recurrence", json!("NONE")),
        ("reminder_days_before", json!(0)),
        ("note", json!("")),
        ("excluded_dates", json!([])),
    ] {
        if v[k].is_null() {
            v[k] = d
        }
    }
    v["date"] = local_day(&v["date"])?;
    v["end_date"] = if v["end_date"].is_null() {
        v["date"].clone()
    } else {
        local_day(&v["end_date"])?
    };
    if let Some(ex) = v["excluded_dates"].as_array_mut() {
        for d in ex {
            *d = local_day(d)?
        }
    }
    Ok(())
}
fn private_response(v: &Value, d: Option<NaiveDate>) -> Result<Value> {
    let a = date(s(&v["date"]))?;
    let b = date(s(&v["end_date"]))?;
    let start = d.unwrap_or(a);
    let mut r = fields(
        v,
        "id account_id game title date time note version created_at updated_at reminder_on reminder_days_before recurrence",
    );
    r["time_zone"] = json!("Asia/Shanghai");
    r["date"] = json!(start);
    r["start_date"] = json!(start);
    r["end_date"] = json!((start + (b - a)).min(date("9999-12-31")?));
    r["series_start_date"] = json!(a);
    r["series_end_date"] = json!(b);
    r["occurrence_date"] = json!(d);
    Ok(r)
}
