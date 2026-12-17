use super::*;
use crate::auth::user_id;
fn pool_row(p: &Definition) -> Result<Document> {
    let mut row = document(json!(p), "CatalogPool")?;
    row.remove("poolId");
    row.insert("_id", user_id(&p.pool_id));
    row.insert("updatedBy", p.updated_by.as_deref().ok_or_else(storage)?);
    row.insert("updatedAt", encode("updated_at", &json!(p.updated_at))?);
    Ok(row)
}
impl Catalogs {
    pub(super) async fn manage_recruitment(&self, c: Request) -> Result<Value> {
        let catalog = self.read_directory().await?;
        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        if c.op == Op::Import {
            let planned = catalog.import(c.body, &c.actor, &now)?;
            let mut created = vec![];
            let mut skipped = vec![];
            for p in planned {
                if catalog.pools.contains_key(&p.pool_id) {
                    skipped.push(p.pool_id);
                    continue;
                }
                match self
                    .rows(POOLS)
                    .insert_one(pool_row(&p)?)
                    .await
                    .map_err(mongo)
                {
                    Ok(_) => {
                        self.public_recruitment.invalidate(Some(&p.game));
                        created.push(p.pool_id)
                    }
                    Err(e) if e.1["code"] == "duplicate" => skipped.push(p.pool_id),
                    Err(e) => return Err(e),
                }
            }
            return Ok(
                json!({"created_count":created.len(),"skipped_count":skipped.len(),"created_pool_ids":created,"skipped_pool_ids":skipped}),
            );
        }
        let update = c.op == Op::Update;
        let p = catalog.change(c.body, update.then_some(c.id.as_str()), &c.actor, &now)?;
        let mut row = pool_row(&p)?;
        let stale = || conflict("卡池已变化，请刷新后重试");
        if update {
            let mut q = doc! {"_id":user_id(&p.pool_id),"game":&p.game};
            if p.revision == 1 {
                q.insert(
                    "$or",
                    vec![doc! {"revision":0}, doc! {"revision":{"$exists":false}}],
                );
            } else {
                q.insert("revision", p.revision - 1);
            }
            for k in [
                "_id",
                "_class",
                "game",
                "sourceUpAgentNames",
                "sourceUrl",
                "sourceRevision",
                "sourcePages",
                "sourceNote",
            ] {
                row.remove(k);
            }
            for k in ["startDate", "endDate", "poolType"] {
                if !row.contains_key(k) {
                    row.insert(k, Bson::Null);
                }
            }
            if self
                .rows(POOLS)
                .update_one(q, doc! {"$set":row})
                .await
                .map_err(mongo)?
                .matched_count
                != 1
            {
                return Err(stale());
            }
        } else if let Err(e) = self.rows(POOLS).insert_one(row).await.map_err(mongo) {
            return Err(if e.1["code"] == "duplicate" {
                stale()
            } else {
                e
            });
        }
        self.public_recruitment.invalidate(Some(&p.game));
        Ok(json!(p))
    }
}
