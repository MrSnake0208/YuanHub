use super::*;
use training::{allowed, plan_index};
fn migration(c: &Training) -> Result<(&str, Document)> {
    allowed(&c.body, "migration_id workspace schedules")?;
    let id = s(&c.body["migration_id"]);
    if !(1..=128).contains(&len(id)) {
        return Err(bad(
            "migration_id",
            "migration_id must contain 1..128 characters",
        ));
    }
    let mut q = owner(c);
    q.insert("migrationId", id);
    Ok((id, q))
}
fn replay(row: &Value, c: &Training) -> Result<Value> {
    let original: Value = serde_json::from_str(s(&row["request_json"])).map_err(discard)?;
    if original != c.body {
        return Err(conflict("training_workspace_migration_conflict"));
    }
    serde_json::from_str(s(&row["response_json"])).map_err(discard)
}
fn table(plan: &str) -> &'static str {
    if plan.is_empty() { WORKSPACE } else { SCHEDULE }
}
fn response(mut v: Value, c: &Training, plan: &str, rev: i64, time: Value) -> Value {
    v["account_id"] = json!(c.account);
    if !plan.is_empty() && rev == 0 {
        v["plan_id"] = json!(plan)
    }
    v["revision"] = json!(rev);
    v["updated_at"] = time;
    if !plan.is_empty() && rev != 0 {
        v["plan_id"] = json!(plan)
    }
    v
}
impl Catalogs {
    pub(super) async fn previous_import(&self, c: &Training) -> Result<Option<Value>> {
        let (_, q) = migration(c)?;
        self.rows(MIGRATIONS)
            .find_one(q)
            .await
            .map_err(mongo)?
            .map(|row| replay(&read(row)?, c))
            .transpose()
    }
    pub(super) async fn load_plan(&self, c: &Training, plan: &str, tx: &mut Tx) -> Result<Value> {
        let row = self
            .in_tx(table(plan), scope(c, plan), tx)
            .await?
            .unwrap_or_default();
        let v = if !row.is_null() {
            payload(&row)?
        } else if plan.is_empty() {
            training::empty_workspace()
        } else {
            training::empty_schedule()
        };
        Ok(response(
            v,
            c,
            plan,
            version(&row)?,
            row["updated_at"].clone(),
        ))
    }
    async fn persist_plan(
        &self,
        c: &Training,
        plan: &str,
        expected: i64,
        data: Value,
        tx: &mut Tx,
    ) -> Result<Value> {
        let mut q = scope(c, plan);
        q.insert("_id", row_id(c, plan));
        let now = DateTime::now();
        self.save_json(table(plan), q, expected, &data, now, tx)
            .await?;
        Ok(response(data, c, plan, expected + 1, stamp(now)?))
    }
    async fn put_workspace(
        &self,
        c: &Training,
        old: &Value,
        mut next: Value,
        expected: i64,
        tx: &mut Tx,
    ) -> Result<Value> {
        lifecycle::workspace_settings(old, &mut next)?;
        if version(old)? != expected {
            return Err(conflict(WORK));
        }
        self.persist_plan(c, "", expected, next, tx).await
    }
    async fn validate_plans(
        &self,
        c: &Training,
        old: &Value,
        v: &mut Value,
        today: &str,
        tx: &mut Tx,
    ) -> Result<()> {
        let mut snapshots = HashMap::new();
        let prior: HashMap<_, _> = array(&old["plans"])
            .iter()
            .map(|x| (s(&x["id"]), x))
            .collect();
        let ids: Vec<_> = array(&v["plans"])
            .iter()
            .filter(|p| {
                prior.get(s(&p["id"])).is_none_or(|old| {
                    ["status", "start_date", "paused_at"]
                        .iter()
                        .any(|k| old.get(*k) != p.get(*k))
                })
            })
            .map(|p| s(&p["id"]))
            .collect();
        if !ids.is_empty() {
            let mut q = owner(c);
            q.insert("planId", doc! {"$in":ids});
            let mut rows = self
                .rows(SCHEDULE)
                .find(q)
                .session(&mut *tx)
                .await
                .map_err(mongo)?;
            while let Some(row) = rows.next(&mut *tx).await {
                let row = read(row.map_err(mongo)?)?;
                snapshots.insert(s(&row["plan_id"]).to_owned(), payload(&row)?);
            }
        }
        lifecycle::check_plans(old, v, &snapshots, today)
    }
    async fn put_schedule(
        &self,
        c: &Training,
        plan: &str,
        b: &Value,
        mut next: Value,
        today: &str,
        tx: &mut Tx,
    ) -> Result<Value> {
        let old = self.load_plan(c, plan, tx).await?;
        let expected = revision(b, "expected_revision")?;
        if version(&old)? != expected {
            return Err(conflict(SNAP));
        }
        lifecycle::prepare(&old, &mut next, "", today)?;
        self.persist_plan(c, plan, expected, next, tx).await
    }
    pub(super) async fn planner(
        &self,
        c: &Training,
        cat: &Catalog,
        today: &str,
        tx: &mut Tx,
    ) -> Result<Output> {
        let (b, id) = (&c.body, c.plan.as_str());
        let w = self.load_plan(c, "", tx).await?;
        let mut annotation_changed = false;
        let result = match c.action {
            Workspace => return Ok(Output::new(w)),
            SaveWorkspace => {
                let mut next = training::workspace(b.clone(), cat)?;
                self.validate_plans(c, &w, &mut next, today, tx).await?;
                self.put_workspace(c, &w, next, revision(b, "expected_revision")?, tx)
                    .await?
            }
            Schedule | SaveSchedule => {
                let i = plan_index(&w, id)?;
                if c.action == Schedule {
                    return Ok(Output::new(self.load_plan(c, id, tx).await?));
                }
                let next = training::schedule(b.clone(), cat)?;
                lifecycle::check_schedule(&w["plans"][i], &next)?;
                let saved = self.put_schedule(c, id, b, next, today, tx).await?;
                let rev = saved["revision"].clone();
                return Ok(Output::new(saved).event(SCHEDULE, json!({"revision":rev,"plan_id":id})));
            }
            Transition => {
                let change = lifecycle::Transition::parse(b, cat)?;
                let old = self.load_plan(c, id, tx).await?;
                let keep = change.action == "pause" && self.tasks(c, today, tx).await?.keep();
                let mut next = w.clone();
                let payload = change.apply(&mut next, id, &old, keep, today)?;
                let snapshot = self.persist_plan(c, id, change.snap, payload, tx).await?;
                let saved = self.put_workspace(c, &w, next, change.work, tx).await?;
                json!({"workspace":saved,"snapshot":snapshot})
            }
            Remove => {
                cat.operator(&c.id)?;
                let mut next = w.clone();
                let graduate = lifecycle::remove(&mut next, b, id, &c.id)?;
                let saved = self
                    .put_workspace(c, &w, next, revision(b, "expected_revision")?, tx)
                    .await?;
                let mut response = json!({"workspace":saved});
                if let Some(expected) = graduate {
                    let mut q = owner(c);
                    q.insert("operatorId", &c.id);
                    let old = self
                        .in_tx(ANNOTATIONS, q.clone(), tx)
                        .await?
                        .unwrap_or_default();
                    if profile::revision(&old)? != expected {
                        return Err(conflict("annotation_revision_conflict"));
                    }
                    let patch = json!({"growth_state":"graduated","expected_revision":expected});
                    let (row, changed) = profile::annotate(&c.id, &old, &patch)?;
                    if changed {
                        self.write_subject_row(ANNOTATIONS, &q, &old, &row, tx)
                            .await?;
                        annotation_changed = true;
                    }
                    response["annotation"] = row;
                }
                response
            }
            ImportLocal => {
                let (key, q) = migration(c)?;
                if let Some(row) = self.in_tx(MIGRATIONS, q, tx).await? {
                    return Ok(Output::new(replay(&row, c)?));
                }
                let request = &b["workspace"];
                if !request.is_object() {
                    return Err(bad("workspace", "workspace is required"));
                }
                let mut next = training::workspace(request.clone(), cat)?;
                let mut schedules = vec![];
                for (key, x) in b["schedules"]
                    .as_object()
                    .ok_or_else(|| bad("schedules", "schedules must be a map"))?
                {
                    let idx = plan_index(&next, key)?;
                    if !x.is_object() {
                        return Err(bad("schedules", "Invalid schedule"));
                    }
                    schedules.push((key, idx, x, training::schedule(x.clone(), cat)?));
                }
                self.validate_plans(c, &w, &mut next, today, tx).await?;
                let saved = self
                    .put_workspace(c, &w, next, revision(request, "expected_revision")?, tx)
                    .await?;
                let mut snapshots = json!({});
                for (key, i, x, payload) in schedules {
                    lifecycle::check_schedule(&saved["plans"][i], &payload)?;
                    snapshots[key] = self.put_schedule(c, key, x, payload, today, tx).await?;
                }
                let time = Utc::now();
                let response = json!({"migration_id":key,"imported_at":time,"workspace":saved,"schedules":snapshots});
                let row = doc! {"_id":format!("{}:{key}",row_id(c,"")),"userId":&c.user,"accountId":&c.account,
                "migrationId":key,"requestJson":b.to_string(),"responseJson":response.to_string(),
                "importedAt":DateTime::from_millis(time.timestamp_millis()),"_class":"com.lhs.share.hub.repository.entity.OperatorPlannerImport"};
                self.rows(MIGRATIONS)
                    .insert_one(row)
                    .session(tx)
                    .await
                    .map_err(mongo)?;
                response
            }
            _ => return Err(storage()),
        };
        let work = if c.action == SaveWorkspace {
            &result
        } else {
            &result["workspace"]
        };
        let mut out = Output::new(Value::Null);
        if annotation_changed {
            out = out.event(
                ANNOTATIONS,
                json!({"operator_id":c.id,"revision":result["annotation"]["revision"]}),
            );
        }
        out = out.notify(WORKSPACE, None, work);
        if c.action == Transition {
            out = out.notify(SCHEDULE, Some(id), &result["snapshot"]);
        }
        if c.action == Remove && result.get("annotation").is_some() {
            out = out.notify(ANNOTATIONS, None, &result["annotation"]);
        }
        out.data = result;
        Ok(out)
    }
}
