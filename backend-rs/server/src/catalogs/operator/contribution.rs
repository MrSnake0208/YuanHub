use super::*;
use crate::auth::user_id;
use chrono::Utc;
use yuanhub_application::operator::contribution::{self as rules, Action, *};
mod submit;
const CAMPAIGN: &str = "operator_panel_contribution";
pub(super) const SUBMISSIONS: &str = "operator_panel_contribution_submission";
fn owned(user: &str) -> Document {
    doc! {"ownerUserId":user,"$expr":{"$eq":["$ownerUserId",{"$literal":user}]}}
}
fn protect(e: mongodb::error::Error) -> Error {
    let e = mongo(e);
    if e.0 == 409 {
        rules::conflict(UPDATED)
    } else {
        e
    }
}
fn decode(mut d: Document) -> Result<Value> {
    // Confirmation keys contain business IDs, which must bypass property name conversion.
    let saved = d.remove("confirmations");
    let mut row = read(d)?;
    if row["id"] == "campaign" {
        let mut map = json!({});
        match saved {
            Some(Bson::Document(values)) => {
                for (key, x) in values {
                    let Bson::Document(d) = x else {
                        return Err(storage());
                    };
                    map[key] = read(d)?;
                }
            }
            None | Some(Bson::Null) => {}
            _ => return Err(storage()),
        }
        row["confirmations"] = map;
        if row["revision"].is_null() {
            row["revision"] = json!(1)
        }
    } else if row["status"].is_null() {
        row["status"] = json!("pending")
    }
    Ok(row)
}
fn encode(row: &Value) -> Result<Document> {
    if row["id"] != "campaign" {
        let mut doc = write(row, "PanelContributionSubmission")?;
        doc.insert("_id", user_id(s(&row["id"])));
        return Ok(doc);
    }
    let mut c = row.clone();
    let map = c["confirmations"].take();
    let mut d = write(&c, "PanelContribution")?;
    let mut confirmations = Document::new();
    for (k, v) in map.as_object().ok_or_else(storage)? {
        if k.contains(['.', '\0']) || k.starts_with('$') {
            return Err(storage());
        }
        let mut value =
            doc! {"at":crate::evidence::date(yuanhub_application::catalogs::instant(&v["at"])?)};
        for (key, field) in [
            ("submission_id", "submissionId"),
            ("owner_user_id", "ownerUserId"),
        ] {
            if let Some(x) = v[key].as_str() {
                value.insert(field, x);
            }
        }
        confirmations.insert(k, value);
    }
    d.insert("confirmations", confirmations);
    Ok(d)
}
fn window(c: &Value) -> Value {
    json!({"starts_at":c["starts_at"],"ends_at":c["ends_at"],"server_now":Utc::now()})
}
impl Catalogs {
    async fn contribution_row(
        &self,
        table: &str,
        q: Document,
        tx: Option<&mut Tx>,
    ) -> Result<Option<Value>> {
        let rows = self.rows(table);
        let op = rows.find_one(q);
        match tx {
            Some(t) => op.session(t).await,
            None => op.await,
        }
        .map_err(protect)?
        .map(decode)
        .transpose()
    }
    async fn campaign(&self, tx: Option<&mut Tx>) -> Result<Value> {
        Ok(self
            .contribution_row(CAMPAIGN, doc! {"_id":"campaign"}, tx)
            .await?
            .unwrap_or_default())
    }
    async fn submission(
        &self,
        id: &str,
        owner: Option<&str>,
        tx: Option<&mut Tx>,
    ) -> Result<Option<Value>> {
        let mut q = crate::catalogs::attributed_submission(id);
        if let Some(user) = owner { q.extend(owned(user)); }
        self.contribution_row(SUBMISSIONS, q, tx).await
    }
    async fn save_version(&self, table: &str, mut row: Value, tx: Option<&mut Tx>) -> Result<()> {
        let version = row["version"]
            .as_i64()
            .ok_or_else(|| rules::conflict(UPDATED))?;
        row["version"] = json!(version.checked_add(1).ok_or_else(storage)?);
        let mut q = doc! {"_id":user_id(s(&row["id"])),"version":version};
        if table == SUBMISSIONS {
            q.extend(owned(s(&row["owner_user_id"])));
            q.insert("status", "pending");
        }
        let rows = self.rows(table);
        let op = rows.replace_one(q, encode(&row)?);
        let result = match tx {
            Some(t) => op.session(t).await,
            None => op.await,
        }
        .map_err(protect)?;
        if result.matched_count != 1 {
            return Err(rules::conflict(UPDATED));
        }
        Ok(())
    }
    async fn contrib_catalog(&self, ids: Vec<String>) -> Result<HashMap<String, Value>> {
        Ok(self
            .contributions
            .panels
            .catalog(Some(&ids))
            .await?
            .into_iter()
            .map(|v| (s(&v["operator_id"]).to_owned(), v))
            .collect())
    }
    pub(super) async fn contribution_request(&self, c: Contribution) -> Result<Value> {
        use Action::*;
        if c.action.management() && !c.manager {
            return Err(err(403, "forbidden", "没有面板共建站务权限"));
        }
        let v = &c.body;
        match c.action {
            Window => Ok(window(&self.campaign(None).await?)),
            Overview => self.overview(&c.user, c.manager).await,
            Mine | Reviews => self.contribution_page(&c).await,
            Submit | Direct => self.submit_images(&c).await,
            Uploads => self.request_images(&c).await,
            Withdraw => {
                let mut row = self
                    .submission(&c.id, Some(&c.user), None)
                    .await?
                    .ok_or_else(|| missing("投稿不存在"))?;
                if row["status"] != "pending" {
                    return Err(rules::conflict("这份投稿已核对，不能撤回，请刷新"));
                }
                row["status"] = json!("withdrawn");
                row["withdrawn_at"] = timestamp();
                let out = receipt(&row);
                self.save_version(SUBMISSIONS, row, None).await?;
                Ok(out)
            }
            Configure => {
                let ids = array(&v["entries"])
                    .iter()
                    .map(|e| s(&e["operator_id"]).to_owned())
                    .collect();
                let mut next = config(v, &self.contrib_catalog(ids).await?)?;
                let old = self.campaign(None).await?;
                let rev = old["revision"].as_i64().unwrap_or(0);
                if v["expected_revision"] != rev {
                    return Err(rules::conflict(UPDATED));
                }
                if old.is_null() {
                    self.rows(CAMPAIGN)
                        .insert_one(encode(&next)?)
                        .await
                        .map_err(protect)?;
                } else {
                    next["revision"] = json!(rev.checked_add(1).ok_or_else(storage)?);
                    next["version"] = old["version"].clone();
                    next["confirmations"] = old["confirmations"].clone();
                    self.save_version(CAMPAIGN, next, None).await?;
                }
                Ok(json!({}))
            }
            Progress => {
                if v["organized"].is_null() {
                    return Err(bad("请选择标记或撤回整理"));
                }
                let mut campaign = self.campaign(None).await?;
                if campaign.is_null() {
                    return Err(missing("征集配置不存在"));
                }
                organize(&mut campaign, v)?;
                self.save_version(CAMPAIGN, campaign, None).await?;
                Ok(json!({}))
            }
            Reference => {
                let row = self
                    .submission(&c.id, None, None)
                    .await?
                    .ok_or_else(|| missing("投稿不存在"))?;
                validate(v)?;
                let e = &row["entry"];
                let id = s(&e["operator_id"]);
                let rules = self.contributions.panels.rules(s(&e["game"])).await?;
                let catalog = self.contrib_catalog(vec![id.into()]).await?;
                Ok(panel::reference(
                    rules,
                    catalog.get(id).unwrap_or(&Value::Null),
                    e,
                    v,
                ))
            }
            Review => {
                review_input(v)?;
                let mut tx = self.begin().await?;
                let mut row = self
                    .submission(&c.id, None, Some(&mut tx))
                    .await?
                    .ok_or_else(|| missing("投稿不存在"))?;
                if row["status"] != "pending" {
                    return Err(rules::conflict("这份投稿已核对，请刷新"));
                }
                let mut campaign = self.campaign(Some(&mut tx)).await?;
                if campaign.is_null() {
                    return Err(missing("征集配置不存在"));
                }
                if review(&mut campaign, &mut row, &c.user, v)? {
                    self.save_version(CAMPAIGN, campaign, Some(&mut tx)).await?
                }
                let out = receipt(&row);
                self.save_version(SUBMISSIONS, row, Some(&mut tx)).await?;
                tx.commit_transaction().await.map_err(protect)?;
                Ok(out)
            }
        }
    }
    async fn contribution_page(&self, c: &Contribution) -> Result<Value> {
        if !(0..=10_000).contains(&c.page) {
            return Err(bad("页码无效"));
        }
        let admin = c.action == Action::Reviews;
        let q = if admin {
            doc! {"status":"pending"}
        } else {
            owned(&c.user)
        };
        let mut cur = self
            .rows(SUBMISSIONS)
            .find(q)
            .sort(doc! {"createdAt":-1,"_id":-1})
            .skip(c.page as u64 * 20)
            .limit(21)
            .await
            .map_err(mongo)?;
        let mut rows = vec![];
        while cur.advance().await.map_err(mongo)? {
            rows.push(decode(cur.deserialize_current().map_err(mongo)?)?)
        }
        let more = rows.len() > 20;
        rows.truncate(20);
        let mut items = vec![];
        if admin {
            let mut bundles = HashMap::new();
            for row in &rows {
                let game = s(&row["entry"]["game"]);
                if !bundles.contains_key(game) {
                    bundles.insert(game, self.contributions.panels.rules(game).await?);
                }
            }
            let catalog = self
                .contrib_catalog(
                    rows.iter()
                        .map(|r| s(&r["entry"]["operator_id"]).into())
                        .collect(),
                )
                .await?;
            let names = self
                .contributions
                .directory
                .names(rows.iter().map(|r| s(&r["owner_user_id"]).into()).collect())
                .await
                .map_err(discard)?;
            let campaign = self.campaign(None).await?;
            for row in &rows {
                let e = &row["entry"];
                let id = s(&e["operator_id"]);
                let confirmed: Vec<_> = array(&e["target_ids"])
                    .iter()
                    .filter(|t| !campaign["confirmations"][target(e, t)].is_null())
                    .collect();
                let reference = panel::reference(
                    bundles[s(&e["game"])].clone(),
                    catalog.get(id).unwrap_or(&Value::Null),
                    e,
                    &row["cultivation"],
                );
                items.push(json!({"receipt":receipt(row),"submitter_name":names.get(s(&row["owner_user_id"])),"cultivation":cultivation(&row["cultivation"]),
                    "target_ids":e["target_ids"],"confirmed_ids":confirmed,"reference":reference}));
            }
        } else {
            items.extend(rows.iter().map(receipt))
        }
        Ok(json!({"items":items,"has_more":more}))
    }
    async fn retained_origin(&self, user: &str, id: &str) -> Result<bool> {
        let mut q = owned(user);
        q.insert("mediaIds", id);
        let mut cur = self.rows(SUBMISSIONS).find(q).await.map_err(mongo)?;
        let mut found = false;
        while cur.advance().await.map_err(mongo)? {
            let r = decode(cur.deserialize_current().map_err(mongo)?)?;
            if array(&r["media_ids"])
                .iter()
                .position(|x| x == id)
                .is_some_and(|i| i >= array(&r["reused_images"]).len())
            {
                if found || !retained(&r) {
                    return Ok(false);
                }
                found = true;
            }
        }
        Ok(found)
    }
    async fn overview(&self, user: &str, manager: bool) -> Result<Value> {
        let campaign = self.campaign(None).await?;
        let entries = array(&campaign["entries"]);
        let mut groups: HashMap<_, _> = entries
            .iter()
            .map(|e| (key(e), (e, serde_json::Map::new(), serde_json::Map::new())))
            .collect();
        let mut reshoot = Value::Null;
        let mut covered = HashSet::new();
        let ids: Vec<String> = entries
            .iter()
            .map(|e| s(&e["operator_id"]).into())
            .collect();
        if !entries.is_empty() {
            let mut q = owned(user);
            q.extend(doc!{"entry.game":{"$in":entries.iter().map(|e|s(&e["game"])).collect::<Vec<_>>()},"entry.operatorId":{"$in":ids.clone()},"status":{"$ne":"withdrawn"}});
            let mut cur = self
                .rows(SUBMISSIONS)
                .find(q)
                .sort(doc! {"createdAt":-1,"_id":-1})
                .await
                .map_err(mongo)?;
            while cur.advance().await.map_err(mongo)? {
                let r = decode(cur.deserialize_current().map_err(mongo)?)?;
                let Some((e, latest, images)) = groups.get_mut(&key(&r["entry"])) else {
                    continue;
                };
                let t = &r["target_id"];
                latest
                    .entry(s(t))
                    .or_insert_with(|| fields(&r, "target_id status suggested_ids"));
                if reshoot.is_null() {
                    let k = target(e, t);
                    if covered.insert(k.clone())
                        && r["status"] == "reshoot"
                        && array(&e["target_ids"]).contains(t)
                        && campaign["confirmations"][k].is_null()
                    {
                        reshoot = receipt(&r)
                    }
                    for suggested in array(&r["suggested_ids"]) {
                        covered.insert(target(e, suggested));
                    }
                }
                if images.len() < 4 && retained(&r) {
                    for (i, id) in array(&r["media_ids"]).iter().enumerate() {
                        let k = image_kind(&r, i);
                        if KINDS.contains(&k)
                            && !images.contains_key(k)
                            && (i >= array(&r["reused_images"]).len()
                                || self.retained_origin(user, s(id)).await?)
                        {
                            images.insert(
                                k.to_owned(),
                                json!({"kind":k,"submission_id":r["id"],"index":i}),
                            );
                        }
                    }
                }
            }
        }
        let catalog = self.contrib_catalog(ids).await?;
        let mut operators = vec![];
        for e in entries {
            let c = catalog.get(s(&e["operator_id"])).unwrap_or(&Value::Null);
            let (_, latest, images) = &groups[&key(e)];
            let mut progress = json!({});
            for t in array(&e["target_ids"]) {
                let x = &campaign["confirmations"][target(e, t)];
                if x.is_null() {
                    continue;
                }
                let source = if x["submission_id"].is_null() {
                    "staff"
                } else if x["owner_user_id"] == user {
                    "mine"
                } else {
                    "player"
                };
                progress[s(t)] = json!({"source":source,"at":x["at"]});
            }
            operators.push(json!({"entry":e,"name":c["name"].as_str().unwrap_or(s(&e["operator_id"])),"avatar":c["avatar"],"rarity":c["rarity"],"prof":array(&c["prof"]),
                "created_at":c["created_at"],"progress":progress,"reusable_images":images.values().collect::<Vec<_>>(),"latest_submissions":latest.values().collect::<Vec<_>>() }));
        }
        let mut query = owned(user);
        let total = self
            .rows(SUBMISSIONS)
            .count_documents(query.clone())
            .await
            .map_err(mongo)?;
        query.insert("status", "pending");
        let pending = if total == 0 {
            0
        } else {
            self.rows(SUBMISSIONS)
                .count_documents(query)
                .await
                .map_err(mongo)?
        };
        Ok(json!({"window":window(&campaign),"can_manage":manager,
            "revision":campaign["revision"].as_i64().unwrap_or(0),"game":campaign["game"],"operators":operators,
            "my_submissions":{"total":total,"pending":pending,"latest_reshoot":reshoot},"upload_mode":if self.contributions.media.direct_contributions(){"cos"}else{"server"}}))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn campaign_preserves_dynamic_keys_dates_and_versions() {
        let row = json!({"id":"campaign","revision":1,"version":0,"entries":[],"confirmations":{"如鸢:char_A:break-10":{"at":"2026-01-01T00:00:00Z","owner_user_id":"u"}}});
        let d = encode(&row).unwrap();
        assert_eq!(d.get_i64("version").unwrap(), 0);
        assert!(
            d.get_document("confirmations")
                .unwrap()
                .get_document("如鸢:char_A:break-10")
                .unwrap()
                .get_datetime("at")
                .is_ok()
        );
        assert_eq!(decode(d).unwrap(), row);
    }
}
