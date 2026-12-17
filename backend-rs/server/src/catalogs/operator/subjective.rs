use super::*;
use exchange::subjective::{Subject, Subjects, target};
const FAVORITES: &str = "inventory_agent_favorites";
impl Catalogs {
    pub(super) async fn subjects(&self, u: &str, a: &str, tx: &mut Tx) -> Result<Subjects> {
        let mut subjects = Subjects::new();
        for table in [ANNOTATIONS, TARGETS, FAVORITES] {
            let mut rows = self
                .rows(table)
                .find(owner_filter(u, a))
                .session(&mut *tx)
                .await
                .map_err(mongo)?;
            while let Some(d) = rows.next(&mut *tx).await {
                let row = read(d.map_err(mongo)?)?;
                let key = if table == FAVORITES {
                    "agent_id"
                } else {
                    "operator_id"
                };
                let subject = subjects
                    .entry(row[key].as_str().ok_or_else(storage)?.into())
                    .or_default();
                match table {
                    ANNOTATIONS if subject.annotation.is_null() => subject.annotation = row,
                    TARGETS if subject.target.is_null() => subject.target = row,
                    FAVORITES if !subject.favorite => subject.favorite = true,
                    _ => return Err(storage()),
                }
            }
        }
        Ok(subjects)
    }
    pub(super) async fn import_subjects(
        &self,
        c: &Command,
        r: &Value,
        cache: &directory::RecordCatalog,
        remaining: Option<usize>,
        tx: &mut Tx,
    ) -> Result<Vec<Value>> {
        let (u, a) = (&c.user, &c.account);
        let game = c.game.as_deref().ok_or_else(storage)?;
        let subjects = self.subjects(u, a, tx).await?;
        let mut items = vec![];
        let entries = array(&r["entries"]);
        let full = r["snapshot_scope"] == "full";
        let mut listed = HashMap::new();
        let empty = Subject::default();
        for x in entries {
            let id = s(&x["operator_id"]);
            listed.insert(id, x);
            let mut item = subjects
                .get(id)
                .unwrap_or(&empty)
                .preview(a, id, r, Some(x))?;
            if let Err(e) = exchange::check_subject(&cache.entries[id], id, game) {
                item = exchange::item(a, id, r);
                exchange::reject(&mut item, e)
            }
            items.push(item)
        }
        if full {
            for (id, subject) in &subjects {
                if !listed.contains_key(id.as_str()) {
                    if remaining.is_some_and(|n| items.len() >= n) {
                        return Err(exchange::preview_limit_error());
                    }
                    items.push(subject.preview(a, id, r, None)?)
                }
            }
        }
        if items.iter().any(|v| v["status"] == "rejected") {
            for item in &mut items {
                if item["status"] != "rejected" {
                    exchange::reject(
                        item,
                        err(
                            422,
                            "invalid_annotation_snapshot",
                            "Another entry rejected this atomic annotation record",
                        ),
                    )
                }
            }
            return Ok(items);
        }
        if c.op == ImportPreview {
            return Ok(items);
        }
        let owner = owner_filter(u, a);
        self.fence(&owner, game, tx).await?;
        if full {
            let mut q = owner.clone();
            q.insert(
                "$or",
                vec![
                    doc! {"growthState":{"$ne":"active"}},
                    doc! {"note":{"$ne":Bson::Null}},
                ],
            );
            self.rows(ANNOTATIONS).update_many(q,doc!{"$set":{"growthState":"active","updatedAt":DateTime::now()},"$unset":{"note":""},"$inc":{"revision":1_i64}}).session(&mut *tx).await.map_err(mongo)?;
            for t in [TARGETS, FAVORITES] {
                self.rows(t)
                    .delete_many(owner.clone())
                    .session(&mut *tx)
                    .await
                    .map_err(mongo)?;
            }
        }
        for v in &mut items {
            let id = s(&v["operator_id"]);
            let rev = if let Some(entry) = listed.get(id) {
                self.write_subject(c, id, entry, &cache.entries[id], tx)
                    .await?
            } else {
                0
            };
            v["revision"] = json!(rev);
            v["target_revision"] = json!(rev);
        }
        Ok(items)
    }
    async fn write_subject(
        &self,
        c: &Command,
        id: &str,
        x: &Value,
        catalog: &Value,
        tx: &mut Tx,
    ) -> Result<i64> {
        let (u, a) = (&c.user, &c.account);
        let mut q = owner_filter(u, a);
        q.insert("operatorId", id);
        let old = self
            .in_tx(ANNOTATIONS, q.clone(), tx)
            .await?
            .unwrap_or_default();
        let mut revision = profile::revision(&old)?;
        if x.get("note").is_some()
            || x.get("growth_state").is_some() && x["growth_state"] != "discarded"
        {
            let mut patch = json!({"expected_revision":revision});
            for k in ["growth_state", "note"] {
                if let Some(v) = x.get(k) {
                    patch[k] = v.clone()
                }
            }
            let (next, changed) = profile::annotate(id, &old, &patch)?;
            if changed {
                self.write_subject_row(ANNOTATIONS, &q, &old, &next, tx)
                    .await?;
                revision = profile::revision(&next)?;
            }
        }
        if let Some(favorite) = x["favorite"].as_bool() {
            let mut f = owner_filter(u, a);
            f.insert("agentId", id);
            if !favorite {
                self.rows(FAVORITES)
                    .delete_one(f)
                    .session(&mut *tx)
                    .await
                    .map_err(mongo)?;
            } else if self.in_tx(FAVORITES, f, tx).await?.is_none() {
                self.rows(FAVORITES).insert_one(doc!{"userId":u,"accountId":a,"agentId":id,"createdAt":DateTime::now(),"_class":"com.lhs.share.hub.repository.entity.InventoryAgentFavorite"}).session(&mut *tx).await.map_err(mongo)?;
            }
        }
        if let Some(node) = x.get("targets") {
            if node.is_null() {
                self.rows(TARGETS)
                    .delete_one(q)
                    .session(&mut *tx)
                    .await
                    .map_err(mongo)?;
            } else {
                let prior = self
                    .in_tx(TARGETS, q.clone(), tx)
                    .await?
                    .unwrap_or_default();
                if let Some(next) = target(&prior, node, catalog)? {
                    self.write_subject_row(TARGETS, &q, &prior, &next, tx)
                        .await?
                }
            }
        }
        Ok(revision)
    }
    pub(super) async fn write_subject_row(
        &self,
        table: &str,
        q: &Document,
        old: &Value,
        next: &Value,
        tx: &mut Tx,
    ) -> Result<()> {
        let mut row = write(
            next,
            match table {
                TARGETS => "OperatorGrowthTarget",
                HEARTS => "OperatorHeartTarget",
                _ => "OperatorAnnotation",
            },
        )?;
        let mut scope = q.clone();
        if old.is_null() {
            scope.remove("$expr");
            let (u, a, id) = (
                q.get_str("userId").map_err(discard)?,
                q.get_str("accountId").map_err(discard)?,
                q.get_str("operatorId").map_err(discard)?,
            );
            row.extend(scope);
            row.insert("_id", format!("{u}:{a}:{id}"));
            row.insert(
                "createdAt",
                *row.get_datetime("updatedAt").map_err(discard)?,
            );
            self.rows(table)
                .insert_one(row)
                .session(tx)
                .await
                .map_err(mongo)?;
        } else {
            scope.insert("revision", profile::revision(old)?);
            if table == TARGETS {
                for k in [
                    "targetLevel",
                    "targetElite",
                    "targetStarLevel",
                    "targetHeartPaper",
                    "targetHuaji",
                ] {
                    if !row.contains_key(k) {
                        row.insert(k, Bson::Null);
                    }
                }
            }
            let mut update = doc! {"$set":row};
            if table == ANNOTATIONS && next["note"].is_null() {
                update.insert("$unset", doc! {"note":""});
            }
            if self
                .rows(table)
                .update_one(scope, update)
                .session(tx)
                .await
                .map_err(mongo)?
                .matched_count
                != 1
            {
                return Err(profile::annotation_conflict());
            }
        }
        Ok(())
    }
}
