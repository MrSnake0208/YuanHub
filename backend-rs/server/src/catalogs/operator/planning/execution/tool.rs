use super::*;
use run::tool::{self as protocol, Binding, Call, Finish};
use yuanhub_application::openapi::{digest, upload::Grant};

fn remaining(v: &Value) -> Result<i64> {
    v["planned_runs"]
        .as_i64()
        .ok_or_else(storage)?
        .checked_sub(v["completed_runs"].as_i64().unwrap_or_default())
        .ok_or_else(storage)
}
impl Catalogs {
    pub(in crate::catalogs) async fn run_tool(&self, g: &Grant, call: Call) -> Result<Value> {
        let c = Training {
            action: Run,
            user: g.user.clone(),
            account: g.account.clone(),
            plan: String::new(),
            date: String::new(),
            id: String::new(),
            body: Value::Null,
        };
        for _ in 0..4 {
            let mut tx = self.begin().await?;
            let result: Result<Value> = async {
                let data = self.tool_transaction(&c, g, &call, &mut tx).await?;
                tx.commit_transaction().await.map_err(mongo)?;
                Ok(data)
            }
            .await;
            match result {
                Err(e) if matches!(s(&e.1["code"]), "duplicate" | "conflict") => continue,
                other => return other,
            }
        }
        Err(changed())
    }
    async fn tool_transaction(
        &self,
        c: &Training,
        g: &Grant,
        call: &Call,
        tx: &mut Tx,
    ) -> Result<Value> {
        let binding = Binding {
            connection: &g.connection,
            version: g.version,
            epoch: g.game_epoch,
        };
        let now = chrono::DateTime::from_timestamp_millis(Utc::now().timestamp_millis())
            .ok_or_else(storage)?;
        let mut w = self.in_tx(RESERVE, owner(c), tx).await?.unwrap_or_default();
        let mut v = w
            .get_mut("training_run")
            .map(Value::take)
            .unwrap_or_default();
        if let Some(rows) = v.get_mut("entries").and_then(Value::as_array_mut) {
            for x in rows {
                if !x.is_object() {
                    return Err(storage());
                }
                if x.get("completed_runs").is_none() {
                    x["completed_runs"] = json!(0)
                }
            }
        }
        let open = &v["open_batch"];
        let finish = match call {
            Call::Get => {
                self.account(&g.user, &g.account, Some(&mut *tx)).await?;
                binding.run(&v)?;
                if !open.is_null() {
                    let receipt = self
                        .in_tx(RECEIPTS, receipt_key(c, s(&open["execution_id"])), tx)
                        .await?
                        .ok_or_else(changed)?;
                    binding.receipt(&receipt)?;
                    if receipt["run_id"] != v["run_id"] {
                        return Err(changed());
                    }
                }
                return Ok(json!({"run":run::visible(&v,false)}));
            }
            Call::Claim(_) | Call::Dispatch(_) => {
                let dispatch = matches!(call, Call::Dispatch(_));
                let requested = if let Call::Claim(body) = call {
                    Some(protocol::claim(body)?)
                } else {
                    None
                };
                binding.run(&v)?;
                if v["status"] != "active"
                    || !v["run_id"].is_string()
                    || dispatch != v["connection_id"].is_string()
                    || ((dispatch || !v["reserve_revision"].is_null())
                        && v["reserve_revision"] != w["revision"])
                {
                    return Err(changed());
                }
                let (mut batch, ticket) = if let Some(b) = requested {
                    if b["run_id"] != v["run_id"] {
                        return Err(changed());
                    }
                    if !open.is_null() {
                        if ![
                            "execution_id",
                            "instance_id",
                            "group_id",
                            "stage_level",
                            "runs",
                        ]
                        .iter()
                        .all(|k| open[*k] == b[*k])
                        {
                            return Err(busy());
                        }
                        let r = self
                            .in_tx(RECEIPTS, receipt_key(c, s(&b["execution_id"])), tx)
                            .await?
                            .ok_or_else(changed)?;
                        binding.receipt(&r)?;
                        if r["run_id"] != v["run_id"] {
                            return Err(changed());
                        }
                        return Ok(fields(
                            open,
                            "execution_id instance_id group_id stage_level runs status claimed_at",
                        ));
                    }
                    let entry = array(&v["entries"]).iter().find(|x| {
                        x["group_id"] == b["group_id"] && x["stage_level"] == b["stage_level"]
                    });
                    if entry.map(remaining).transpose()?.unwrap_or_default()
                        < b["runs"].as_i64().ok_or_else(storage)?
                    {
                        return Err(invalid("该层剩余次数不足"));
                    }
                    (
                        fields(&b, "execution_id instance_id group_id stage_level runs"),
                        None,
                    )
                } else if let Call::Dispatch(key) = call {
                    if !open.is_null() {
                        return Err(changed());
                    }
                    let execution = protocol::dispatch_id(&g.connection, key)?;
                    let entry = array(&v["entries"])
                        .iter()
                        .find(|x| remaining(x).is_ok_and(|n| n > 0))
                        .ok_or_else(changed)?;
                    if !entry["group_id"].is_string() || !entry["stage_level"].is_i64() {
                        return Err(changed());
                    }
                    (
                        json!({"execution_id":execution,"instance_id":"dispatch","group_id":entry["group_id"],"stage_level":entry["stage_level"],"runs":1}),
                        Some(format!("{}{}", Uuid::new_v4(), Uuid::new_v4())),
                    )
                } else {
                    return Err(storage());
                };
                batch["status"] = json!("claimed");
                batch["claimed_at"] = json!(now);
                let execution = s(&batch["execution_id"]);
                if self
                    .rows(RECEIPTS)
                    .find_one(doc! {"_id":execution})
                    .session(&mut *tx)
                    .await
                    .map_err(mongo)?
                    .is_some()
                {
                    return Err(changed());
                }
                self.fence(
                    &owner(c),
                    w["game_snapshot"].as_str().ok_or_else(changed)?,
                    tx,
                )
                .await
                .map_err(|e| if e.0 == 409 { changed() } else { e })?;
                v["open_batch"] = batch.clone();
                v["updated_at"] = json!(now);
                self.persist_run(c, &w, &v, tx).await?;
                let mut receipt = doc! {"_id":execution,"userId":&g.user,"accountId":&g.account,"runId":s(&v["run_id"]),"connectionId":&g.connection,"gameEpoch":g.game_epoch,"authorizationVersion":g.version,"manual":false,"uncertain":false,"_class":"com.lhs.share.hub.repository.entity.TrainingRunReceipt"};
                if let Some(ticket) = &ticket {
                    receipt.insert("ticketHash", digest(ticket));
                    receipt.insert(
                        "expiresAt",
                        DateTime::from_millis(now.timestamp_millis() + 1_800_000),
                    );
                }
                self.rows(RECEIPTS)
                    .insert_one(receipt)
                    .session(tx)
                    .await
                    .map_err(mongo)?;
                return Ok(if let Some(ticket) = ticket {
                    json!({"group_id":batch["group_id"],"stage_level":batch["stage_level"],"ticket":ticket})
                } else {
                    batch
                });
            }
            Call::Result(id, b) => Finish::parse(Some(id), b)?,
            Call::Submit(b) => Finish::parse(None, b)?,
        };
        let mut q = owner(c);
        if let Some(key) = &finish.ticket {
            q.insert("ticketHash", key);
        } else {
            q.insert("_id", finish.id.as_deref().ok_or_else(changed)?);
        }
        let receipt = self
            .in_tx(RECEIPTS, q.clone(), tx)
            .await?
            .ok_or_else(changed)?;
        binding.receipt(&receipt)?;
        let replay = finish.replay(&receipt, now)?;
        if replay && finish.ticket.is_some() {
            return Ok(Value::Null);
        }
        if !v["run_id"].is_string() || receipt["run_id"] != v["run_id"] {
            return Err(changed());
        }
        let id = receipt["id"].as_str().ok_or_else(changed)?;
        if !replay && finish.apply(&mut v, id, now)? {
            self.persist_run(c, &w, &v, tx).await?;
            q.insert("_id", id);
            q.insert("result", Bson::Null);
            let fields = if finish.status == "uncertain" {
                doc! {"uncertain":true}
            } else {
                doc! {"manual":false,"result":&finish.status,"actualRuns":finish.actual as i32}
            };
            if self
                .rows(RECEIPTS)
                .update_one(q, doc! {"$set":fields})
                .session(tx)
                .await
                .map_err(mongo)?
                .matched_count
                != 1
            {
                return Err(changed());
            }
        }
        Ok(json!({"run":run::visible(&v,false)}))
    }
}
