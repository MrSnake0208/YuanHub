use super::*;
use chrono::Utc;
use training::{Action::*, Catalog, SNAP, WORK, bad, conflict, daily, lifecycle, revision, run};
mod execution;
mod workspace;

pub(in crate::catalogs) const WORKSPACE: &str = "operator_training_workspace";
pub(in crate::catalogs) const RESERVE: &str = "operator_reserve_workspaces";
pub(in crate::catalogs) const RECEIPTS: &str = "operator_training_receipts";
pub(in crate::catalogs) const SCHEDULE: &str = "operator_stamina_schedule";
pub(in crate::catalogs) const TASKS: &str = "operator_daily_tasks";
pub(in crate::catalogs) const MIGRATIONS: &str = "operator_planner_import";
const TEMPLATES: &str = "operator_custom_spend_templates";
fn spring_id(id: &str) -> Bson {
    mongodb::bson::oid::ObjectId::parse_str(id)
        .map(Bson::ObjectId)
        .unwrap_or_else(|_| id.into())
}
fn owner(c: &Training) -> Document {
    owner_filter(&c.user, &c.account)
}
fn scope(c: &Training, plan: &str) -> Document {
    let mut q = owner(c);
    if !plan.is_empty() {
        q.insert("planId", plan);
    }
    q
}
fn row_id(c: &Training, plan: &str) -> String {
    let id = format!("{}:{}", c.user, c.account);
    if plan.is_empty() {
        id
    } else {
        format!("{id}:{plan}")
    }
}
fn payload(v: &Value) -> Result<Value> {
    let data: Value = serde_json::from_str(s(&v["payload_json"])).map_err(discard)?;
    if !data.is_object() {
        return Err(storage());
    }
    Ok(data)
}
fn version(v: &Value) -> Result<i64> {
    if v.is_null() {
        return Ok(0);
    }
    v["revision"]
        .as_i64()
        .filter(|n| *n >= 0)
        .ok_or_else(storage)
}
fn stale(c: &Training) -> Error {
    match c.action {
        SaveReserve => err(
            409,
            "reserve_workspace_revision_conflict",
            "方案已更新，请先读回比较",
        ),
        SaveTemplates => err(
            409,
            "custom_spend_templates_revision_conflict",
            "常用支出已在另一设备更新，请读取最新配置后重试",
        ),
        SaveSchedule => conflict(SNAP),
        action if action.daily() => daily::stale(),
        action if action.execution() => run::changed(),
        _ => conflict(WORK),
    }
}
struct Output {
    data: Value,
    events: Vec<(&'static str, Value)>,
}
impl Output {
    fn new(data: Value) -> Self {
        Self {
            data,
            events: vec![],
        }
    }
    fn event(mut self, name: &'static str, value: Value) -> Self {
        self.events.push((name, value));
        self
    }
    fn notify(mut self, table: &'static str, plan: Option<&str>, data: &Value) -> Self {
        self.events
            .push((table, json!({"revision":data["revision"],"plan_id":plan})));
        self
    }
}
impl Catalogs {
    pub(super) async fn training_request(&self, c: &Training) -> Result<Value> {
        if c.user.is_empty() {
            return Err(err(401, "unauthorized", "请先登录"));
        }
        if c.action == Review {
            return self.review_accounts(c).await;
        }
        if c.action == ImportLocal {
            self.account(&c.user, &c.account, None).await?;
            if let Some(data) = self.previous_import(c).await? {
                return Ok(data);
            }
        }
        let operators = matches!(
            c.action,
            SaveWorkspace | SaveSchedule | ImportLocal | Remove
        ) || c.action == Transition && c.body["action"] != "pause";
        let items = matches!(c.action, SaveTemplates | SaveSchedule | ImportLocal)
            || c.action == Transition && c.body["action"] != "pause";
        if operators || items {
            if c.action != SaveTemplates {
                self.account(&c.user, &c.account, None).await?;
            }
            if operators {
                self.ensure_operators().await?;
            }
            if items {
                self.ensure_items().await.map_err(discard)?;
            }
        }
        let tries = if c.action.execution() && c.action.writes() {
            4
        } else {
            1
        };
        for _ in 0..tries {
            let mut tx = self.begin().await?;
            let result: Result<Output> = async {
                let out = self.training_tx(c, operators, items, &mut tx).await?;
                tx.commit_transaction().await.map_err(mongo)?;
                Ok(out)
            }
            .await;
            match result {
                Ok(out) => {
                    for (kind, mut data) in out.events {
                        data["account_id"] = json!(c.account);
                        self.accounts
                            .publish(&c.user, &c.account, kind, &Uuid::new_v4().to_string(), data)
                            .await;
                    }
                    return Ok(out.data);
                }
                Err(e) => {
                    drop(tx);
                    if c.action == ImportLocal
                        && e.0 == 409
                        && let Some(data) = self.previous_import(c).await?
                    {
                        return Ok(data);
                    }
                    if !matches!(s(&e.1["code"]), "duplicate" | "conflict") {
                        return Err(e);
                    }
                }
            }
        }
        Err(stale(c))
    }
    async fn training_tx(
        &self,
        c: &Training,
        operators: bool,
        items: bool,
        tx: &mut Tx,
    ) -> Result<Output> {
        let today = training::today();
        let change = if c.action.daily() {
            Some(daily::Change::parse(c.action, &c.body, &c.date, &today)?)
        } else {
            None
        };
        let game = if matches!(c.action, Templates | SaveTemplates) {
            String::new()
        } else {
            self.account(&c.user, &c.account, Some(tx)).await?
        };
        if c.action.execution() {
            return self.execution(c, &game, tx).await.map(Output::new);
        }
        if c.action.writes() && !matches!(c.action, SaveTemplates) {
            self.fence(&owner(c), &game, tx).await?;
        }
        if let Some(change) = change {
            return self.daily_tasks(c, change, tx).await;
        }
        let mut cat = Catalog::default();
        if operators {
            let mut rows = self
                .rows(CATALOG)
                .find(doc! {})
                .projection(doc! {"operatorId":1,"rarity":1,"spOf":1})
                .session(&mut *tx)
                .await
                .map_err(mongo)?;
            while let Some(row) = rows.next(&mut *tx).await {
                let row = read(row.map_err(mongo)?)?;
                let id = row["operator_id"].as_str().ok_or_else(storage)?;
                if !row["rarity"].is_i64() || cat.operators.insert(id.to_owned(), row).is_some() {
                    return Err(storage());
                }
            }
        }
        if items {
            let mut rows = self
                .rows("entity_catalog")
                .find(doc! {"entityType":"item"})
                .projection(doc! {"entityId":1})
                .session(&mut *tx)
                .await
                .map_err(mongo)?;
            while let Some(row) = rows.next(&mut *tx).await {
                cat.items.insert(
                    row.map_err(mongo)?
                        .get_str("entityId")
                        .map_err(discard)?
                        .to_owned(),
                );
            }
        }
        match c.action {
            Templates | SaveTemplates | Reserve | SaveReserve => {
                self.settings(c, &game, &cat, tx).await
            }
            _ => self.planner(c, &cat, &today, tx).await,
        }
    }
    async fn settings(
        &self,
        c: &Training,
        game: &str,
        cat: &Catalog,
        tx: &mut Tx,
    ) -> Result<Output> {
        let templates = matches!(c.action, Templates | SaveTemplates);
        let (table, mut query) = if templates {
            (TEMPLATES, doc! {"_id":spring_id(&c.user)})
        } else {
            (RESERVE, owner(c))
        };
        let old = self
            .in_tx(table, query.clone(), tx)
            .await?
            .unwrap_or_default();
        let snapshot = if templates || old.is_null() {
            game
        } else {
            old["game_snapshot"].as_str().ok_or_else(storage)?
        };
        if !c.action.writes() && old.is_null() {
            return Ok(Output::new(if templates {
                json!({"schema_version":1,"revision":0,"updated_at":null,"templates":[]})
            } else {
                json!({"schema_version":1,"account_id":c.account,"game_snapshot":game,"read_only":false,"revision":0,"updated_at":null,"active_plan_id":null,"plans":[]})
            }));
        }
        let mut rev = version(&old)?;
        let mut time = old["updated_at"].clone();
        let mut data = if c.action.writes() {
            let data = if templates {
                training::templates(c.body.clone(), cat)?
            } else {
                training::reserve(c.body.clone())?
            };
            if snapshot != game {
                return Err(err(
                    409,
                    "reserve_workspace_game_changed",
                    "旧游戏方案仅可查看，请新建对应游戏账号继续",
                ));
            }
            if c.body["expected_revision"] != rev {
                return Err(stale(c));
            }
            if !templates {
                query.insert("_id", row_id(c, ""));
                query.insert("gameSnapshot", game);
            }
            let now = DateTime::now();
            self.save_json(table, query, rev, &data, now, tx).await?;
            time = stamp(now)?;
            rev += 1;
            data
        } else {
            payload(&old)?
        };
        if !templates {
            data["account_id"] = json!(c.account);
            data["game_snapshot"] = json!(snapshot);
            data["read_only"] = json!(snapshot != game);
        }
        data["revision"] = json!(rev);
        data["updated_at"] = time;
        let mut out = Output::new(data);
        if c.action == SaveReserve {
            out = out.event("operator_reserve_workspace", json!({"revision":rev}));
        }
        Ok(out)
    }
    async fn save_json(
        &self,
        table: &str,
        mut query: Document,
        expected: i64,
        data: &Value,
        now: DateTime,
        tx: &mut Tx,
    ) -> Result<()> {
        let set = doc! {"payloadJson":data.to_string(),"revision":expected.checked_add(1).ok_or_else(storage)?,"updatedAt":now};
        if expected == 0 {
            query.remove("$expr");
            if table == TEMPLATES {
                query.insert(
                    "_class",
                    "com.lhs.share.hub.repository.entity.OperatorCustomSpendTemplates",
                );
            }
            query.extend(set);
            self.rows(table)
                .insert_one(query)
                .session(tx)
                .await
                .map_err(mongo)?;
        } else {
            query.insert("revision", expected);
            if self
                .rows(table)
                .update_one(query, doc! {"$set":set})
                .session(tx)
                .await
                .map_err(mongo)?
                .matched_count
                != 1
            {
                return Err(if table == SCHEDULE {
                    conflict(SNAP)
                } else {
                    err(409, "conflict", "版本冲突")
                });
            }
        }
        Ok(())
    }
    async fn tasks(&self, c: &Training, date: &str, tx: &mut Tx) -> Result<daily::Tasks> {
        let Some(old) = self.in_tx(TASKS, task_key(c, date), tx).await? else {
            return Ok(Default::default());
        };
        serde_json::from_value(old).map_err(discard)
    }
    async fn daily_tasks(
        &self,
        c: &Training,
        change: daily::Change,
        tx: &mut Tx,
    ) -> Result<Output> {
        let w = self.load_plan(c, "", tx).await?;
        if c.action.writes() && w["active_plan_id"] != c.plan {
            return Err(daily::conflict_task("当前清单已切换，请刷新后重试"));
        }
        let i = training::plan_index(&w, &c.plan)?;
        let snapshot = self.load_plan(c, &c.plan, tx).await?;
        let source = daily::source(&snapshot, &c.date, &w["plans"][i])?;
        let mut state = self.tasks(c, &c.date, tx).await?;
        let prev = state.version;
        let changed = state.change(change, &source, &c.id)?;
        let mut out = Output::new(state.response(&c.account, &c.plan, &c.date, source));
        if changed {
            let mut q = task_key(c, &c.date);
            let mut row = write(&json!(state), "OperatorDailyTasks")?;
            row.insert("updatedAt", DateTime::now());
            if prev == 0 {
                q.remove("$expr");
                row.extend(q);
                self.rows(TASKS)
                    .insert_one(row)
                    .session(tx)
                    .await
                    .map_err(mongo)?;
            } else {
                q.insert("version", prev);
                row.remove("_class");
                let reserve = c.action == Supplement || c.body["source"] == "reserve";
                if reserve {
                    for key in ["tasks", "scheduleAdopted", "stage624"] {
                        row.remove(key);
                    }
                } else {
                    row.remove("reserveTasks");
                }
                let clear = !reserve && !row.contains_key("stage624");
                let mut update = doc! {"$set":row};
                if clear {
                    update.insert("$unset", doc! {"stage624":""});
                }
                if self
                    .rows(TASKS)
                    .update_one(q, update)
                    .session(tx)
                    .await
                    .map_err(mongo)?
                    .matched_count
                    != 1
                {
                    return Err(daily::stale());
                }
            }
            out = out.event(
                "operator_training_tasks",
                json!({"plan_id":c.plan,"date":c.date}),
            );
        }
        Ok(out)
    }
}
fn task_key(c: &Training, date: &str) -> Document {
    let mut q = scope(c, &c.plan);
    q.insert("_id", profiles::key(&[&c.user, &c.account, &c.plan, date]));
    q.insert("date", date);
    q
}
fn stamp(now: DateTime) -> Result<Value> {
    Ok(json!(
        chrono::DateTime::from_timestamp_millis(now.timestamp_millis()).ok_or_else(storage)?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn daily_task_wire_and_storage_are_distinct() {
        let v = read(
            doc! {"version":1_i64,"tasks":[{"_id":"fh-1","groupId":"fh","stageLevel":1,"count":2}]},
        )
        .unwrap();
        let tasks: daily::Tasks = serde_json::from_value(v).unwrap();
        let data = json!(tasks);
        assert_eq!(data["tasks"][0]["completed_count"], 0);
        assert_eq!(data["schedule_adopted"], true);
        let doc = write(&data, "OperatorDailyTasks").unwrap();
        assert_eq!(doc.get_i64("version").unwrap(), 1);
        assert_eq!(
            doc.get_array("tasks").unwrap()[0]
                .as_document()
                .unwrap()
                .get_str("_id")
                .unwrap(),
            "fh-1"
        );
        assert!(matches!(
            spring_id("0123456789abcdef01234567"),
            Bson::ObjectId(_)
        ));
    }
}
