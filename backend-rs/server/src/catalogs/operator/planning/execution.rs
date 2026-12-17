use super::*;
mod tool;
use run::{busy, changed, reserve_changed};

fn binding(code: u16, msg: &str) -> Error {
    err(code, "connection_binding", msg)
}
#[async_trait::async_trait]
impl TrainingConnection for Catalogs {
    type Tx = Tx;
    async fn bind_training(&self, c: &Training, connection: &str, tx: &mut Tx) -> Result<i64> {
        use yuanhub_application::{beta, consent};
        self.accounts
            .users
            .require_account(&c.user, Some("tools"))
            .await
            .map_err(|e| match e {
                consent::Error::Restricted => err(
                    409,
                    "account_confirmation_required",
                    "请先核对账号使用条件。",
                ),
                consent::Error::Purpose => err(
                    409,
                    "purpose_review_required",
                    "请先查看这项用途的最新说明。",
                ),
                _ => storage(),
            })?;
        self.accounts
            .beta
            .require_access(&c.user)
            .await
            .map_err(|e| match e {
                beta::Error::Refused(status, code, message) => err(status, code, message),
                _ => storage(),
            })?;
        let id = spring_id(connection);
        let q = doc! {"_id":id,"userId":&c.user,"$expr":{"$eq":["$userId",{"$literal":&c.user}]}};
        let projection = doc! {"accountId":1,"scope":1,"grantedScopes":1,"grantEvidence":1,"authorizationVersion":1};
        let row = self
            .rows("open_api_token")
            .find_one(q)
            .projection(projection)
            .session(&mut *tx)
            .await
            .map_err(mongo)?
            .ok_or_else(|| binding(404, "token 不存在"))?;
        if !row
            .get_array("scope")
            .is_ok_and(|a| a.iter().all(|x| matches!(x, Bson::Int32(_))))
            || !matches!(row.get("grantedScopes"), None | Some(Bson::Null))
                && !row
                    .get_array("grantedScopes")
                    .is_ok_and(|a| a.iter().all(|x| matches!(x, Bson::Int32(_))))
            || !matches!(
                row.get("authorizationVersion"),
                None | Some(Bson::Null | Bson::Int64(_))
            )
        {
            return Err(storage());
        }
        let token = read(row)?;
        let bound = token["account_id"].as_str().ok_or_else(storage)?;
        if bound != c.account {
            self.account(&c.user, bound, Some(tx)).await.map_err(|e| {
                if e.0 == 404 {
                    binding(404, "子账号不存在")
                } else {
                    e
                }
            })?;
            return Err(binding(403, "请重新选择执行连接"));
        }
        run::grant(&token).ok_or_else(|| binding(403, "请重新选择执行连接"))
    }
}
fn run_doc(v: &Value) -> Result<Document> {
    let stored = fields(
        v,
        "run_id status reserve_plan_id plan_name created_at updated_at entries open_batch",
    );
    let mut row = write(&stored, "OperatorTrainingRun")?;
    row.remove("_class");
    for (k, key) in [
        ("game_epoch", "gameEpoch"),
        ("authorization_version", "authorizationVersion"),
        ("reserve_revision", "reserveRevision"),
    ] {
        if !v[k].is_null() {
            row.insert(key, v[k].as_i64().ok_or_else(storage)?);
        }
    }
    for (k, key) in [
        ("connection_id", "connectionId"),
        ("last_execution_id", "lastExecutionId"),
    ] {
        if !v[k].is_null() {
            row.insert(key, v[k].as_str().ok_or_else(storage)?);
        }
    }
    Ok(row)
}
fn receipt_key(c: &Training, id: &str) -> Document {
    let mut q = owner(c);
    q.insert("_id", id);
    q
}
impl Catalogs {
    pub(super) async fn review_accounts(&self, c: &Training) -> Result<Value> {
        let q = doc! {"userId":&c.user,"$expr":{"$eq":["$userId",{"$literal":&c.user}]}};
        let mut pending = q.clone();
        pending.insert("trainingRun", doc! {"$ne":Bson::Null});
        let projection = doc! {"accountId":1,"gameSnapshot":1,"trainingRun.status":1,"trainingRun.openBatch":1,"trainingRun.lastExecutionId":1};
        let mut rows = self
            .rows(RESERVE)
            .find(pending)
            .projection(projection)
            .await
            .map_err(mongo)?;
        let mut active = HashMap::new();
        while rows.advance().await.map_err(mongo)? {
            let x = read(rows.deserialize_current().map_err(discard)?)?;
            let run = &x["training_run"];
            if run["status"] == "active"
                || !run["open_batch"].is_null()
                || !run["last_execution_id"].is_null()
            {
                active.insert(
                    x["account_id"].as_str().ok_or_else(storage)?.to_owned(),
                    x["game_snapshot"].clone(),
                );
            }
        }
        let mut out = vec![];
        if !active.is_empty() {
            let mut accounts = self
                .rows("sub_accounts")
                .find(q)
                .projection(doc! {"accountId":1,"game":1,"name":1})
                .sort(doc! {"createdAt":1})
                .await
                .map_err(mongo)?;
            while accounts.advance().await.map_err(mongo)? {
                let x = read(accounts.deserialize_current().map_err(discard)?)?;
                let game = x["game"].as_str().unwrap_or("代号鸢");
                let id = x["account_id"].as_str().ok_or_else(storage)?;
                if active.get(id).is_some_and(|g| g == game) {
                    out.push(
                        json!({"id":id,"name":x["name"].as_str().ok_or_else(storage)?,"game":game}),
                    );
                }
            }
        }
        Ok(Value::Array(out))
    }
    async fn game_epoch(&self, c: &Training, tx: &mut Tx) -> Result<i64> {
        let account = self
            .rows("sub_accounts")
            .find_one(owner(c))
            .projection(doc! {"gameChangedAt":1,"createdAt":1})
            .session(tx)
            .await
            .map_err(mongo)?
            .ok_or_else(changed)?;
        let key = if matches!(account.get("gameChangedAt"), None | Some(Bson::Null)) {
            "createdAt"
        } else {
            "gameChangedAt"
        };
        Ok(account
            .get_datetime(key)
            .map_err(discard)?
            .timestamp_millis())
    }
    async fn persist_run(&self, c: &Training, w: &Value, v: &Value, tx: &mut Tx) -> Result<()> {
        let mut q = owner(c);
        q.insert("_id", w["id"].as_str().ok_or_else(storage)?);
        q.insert("revision", version(w)?);
        let prev = if w["training_run_version"].is_null() {
            None
        } else {
            Some(w["training_run_version"].as_i64().ok_or_else(storage)?)
        };
        q.insert("trainingRunVersion", prev);
        let version = prev
            .unwrap_or_default()
            .checked_add(1)
            .ok_or_else(storage)?;
        let update = doc! {"$set":{"trainingRun":run_doc(v)?,"trainingRunVersion":version}};
        if self
            .rows(RESERVE)
            .update_one(q, update)
            .session(tx)
            .await
            .map_err(mongo)?
            .matched_count
            != 1
        {
            return Err(changed());
        }
        Ok(())
    }
    pub(super) async fn execution(&self, c: &Training, game: &str, tx: &mut Tx) -> Result<Value> {
        let b = &c.body;
        let entries = (c.action == Replace).then(|| run::entries(b)).transpose()?;
        let resolve = (c.action == Resolve)
            .then(|| run::resolution(b, &c.id))
            .transpose()?;
        let w = self.in_tx(RESERVE, owner(c), tx).await?.unwrap_or_default();
        let mut v = w["training_run"].clone();
        if let Some(rows) = v.get_mut("entries").and_then(Value::as_array_mut) {
            for x in rows {
                if !x.is_object() {
                    return Err(storage());
                }
                if x.get("completed_runs").is_none() {
                    x["completed_runs"] = json!(0);
                }
            }
        }
        let now = chrono::DateTime::from_timestamp_millis(Utc::now().timestamp_millis())
            .ok_or_else(storage)?;
        if let Some(entries) = entries {
            if w["revision"] != b["reserve_revision"] || w["game_snapshot"] != game {
                return Err(reserve_changed());
            }
            self.fence(&owner(c), game, tx).await?;
            let payload = payload(&w)?;
            let plan = array(&payload["plans"])
                .iter()
                .find(|p| p["id"] == b["reserve_plan_id"])
                .ok_or_else(reserve_changed)?;
            if !v["open_batch"].is_null() {
                return Err(busy());
            }
            let auth = if let Some(id) = b["connection_id"].as_str() {
                Some(self.bind_training(c, id, tx).await?)
            } else {
                None
            };
            v = json!({"run_id":Uuid::new_v4().to_string(),"status":"active","reserve_plan_id":b["reserve_plan_id"],
                "plan_name":plan["name"].as_str().ok_or_else(storage)?,"created_at":now,"updated_at":now,"entries":entries,
                "connection_id":b["connection_id"],"authorization_version":auth,"game_epoch":self.game_epoch(c,tx).await?,"reserve_revision":w["revision"]});
            self.persist_run(c, &w, &v, tx).await?;
        } else if c.action == Cancel && !v.is_null() {
            if !v.is_object() {
                return Err(storage());
            }
            if !v["open_batch"].is_null() {
                return Err(busy());
            }
            if v["status"] != "cancelled" {
                v["status"] = json!("cancelled");
                v["updated_at"] = json!(now);
                self.persist_run(c, &w, &v, tx).await?;
            }
        } else if let Some((id, actual)) = resolve {
            let mut q = receipt_key(c, &id);
            let receipt = self
                .in_tx(RECEIPTS, q.clone(), tx)
                .await?
                .ok_or_else(changed)?;
            if run::resolve(&mut v, &receipt, &id, actual, now)? {
                self.persist_run(c, &w, &v, tx).await?;
                q.insert("result", Bson::Null);
                let set =
                    doc! {"result":run::outcome(actual),"actualRuns":actual as i32,"manual":true};
                if self
                    .rows(RECEIPTS)
                    .update_one(q, doc! {"$set":set})
                    .session(&mut *tx)
                    .await
                    .map_err(mongo)?
                    .matched_count
                    != 1
                {
                    return Err(changed());
                }
            }
        }
        let mut last = Value::Null;
        if let Some(id) = v["last_execution_id"].as_str()
            && let Some(r) = self.in_tx(RECEIPTS, receipt_key(c, id), tx).await?
            && r["run_id"] == v["run_id"]
            && r["game_epoch"] == self.game_epoch(c, tx).await?
            && let (Some(status), Some(actual)) = (r["result"].as_str(), r["actual_runs"].as_i64())
        {
            last = json!({"status":status,"actual_runs":actual});
        }
        Ok(json!({"account_id":c.account,"run":run::visible(&v,false),"last_result":last}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn run_preserves_private_long_fields_and_times() {
        let v = json!({"run_id":"r","connection_id":"c","game_epoch":1800000000000_i64,"authorization_version":1,"reserve_revision":2,"entries":[],"created_at":"2026-09-12T00:00:00Z"});
        let d = run_doc(&v).unwrap();
        assert_eq!(d.get_i64("authorizationVersion").unwrap(), 1);
        assert_eq!(d.get_i64("reserveRevision").unwrap(), 2);
        assert!(d.get_datetime("createdAt").is_ok());
        assert!(!d.contains_key("openBatch"));
        assert_eq!(read(d).unwrap(), v);
    }
}
