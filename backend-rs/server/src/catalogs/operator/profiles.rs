use super::directory::RecordCatalog;
use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use profile::*;
pub(super) fn key(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|v| URL_SAFE_NO_PAD.encode(v))
        .collect::<Vec<_>>()
        .join(":")
}
fn conflict(op: Op) -> Error {
    match op {
        Annotate => annotation_conflict(),
        SaveOrganization => org_conflict(),
        ChangeRelationships => relationship_conflict(),
        SaveMilestones => milestone_conflict(),
        _ => storage(),
    }
}
fn payload(v: &Value, key: &str) -> Result<Value> {
    let p: Value = serde_json::from_str(s(&v[key])).map_err(discard)?;
    if !p.is_object() {
        return Err(storage());
    }
    Ok(p)
}
impl Catalogs {
    pub(super) async fn operator_profiles(&self, c: &Command) -> Result<Value> {
        if c.op == Rules && !game_ok(c.game.as_deref().unwrap_or_default()) {
            return Err(relationship_error("请选择有效游戏"));
        }
        if !self.operators_ready() && !matches!(c.op, Organization | Annotations) {
            if c.op != Rules {
                self.account(&c.user, &c.account, None).await.map_err(|e| {
                    if e.0 == 404 && c.op != Annotate {
                        err(404, "account_not_found", "账号不存在")
                    } else {
                        e
                    }
                })?;
            }
            self.ensure_operators().await?;
        }
        let mut tx = self.begin().await?;
        let value = self
            .profile_in_session(c, &mut tx)
            .await
            .map_err(|e| if e.0 == 409 { conflict(c.op) } else { e })?;
        tx.commit_transaction()
            .await
            .map_err(mongo)
            .map_err(|e| if e.0 == 409 { conflict(c.op) } else { e })?;
        if let Some(event) = value.1 {
            self.operator_event(c, event.0, event.1).await;
        }
        Ok(value.0)
    }
    async fn profile_in_session(
        &self,
        c: &Command,
        tx: &mut Tx,
    ) -> Result<(Value, Option<(&'static str, Value)>)> {
        let (u, a, id) = (&c.user, &c.account, &c.id);
        let owner = owner_filter(u, a);
        let game = if c.op == Rules {
            c.game.clone().ok_or_else(storage)?
        } else {
            self.account(u, a, Some(tx)).await.map_err(|e| {
                if e.0 == 404 && !matches!(c.op, Annotations | Annotate) {
                    err(404, "account_not_found", "账号不存在")
                } else {
                    e
                }
            })?
        };
        let mut event = None;
        let data = match c.op {
            Annotations => {
                let mut cur = self
                    .rows(ANNOTATIONS)
                    .find(owner)
                    .sort(doc! {"operatorId":1})
                    .session(&mut *tx)
                    .await
                    .map_err(mongo)?;
                let mut items = vec![];
                while let Some(d) = cur.next(&mut *tx).await {
                    items.push(annotation(&read(d.map_err(mongo)?)?));
                }
                json!({"account_id":a,"items":items})
            }
            Annotate => {
                if self
                    .in_tx(CATALOG, doc! {"operatorId":id}, tx)
                    .await?
                    .is_none()
                {
                    return Err(located(
                        err(404, "operator_not_found", "Operator not found"),
                        Some(id),
                        None,
                    ));
                }
                let mut q = owner;
                q.insert("operatorId", id);
                let old = self
                    .in_tx(ANNOTATIONS, q.clone(), tx)
                    .await?
                    .unwrap_or_default();
                let (v, changed) = annotate(id, &old, &c.body)?;
                if changed {
                    let mut row = write(&v, "OperatorAnnotation")?;
                    if old.is_null() {
                        row.extend(doc!{"_id":format!("{u}:{a}:{id}"),"userId":u,"accountId":a,"createdAt":*row.get_datetime("updatedAt").map_err(discard)?});
                        self.rows(ANNOTATIONS)
                            .insert_one(row)
                            .session(&mut *tx)
                            .await
                            .map_err(mongo)?;
                    } else {
                        q.insert("revision", revision(&old)?);
                        let update = doc! {"$set":{"growthState":s(&v["growth_state"]),"updatedAt":*row.get_datetime("updatedAt").map_err(discard)?,"note":v["note"].as_str()},"$inc":{"revision":1_i64}};
                        if self
                            .rows(ANNOTATIONS)
                            .update_one(q, update)
                            .session(&mut *tx)
                            .await
                            .map_err(mongo)?
                            .matched_count
                            != 1
                        {
                            return Err(annotation_conflict());
                        }
                    }
                    event = Some((
                        "operator_annotation",
                        json!({"operator_id":id,"revision":v["revision"]}),
                    ));
                }
                v
            }
            Organization | SaveOrganization => {
                let (mut v, rev) = if c.op == Organization {
                    if let Some(old) = self.in_tx(ORGANIZATION, owner, tx).await? {
                        (payload(&old, "payload_json")?, revision(&old)?)
                    } else {
                        (
                            json!({"schema_version":1,"status_order":["active","graduated","skip"],"pinned_ids":[],"tags":[]}),
                            0,
                        )
                    }
                } else {
                    let (expected, content, refs) = organization(c.body.clone())?;
                    let mut cache = RecordCatalog::default();
                    cache.load(self, tx, &refs).await?;
                    for key in refs {
                        let op = &cache.entries[&key];
                        if op.is_null() {
                            return Err(org_error(&format!("operator_ids: {key}")));
                        }
                        if !array(&op["games"]).iter().any(|g| g == &game) {
                            return Err(org_error(&format!(
                                "operator_ids: {key} does not belong to account game"
                            )));
                        }
                    }
                    self.fence(&owner, &game, tx).await?;
                    let mut q = owner;
                    q.insert("_id", format!("{u}:{a}"));
                    q.insert("revision", expected);
                    if expected == 0 {
                        q.remove("$expr");
                        q.insert("userId", doc! {"$eq":u,"$not":{"$type":"array"}});
                        q.insert("accountId", doc! {"$eq":a,"$not":{"$type":"array"}});
                    }
                    let update = doc! {"$set":{"userId":u,"accountId":a,"payloadJson":content.to_string(),"revision":expected+1,"updatedAt":DateTime::now()}};
                    self.rows(ORGANIZATION)
                        .find_one_and_update(q, update)
                        .upsert(expected == 0)
                        .session(&mut *tx)
                        .return_document(ReturnDocument::After)
                        .await
                        .map_err(mongo)?
                        .ok_or_else(org_conflict)?;
                    event = Some(("operator_organization", json!({"revision":expected+1})));
                    (content, expected + 1)
                };
                retire(&mut v);
                v["account_id"] = json!(a);
                v["revision"] = json!(rev);
                v
            }
            Rules | Relationships | ChangeRelationships => {
                let mut cursor = self
                    .rows(CATALOG)
                    .find(doc! {"games":&game})
                    .projection(doc! {"_id":0,"operatorId":1,"name":1,"games":1,"spOf":1})
                    .session(&mut *tx)
                    .await
                    .map_err(mongo)?;
                let mut rows = vec![];
                while let Some(row) = cursor.next(&mut *tx).await {
                    let row = read(row.map_err(mongo)?)?;
                    if !row["operator_id"].is_string()
                        || !array(&row["games"]).iter().any(|g| g == &game)
                    {
                        return Err(storage());
                    }
                    rows.push(row);
                }
                let rules = snapshot(&game, &self.operators.rules, &rows)?;
                if c.op == Rules {
                    return Ok((rules, None));
                }
                let mut q = owner.clone();
                q.extend(doc! {"_id":key(&[u,a,&game]),"game":&game});
                let old = self
                    .in_tx(RELATIONSHIPS, q.clone(), tx)
                    .await?
                    .unwrap_or_default();
                let mut v = json!({"account_id":a,"game":game,"revision":revision(&old)?,"catalog_version":rules["version"],
                    "entries":if old.is_null(){json!({})}else{payload(&old,"entries_json")?},"updated_at":old["updated_at"].as_str().unwrap_or("")});
                if c.op == ChangeRelationships {
                    let eligible = rows.iter().map(|o| s(&o["operator_id"])).collect();
                    let entries = relationships(&c.body, &rules, &v, &eligible)?;
                    self.fence(&owner, &game, tx).await?;
                    if entries != v["entries"] {
                        let data =
                            doc! {"entriesJson":entries.to_string(),"updatedAt":DateTime::now()};
                        let row = self
                            .replace_profile(RELATIONSHIPS, q, revision(&old)?, data, tx)
                            .await?;
                        v["entries"] = entries;
                        v["revision"] = row["revision"].clone();
                        v["updated_at"] = row["updated_at"].clone();
                    }
                }
                v
            }
            Milestones | SaveMilestones => {
                if c.game.as_deref() != Some(&game) {
                    return Err(milestone_error("游戏版本与账号不一致"));
                }
                let subject = self
                    .in_tx(CATALOG, doc! {"operatorId":id,"games":&game}, tx)
                    .await?
                    .ok_or_else(|| err(404, "operator_not_found", "密探不存在"))?;
                let keys = milestone_keys(&subject);
                let mut scope = owner.clone();
                scope.extend(doc! {"game":&game,"operatorId":id});
                let mut q = scope.clone();
                q.insert("_id", key(&[u, a, &game, id]));
                let saved = if c.op == SaveMilestones {
                    let today = (chrono::Utc::now() + chrono::Duration::hours(8)).date_naive();
                    let (expected, values) = dates(&c.body, &keys, today)?;
                    self.fence(&owner, &game, tx).await?;
                    let mut d = Document::new();
                    for k in &keys {
                        if let Some(date) = values[k].as_str() {
                            d.insert(k, date);
                        }
                    }
                    self.replace_profile(MILESTONES, q, expected, doc! {"dates":d}, tx)
                        .await?
                } else {
                    self.in_tx(MILESTONES, q, tx).await?.unwrap_or_default()
                };
                let mut items = vec![];
                for (n, k) in keys.iter().enumerate() {
                    let mut filter = scope.clone();
                    filter.insert("huaji.owned", true);
                    if k == "awakening" {
                        filter.insert("huaji.awakened", true);
                    } else {
                        filter.insert("huaji.stage", doc! {"$gte":1+n as i32*6});
                    }
                    let observed = self
                        .rows(CORRECTIONS)
                        .find_one(filter)
                        .sort(doc! {"createdAt":1})
                        .projection(doc! {"createdAt":1})
                        .session(&mut *tx)
                        .await
                        .map_err(mongo)?
                        .map(read)
                        .transpose()?
                        .unwrap_or_default();
                    items.push(json!({"key":k,"date":saved["dates"][k],"observed_at":observed["created_at"]}));
                }
                json!({"account_id":a,"game":game,"operator_id":id,"revision":revision(&saved)?,"milestones":items,"first_recruitment":self.first_recruitment(u,a,&game,id,tx).await?})
            }
            _ => return Err(storage()),
        };
        Ok((data, event))
    }
    pub(super) async fn replace_profile(
        &self,
        table: &str,
        mut q: Document,
        expected: i64,
        mut data: Document,
        tx: &mut Tx,
    ) -> Result<Value> {
        let col = self.rows(table);
        if expected == 0 {
            q.remove("$expr");
            data.extend(q);
            data.insert("revision", 1_i64);
            let class = if table == MILESTONES {
                "OperatorMilestones"
            } else {
                "OperatorRelationships"
            };
            data.insert(
                "_class",
                format!("com.lhs.share.hub.repository.entity.{class}"),
            );
            col.insert_one(&data).session(tx).await.map_err(mongo)?;
            read(data)
        } else {
            q.insert("revision", expected);
            let update = doc! {"$set":data,"$inc":{"revision":1_i64}};
            read(
                col.find_one_and_update(q, update)
                    .return_document(ReturnDocument::After)
                    .session(tx)
                    .await
                    .map_err(mongo)?
                    .ok_or_else(|| err(409, "conflict", "Revision conflict"))?,
            )
        }
    }
    pub(super) async fn recruitment_projection(
        &self,
        mut owner: Document,
        game: &str,
        id: &str,
        tx: &mut Tx,
    ) -> Result<Value> {
        let Some(archive) = self
            .rows("recruitment_archives")
            .find_one(owner.clone())
            .projection(doc! {"gameSnapshot":1,"temporaryAgents":1})
            .session(&mut *tx)
            .await
            .map_err(mongo)?
            .map(read)
            .transpose()?
            .filter(|x| x["game_snapshot"] == game)
        else {
            return Ok(Value::Null);
        };
        owner.extend(doc!{"deletedAt":Bson::Null,"acquiredDate":{"$ne":Bson::Null},"poolSnapshot.game":game});
        let mut cur = self
            .rows("recruitment_events")
            .find(owner)
            .sort(doc! {"acquiredDate":1,"sortOrder":1})
            .projection(doc! {"acquiredDate":1,"agentSnapshot.agentId":1,"poolSnapshot":1})
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        let mut pools = HashMap::new();
        while let Some(d) = cur.next(&mut *tx).await {
            let event = read(d.map_err(mongo)?)?;
            let pool = &event["pool_snapshot"];
            let agent = event["agent_snapshot"]["agent_id"]
                .as_str()
                .ok_or_else(storage)?;
            let latest = if let Some(k) = pool["catalog_pool_id"].as_str() {
                if !pools.contains_key(k) {
                    let row = self
                        .rows("recruitment_catalog")
                        .find_one(doc! {"_id":k,"game":game})
                        .projection(doc! {"upAgents":1})
                        .session(&mut *tx)
                        .await
                        .map_err(mongo)?
                        .map(read)
                        .transpose()?
                        .unwrap_or_default();
                    pools.insert(k.to_owned(), row);
                }
                &pools[k]
            } else {
                &Value::Null
            };
            if recruitment_id(agent, pool, latest, &archive) == id {
                let date = super::super::journal::local_day(&event["acquired_date"])?;
                return Ok(json!({"date":date,"pool_name":pool["name"]}));
            }
        }
        Ok(Value::Null)
    }
}
fn recruitment_id<'a>(
    agent: &'a str,
    pool: &'a Value,
    latest: &'a Value,
    archive: &'a Value,
) -> &'a str {
    let slots = if latest.is_null() {
        &pool["up_agents"]
    } else {
        &latest["up_agents"]
    };
    let mapped = if !latest.is_null() && pool["allow_custom_up"] == true {
        array(&pool["up_agent_ids"]).iter().map(s).find(|wish| {
            array(slots)
                .iter()
                .find(|v| v["operator_id"] == *wish)
                .and_then(|v| v["id"].as_str())
                .unwrap_or(wish)
                == agent
        })
    } else {
        array(slots)
            .iter()
            .find(|v| v["id"] == agent)
            .and_then(|v| v["operator_id"].as_str())
    };
    mapped
        .or_else(|| {
            array(&archive["temporary_agents"])
                .iter()
                .rev()
                .find(|v| v["agent_id"] == agent)
                .and_then(|v| v["mapped_agent_id"].as_str())
        })
        .unwrap_or(agent)
}
