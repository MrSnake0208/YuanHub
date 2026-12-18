use super::*;
pub(super) fn class(name: &str) -> String {
    format!("com.lhs.share.hub.repository.entity.{name}")
}
pub(super) fn embedded(v: &Value) -> Result<Document> {
    let mut d = write(v, "")?;
    d.remove("_class");
    Ok(d)
}
pub(super) fn snapshot_doc(v: &Value) -> Result<Document> {
    let mut d = embedded(&snapshot(v))?;
    let exp = d.get_document_mut("experience").map_err(|_| storage())?;
    for k in ["orange", "purple", "white"] {
        if !exp.contains_key(k) {
            exp.insert(k, Bson::Null);
        }
    }
    Ok(d)
}
pub(super) fn point(v: &Value) -> Value {
    if v.is_null() {
        return Value::Null;
    }
    let (operators, slots) = wear::count(array(&v["loadouts"]));
    let available = v["loadouts"].is_array();
    json!({"recovery_point_id":v["recovery_point_id"],"reason":v["reason"],"created_at":v["created_at"],"source_generation":v["source_generation"],
    "inventory_count":array(&v["state"]["inventory"]).len(),"planned_count":array(&v["state"]["plan_targets"]).len(),
    "bag":fields(&v["state"]["bag"],"current_count capacity"),"loadout_available":available,"operator_count":available.then_some(operators),"slot_count":available.then_some(slots)})
}
pub(super) fn response(a: &str, state: &Value, wear: &Value, p: &Value, summary: Value) -> Value {
    json!({"state":current(a,state),"loadout":wear::response(a,wear),"recovery_point":point(p),"recovery_summary":summary})
}
impl Catalogs {
    pub(in crate::catalogs) async fn star_indexes(&self, auto: bool, cleanup: bool) -> Result<()> {
        if auto {
            let mut indexes = crate::store::Indexes::default();
            for (t, name, keys, unique) in [
                (
                    STATE,
                    "idx_star_state_owner",
                    doc! {"userId":1,"accountId":1},
                    true,
                ),
                (
                    WEAR,
                    "idx_star_loadout_user_account_unique",
                    doc! {"userId":1,"accountId":1},
                    true,
                ),
                (
                    WEAR,
                    "idx_star_loadout_user_updated_at",
                    doc! {"userId":1,"updatedAt":-1},
                    false,
                ),
                (
                    PRESETS,
                    "idx_star_loadout_preset_user_unique",
                    doc! {"userId":1},
                    true,
                ),
                (
                    POINTS,
                    "idx_star_recovery_owner_time",
                    doc! {"userId":1,"accountId":1,"createdAt":-1},
                    false,
                ),
                (
                    SYNCS,
                    "idx_star_sync_owner_scan",
                    doc! {"userId":1,"accountId":1,"scanId":1},
                    true,
                ),
                (
                    PENDING,
                    "idx_star_plan_pending_owner",
                    doc! {"userId":1,"accountId":1},
                    true,
                ),
                (
                    COMPLETION,
                    "idx_star_completion_operation_unique",
                    doc! {"userId":1,"accountId":1,"operationId":1},
                    true,
                ),
            ] {
                let options = IndexOptions::builder()
                    .name(name.to_string())
                    .unique(unique)
                    .build();
                indexes.add(t, IndexModel::builder().keys(keys).options(options).build());
            }
            indexes.create(&self.db).await.map_err(mongo)?;
        }
        if cleanup {
            let rows = self.rows(COMPLETION);
            let mut indexes = match rows.list_indexes().await {
                Ok(c) => c,
                Err(e) if matches!(e.kind.as_ref(),mongodb::error::ErrorKind::Command(c) if c.code==26) =>
                {
                    return Ok(());
                }
                Err(e) => return Err(mongo(e)),
            };
            const LEGACY: &str = "state.idx_star_state_owner";
            while indexes.advance().await.map_err(mongo)? {
                let index = indexes.deserialize_current().map_err(mongo)?;
                if index
                    .keys
                    .keys()
                    .map(String::as_str)
                    .eq(["state.userId", "state.accountId"])
                    && index.options.is_some_and(|o| {
                        o.unique == Some(true) && o.name.as_deref() == Some(LEGACY)
                    })
                {
                    rows.drop_index(LEGACY).await.map_err(mongo)?;
                    break;
                }
            }
        }
        Ok(())
    }
    pub(super) async fn star_points(&self, q: Document) -> Result<Value> {
        let mut cursor = self
            .rows(POINTS)
            .find(q)
            .sort(doc! {"createdAt":-1,"_id":-1})
            .limit(3)
            .await
            .map_err(mongo)?;
        let mut result = vec![];
        while cursor.advance().await.map_err(mongo)? {
            result.push(point(&read(cursor.deserialize_current().map_err(mongo)?)?))
        }
        Ok(Value::Array(result))
    }
    pub(super) async fn star_presets(&self, c: &Command) -> Result<Value> {
        let u = &c.user;
        let v = if c.op == Presets {
            self.one(
                PRESETS,
                doc! {"userId":u,"$expr":{"$eq":["$userId",{"$literal":u}]}},
            )
            .await?
            .unwrap_or_default()
        } else {
            let mut data = embedded(&wear::presets(&c.body)?)?;
            let expected = number(&c.body, "expected_revision")?;
            data.extend(doc! {"userId":u,"revision":inc(expected)?,"updatedAt":DateTime::now()});
            let id = mongodb::bson::oid::ObjectId::parse_str(u)
                .map(Bson::ObjectId)
                .unwrap_or_else(|_| Bson::String(u.clone()));
            let q = doc! {"_id":id,"userId":u,"revision":expected};
            let row = self
                .rows(PRESETS)
                .find_one_and_update(q, doc! {"$set":data})
                .upsert(expected == 0)
                .return_document(ReturnDocument::After)
                .await
                .map_err(mongo)
                .map_err(|e| if transient(&e) { preset_conflict() } else { e })?
                .ok_or_else(preset_conflict)?;
            read(row)?
        };
        Ok(
            json!({"revision":rev(&v)?,"main_presets":array(&v["main_presets"]),"support_presets":array(&v["support_presets"]),"updated_at":v["updated_at"]}),
        )
    }
}
impl Work<'_> {
    pub(super) async fn save(
        &mut self,
        prior: &Value,
        next: &Value,
        g: i64,
        since: &Value,
        event: bool,
    ) -> Result<Value> {
        let (old, r) = (epoch(prior)?, rev(prior)?);
        let mut d = snapshot_doc(next)?;
        d.extend(doc!{"userId":self.u,"accountId":self.a,"generation":g,"revision":inc(r)?,"updatedAt":self.now});
        if r == 0 || old != g {
            let date = if since.is_null() {
                Bson::Null
            } else {
                Bson::DateTime(DateTime::from_millis(
                    serde_json::from_value::<inv::Time>(since.clone())
                        .map_err(|_| storage())?
                        .timestamp_millis(),
                ))
            };
            d.insert("shareGameSince", date);
        }
        let q = doc! {"_id":self.key(),"userId":self.u,"accountId":self.a,"generation":old,"revision":r};
        let row = self
            .db
            .rows(STATE)
            .find_one_and_update(q, doc! {"$set":d})
            .upsert(r == 0)
            .return_document(ReturnDocument::After)
            .session(&mut *self.tx)
            .await
            .map_err(mongo)?
            .ok_or_else(conflict)?;
        if event {
            self.events.push(("star_state_changed", json!({})))
        }
        read(row)
    }
    pub(super) async fn save_wear(
        &mut self,
        prior: &Value,
        g: i64,
        rows: &[Value],
        undo: Option<&[Value]>,
    ) -> Result<Value> {
        let r = rev(prior)?;
        let mut d = embedded(&json!({"loadouts":rows,"removed_for_undo":undo}))?;
        d.extend(doc!{"userId":self.u,"accountId":self.a,"generation":g,"revision":inc(r)?,"updatedAt":self.now});
        let q = doc! {"_id":self.key(),"userId":self.u,"accountId":self.a,"revision":r};
        let row = self
            .db
            .rows(WEAR)
            .find_one_and_update(q, doc! {"$set":d})
            .upsert(r == 0)
            .return_document(ReturnDocument::After)
            .session(&mut *self.tx)
            .await
            .map_err(mongo)?
            .ok_or_else(wear::conflict)?;
        read(row)
    }
    pub(super) async fn prune_points(&mut self) -> Result<()> {
        let q = self.owner(doc! {"inheritanceProtected":{"$ne":true}});
        let mut cursor = self
            .db
            .rows(POINTS)
            .find(q)
            .projection(doc! {"_id":1})
            .sort(doc! {"createdAt":-1,"_id":-1})
            .skip(3)
            .session(&mut *self.tx)
            .await
            .map_err(mongo)?;
        let mut ids = vec![];
        while cursor.advance(&mut *self.tx).await.map_err(mongo)? {
            let row: Document = cursor.deserialize_current().map_err(mongo)?;
            ids.push(row.get("_id").ok_or_else(storage)?.clone());
        }
        if !ids.is_empty() {
            let q = self.owner(doc! {"_id":{"$in":ids},"inheritanceProtected":{"$ne":true}});
            self.db
                .rows(POINTS)
                .delete_many(q)
                .session(&mut *self.tx)
                .await
                .map_err(mongo)?;
        }
        Ok(())
    }
    pub(super) async fn checkpoint(
        &mut self,
        old: &Value,
        wear: &Value,
        present: &HashSet<String>,
        reason: &str,
        requested: Option<&str>,
    ) -> Result<Value> {
        if old.is_null() {
            return Ok(Value::Null);
        }
        let id = requested
            .map(str::to_owned)
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        if !id_ok(&id) {
            return Err(invalid("recovery_point_id is invalid"));
        }
        let latest = self
            .db
            .rows(POINTS)
            .find_one(self.owner(doc! {}))
            .sort(doc! {"createdAt":-1,"_id":-1})
            .session(&mut *self.tx)
            .await
            .map_err(mongo)?;
        let mut created = self.now;
        if let Some(d) = latest {
            let t = d.get_datetime("createdAt").map_err(|_| storage())?;
            if *t >= created {
                created = DateTime::from_millis(inc(t.timestamp_millis())?)
            }
        }
        let (safe, _) = wear::filter(array(&wear["loadouts"]), old, present, &[], false)?;
        let mut row = embedded(&json!({"loadouts":safe}))?;
        row.extend(doc!{"_id":format!("{}:{id}",self.key()),"userId":self.u,"accountId":self.a,"recoveryPointId":id,"reason":reason,
        "createdAt":created,"sourceGeneration":epoch(old)?,"state":snapshot_doc(old)?,"inheritanceProtected":false,"_class":class("StarRecoveryPoint")});
        self.db
            .rows(POINTS)
            .insert_one(&row)
            .session(&mut *self.tx)
            .await
            .map_err(mongo)?;
        self.prune_points().await?;
        read(row)
    }
}
