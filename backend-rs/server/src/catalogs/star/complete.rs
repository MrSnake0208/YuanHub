use super::*;
use completion::{BOTTLES, Request};
fn inventory_error(e: inv::Error) -> Error {
    match e.code {
        "duplicate" | "inventory_busy" => err(409, "conflict", "库存正在修改"),
        "commit_unknown" => err(503, "commit_unknown", "结果尚未确认，请原样重试"),
        _ => storage(),
    }
}
fn existing(v: Value, identity: Option<&str>) -> Result<Value> {
    if identity.is_some_and(|id| v["request_identity"] != id) {
        return Err(err(
            409,
            "star_completion_idempotency_conflict",
            "Operation ID was used for a different request",
        ));
    }
    if v["state"]["user_id"] != v["user_id"] || v["state"]["account_id"] != v["account_id"] {
        return Err(storage());
    }
    Ok(completion::response(&v))
}
impl Catalogs {
    pub(super) async fn star_receipt(
        &self,
        u: &str,
        a: &str,
        id: &str,
        identity: Option<&str>,
    ) -> Result<Option<Value>> {
        let mut q = owner_filter(u, a);
        q.insert("operationId", id);
        self.one(COMPLETION, q)
            .await?
            .map(|v| existing(v, identity))
            .transpose()
    }
    pub(super) async fn complete_star(&self, c: &Command) -> Result<Value> {
        let r = Request::parse(&c.body)?;
        let (u, a) = (&c.user, &c.account);
        if a != &r.account_id {
            return Err(storage());
        }
        let identity = r.identity()?;
        let lookup = || self.star_receipt(u, a, &r.operation_id, Some(&identity));
        if let Some(v) = lookup().await? {
            return Ok(v);
        }
        r.validate()?;
        let mut tx = self.begin().await?;
        let mut w = Work::new(self, u, a, &mut tx);
        let result = w.complete(&r, &identity).await;
        match w.finish(result).await {
            Err(e) if e.1["code"] == "commit_unknown" => lookup().await?.ok_or_else(|| {
                err(
                    503,
                    "star_completion_result_unknown",
                    "Retry the original operation ID or query its receipt",
                )
            }),
            Err(e) if transient(&e) => {
                for ms in [0, 10, 30, 60] {
                    if ms > 0 { tokio::time::sleep(std::time::Duration::from_millis(ms)).await; }
                    self.account(u, a, None).await?;
                    if let Some(v) = lookup().await? {
                        return Ok(v);
                    }
                }
                let q = owner_filter(u, a);
                r.check_state(&self.one(STATE, q.clone()).await?.unwrap_or_default())?;
                if rev(&self.one(inventory::REV, q).await?.unwrap_or_default())?
                    != r.expected_inventory_revision
                {
                    return Err(completion::stale());
                }
                Err(err(
                    409,
                    "star_completion_concurrent_change",
                    "Concurrent account, loadout, or inventory mutation; reload and confirm again",
                ))
            }
            result => result,
        }
    }
}
fn long_map(v: &Value) -> Result<Document> {
    let mut d = Document::new();
    for k in BOTTLES {
        d.insert(
            k,
            if v[k].is_null() {
                Bson::Null
            } else {
                Bson::Int64(number(v, k)?)
            },
        );
    }
    Ok(d)
}
impl Work<'_> {
    pub(super) async fn context(&mut self, game: &str, state: &Value) -> Result<Value> {
        let stock = self
            .db
            .load_stock(self.u, self.a, "item", self.tx)
            .await
            .map_err(inventory_error)?;
        let rev = self
            .db
            .revision(self.u, self.a, self.tx)
            .await
            .map_err(inventory_error)?;
        Ok(
            json!({"account_id":self.a,"game":game,"state":current(self.a,state),"bottle_balances":completion::balances(&stock),"inventory_revision":rev}),
        )
    }
    async fn complete(&mut self, r: &Request, identity: &str) -> Result<Value> {
        let prior = self
            .get(COMPLETION, doc! {"operationId":&r.operation_id})
            .await?;
        if !prior.is_null() {
            return existing(prior, Some(identity));
        }
        let game = self.db.account(self.u, self.a, Some(self.tx)).await?;
        if game != r.game {
            return Err(completion::bad(
                "game must match the subaccount game version",
            ));
        }
        self.lifecycle(
            &game,
            "account_state_stale",
            "Account changed during completion",
        )
        .await?;
        let state = self.get(STATE, doc! {}).await?;
        r.check_state(&state)?;
        if self
            .db
            .revision(self.u, self.a, self.tx)
            .await
            .map_err(inventory_error)?
            != r.expected_inventory_revision
        {
            return Err(completion::stale());
        }
        let mut stock = self
            .db
            .load_stock(self.u, self.a, "item", self.tx)
            .await
            .map_err(inventory_error)?;
        let (next, details) = r.transition(&state, &mut stock)?;
        let revision = self
            .db
            .bump_at(
                self.u,
                self.a,
                Some(r.expected_inventory_revision),
                self.now,
                self.tx,
            )
            .await
            .map_err(inventory_error)?;
        let saved = self
            .save(&state, &next, r.expected_generation, &Value::Null, false)
            .await?;
        let id = format!("star_completion_{}", Uuid::new_v4());
        let mut entries = vec![];
        for k in BOTTLES {
            let count = number(&details["bottles_consumed"], k)?;
            if count > 0 {
                entries.push(inv::Entry {
                    id: k.into(),
                    count,
                    name: None,
                    original: None,
                })
            }
        }
        if !entries.is_empty() {
            let now = inv::Time::from_timestamp_millis(self.now.timestamp_millis())
                .ok_or_else(storage)?;
            let last = self
                .db
                .rows(inventory::LOG)
                .find_one(self.owner(doc! {"entityType":"item"}))
                .sort(doc! {"effectiveAt":-1})
                .projection(doc! {"effectiveAt":1})
                .session(&mut *self.tx)
                .await
                .map_err(mongo)?;
            let effective_at = match last {
                Some(d) => now.max(
                    inv::Time::from_timestamp_millis(
                        d.get_datetime("effectiveAt")
                            .map_err(|_| storage())?
                            .timestamp_millis(),
                    )
                    .ok_or_else(storage)?,
                ),
                None => now,
            };
            stock.updated = Some(now);
            self.db
                .save_stock(self.u, self.a, "item", &stock, self.tx)
                .await
                .map_err(inventory_error)?;
            let record = inv::Record {
                account_id: self.a.into(),
                record_id: format!("completion:{id}:item"),
                record_type: "consumption_delta".into(),
                entity_type: "item".into(),
                acquisition_channel: Some("星石养成".into()),
                stamina_cost: None,
                dispatch_hours: None,
                effective_at,
                snapshot_scope: None,
                entries,
            };
            let mut row = inventory::record_doc(
                self.u,
                &record,
                &inv::Producer {
                    platform: "myshare".into(),
                    version: Some("star-completion-v1".into()),
                },
                inv::APPLIED,
                now,
            );
            row.insert("transactionId", &id);
            self.db
                .rows(inventory::LOG)
                .insert_one(row)
                .session(&mut *self.tx)
                .await
                .map_err(mongo)?;
        }
        let mut snapshot = snapshot_doc(&saved)?;
        snapshot.extend(doc!{"_id":self.key(),"userId":self.u,"accountId":self.a,"generation":epoch(&saved)?,"revision":rev(&saved)?,"updatedAt":self.now,"loadoutFence":saved["loadout_fence"].as_i64().unwrap_or(0)});
        let mut d = embedded(&fields(&details, "changes experience_consumed"))?;
        d.extend(doc!{"_id":id,"userId":self.u,"accountId":self.a,"game":game,"operationId":&r.operation_id,"requestIdentity":identity,
        "bottlesConsumed":long_map(&details["bottles_consumed"])?,"bottleBalances":long_map(&details["bottle_balances"])?,
        "inventoryRevision":revision,"state":snapshot,"createdAt":self.now,"_class":class("StarCompletion")});
        self.db
            .rows(COMPLETION)
            .insert_one(&d)
            .session(&mut *self.tx)
            .await
            .map_err(mongo)?;
        existing(read(d)?, Some(identity))
    }
}
