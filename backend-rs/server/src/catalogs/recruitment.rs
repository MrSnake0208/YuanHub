use super::{
    Catalogs,
    codec::{camel, local_midnight, read},
    journal::local_day,
    mongo, owner_filter,
};
use chrono::Utc;
use mongodb::{
    ClientSession as Tx,
    bson::{Bson, DateTime, Document, doc},
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use yuanhub_application::recruitment::{
    self as rec,
    catalog::{Catalog, Operator},
    *,
};
mod access;
mod manage;
mod pages;
mod transactions;
mod writes;

pub(super) use writes::Previews;
const ARCHIVES: &str = "recruitment_archives";
const EVENTS: &str = "recruitment_events";
const BATCHES: &str = "recruitment_batches";
const REQUESTS: &str = "recruitment_requests";
const POOLS: &str = "recruitment_catalog";
fn normalize(v: &mut Value) -> Result<()> {
    match v {
        Value::Array(a) => {
            for x in a {
                normalize(x)?
            }
        }
        Value::Object(o) => {
            for (k, x) in o {
                if matches!(k.as_str(), "acquired_date" | "start_date" | "end_date") {
                    *x = local_day(x)?
                } else {
                    normalize(x)?
                }
            }
        }
        _ => {}
    }
    Ok(())
}
fn decode<T: DeserializeOwned>(d: Document) -> Result<T> {
    let mut v = read(d)?;
    normalize(&mut v)?;
    if v["event_id"].is_string() && v["updated_at"].is_null() {
        v["updated_at"] = v["created_at"].clone()
    }
    serde_json::from_value(v).map_err(|_| storage())
}
fn definition(d: Document) -> Result<Definition> {
    let mut v = read(d)?;
    normalize(&mut v)?;
    v["pool_id"] = v["id"].take();
    serde_json::from_value(v).map_err(|_| storage())
}
fn encode(key: &str, v: &Value) -> Result<Bson> {
    Ok(match v {
        Value::Array(a) => Bson::Array(a.iter().map(|x| encode(key, x)).collect::<Result<_>>()?),
        Value::Object(o) => {
            let mut doc = Document::new();
            for (k, x) in o {
                if !x.is_null() {
                    doc.insert(
                        if k == "id" { "_id".into() } else { camel(k) },
                        encode(k, x)?,
                    );
                }
            }
            doc.into()
        }
        Value::String(t) if key.ends_with("_at") => DateTime::from_millis(
            t.parse::<chrono::DateTime<Utc>>()
                .map_err(|_| storage())?
                .timestamp_millis(),
        )
        .into(),
        Value::String(t) => t.clone().into(),
        Value::Bool(x) => (*x).into(),
        Value::Null => Bson::Null,
        Value::Number(n) => {
            let x = n.as_i64().ok_or_else(storage)?;
            if key == "rarity" {
                i32::try_from(x).map_err(|_| storage())?.into()
            } else {
                x.into()
            }
        }
    })
}
fn document(v: Value, class: &str) -> Result<Document> {
    let Bson::Document(mut d) = encode("", &v)? else {
        return Err(storage());
    };
    d.insert(
        "_class",
        format!("com.lhs.share.hub.repository.entity.Recruitment{class}"),
    );
    Ok(d)
}
fn owner(u: &str, a: &str, extra: Document) -> Document {
    let mut q = owner_filter(u, a);
    q.extend(extra);
    q
}
impl Catalogs {
    pub(super) async fn recruit_catalog(&self, tx: &mut Tx) -> Result<Catalog> {
        self.recruit_directory(tx, true).await
    }
    async fn recruit_directory(&self, tx: &mut Tx, seed: bool) -> Result<Catalog> {
        let mut pools = vec![];
        let mut cursor = self
            .rows(POOLS)
            .find(doc! {})
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        while let Some(d) = cursor.next(&mut *tx).await {
            pools.push(definition(d.map_err(mongo)?)?)
        }
        let mut agents = vec![];
        let mut cursor = self
            .rows("operator_catalog")
            .find(doc! {})
            .projection(
                doc! {"_id":0,"operatorId":1,"games":1,"name":1,"rarity":1,"catalogVersion":1},
            )
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        while let Some(d) = cursor.next(&mut *tx).await {
            agents.push(decode::<Operator>(d.map_err(mongo)?)?)
        }
        if seed && agents.is_empty() {
            agents = serde_json::from_str(include_str!(
                "../../../../backend/src/main/resources/operator/operators.json"
            ))
            .map_err(|_| storage())?
        }
        Ok(Catalog::new(pools, agents))
    }
    async fn read_directory(&self) -> Result<Catalog> {
        let mut session = self.db.client().start_session().await.map_err(mongo)?;
        self.recruit_catalog(&mut session).await
    }
    async fn recruit_archive(
        &self,
        u: &str,
        a: &str,
        g: &str,
        tx: &mut Tx,
    ) -> Result<(Archive, bool)> {
        let d = self
            .rows(ARCHIVES)
            .find_one(owner_filter(u, a))
            .session(tx)
            .await
            .map_err(mongo)?;
        match d {
            Some(d) => Ok((decode(d)?, true)),
            None => Ok((
                serde_json::from_value(json!({"account_id":a,"game_snapshot":g}))
                    .map_err(|_| storage())?,
                false,
            )),
        }
    }
    pub(super) async fn pickup_recruitment(
        &self, user: &str, account: &str, game: &str, tx: &mut Tx,
    ) -> Result<(Catalog, Archive, Vec<Event>, Vec<Batch>)> {
        let catalog = self.recruit_catalog(tx).await?;
        let (archive, _) = self.recruit_archive(user, account, game, tx).await?;
        let mut events = Vec::new();
        let mut batches = Vec::new();
        if archive.game_snapshot == game {
            let mut rows = self.rows(BATCHES).find(owner(user, account, doc! {"deletedAt":null}))
                .session(&mut *tx).await.map_err(mongo)?;
            while let Some(row) = rows.next(&mut *tx).await {
                batches.push(decode(row.map_err(mongo)?)?);
            }
            let filter = owner(user, account, doc! {
                "deletedAt":null, "agentSnapshot.rarity":{"$ne":4}, "poolSnapshot.game":game,
            });
            let mut rows = self.rows(EVENTS).find(filter)
                .projection(doc! {"eventId":1, "poolId":1, "agentSnapshot":1, "poolSnapshot":1,
                    "sortOrder":1, "acquiredDate":1, "createdAt":1, "importedAt":1, "pullSpan":1, "batchId":1})
                .session(&mut *tx).await.map_err(mongo)?;
            while let Some(row) = rows.next(&mut *tx).await {
                let mut row = row.map_err(mongo)?;
                row.get_document_mut("agentSnapshot").map_err(|_| storage())?
                    .entry("rarity".to_owned()).or_insert(Bson::Int32(0));
                events.push(decode(row)?);
            }
        }
        Ok((catalog, archive, events, batches))
    }

    async fn recruitment_read(&self, c: Request) -> Result<Value> {
        let u = &c.actor;
        let a = c.required("account_id")?;
        let page = pages::Page::parse(&c)?;
        let mut tx = self.begin().await?;
        let g = self.account(u, a, Some(&mut tx)).await?;
        let (archive, _) = self.recruit_archive(u, a, &g, &mut tx).await?;
        let catalog = self.recruit_catalog(&mut tx).await?;
        let value = if let Some(page) = page {
            self.page_recruitment(page, u, &g, &archive, &catalog, &mut tx)
                .await?
        } else {
            let mut stats = stats::Stats::new(&catalog, &archive, &g);
            let q = owner(u, a, doc! {"deletedAt":null});
            let mut cursor = self
                .rows(BATCHES)
                .find(q.clone())
                .session(&mut tx)
                .await
                .map_err(mongo)?;
            while let Some(d) = cursor.next(&mut tx).await {
                stats.batch(decode(d.map_err(mongo)?)?)
            }
            let projection = doc! {
                "_id":0, "eventId":1, "createdAt":1, "sortOrder":1, "poolId":1,
                "agentSnapshot":1, "pullSpan":1, "batchId":1, "upStatus":1,
                "poolSnapshot.catalogPoolId":1, "poolSnapshot.game":1, "poolSnapshot.name":1,
                "poolSnapshot.allowCustomUp":1, "poolSnapshot.upAgentIds":1,
                "poolSnapshot.upStatus":1, "poolSnapshot.upAgents":1
            };
            let mut cursor = self
                .rows(EVENTS)
                .find(q)
                .sort(doc! {"sortOrder":1,"eventId":1})
                .projection(projection)
                .session(&mut tx)
                .await
                .map_err(mongo)?;
            while let Some(d) = cursor.next(&mut tx).await {
                let mut d = d.map_err(mongo)?;
                // A missing rarity interrupts pity inference, unlike the legacy event DTO's default five.
                d.get_document_mut("agentSnapshot")
                    .map_err(|_| storage())?
                    .entry("rarity".to_owned())
                    .or_insert(Bson::Int32(0));
                stats.event(decode(d)?)
            }
            stats.finish(&g)
        };
        tx.commit_transaction().await.map_err(mongo)?;
        Ok(value)
    }
}
#[async_trait::async_trait]
impl rec::Store for Catalogs {
    async fn execute(&self, c: Request) -> Result<Value> {
        match c.op {
            Op::Public => {
                let g = c.required("game")?;
                self.public_recruitment
                    .get(g, async {
                        Ok(self.read_directory().await?.response(Some(g)))
                    })
                    .await
            }
            Op::List => Ok(self.read_directory().await?.response(None)),
            Op::Create | Op::Update | Op::Import => self.manage_recruitment(c).await,
            Op::Me | Op::Access | Op::Mode | Op::Grant | Op::Revoke | Op::Users => {
                self.recruit_access(c).await
            }
            Op::Export => {
                self.export_recruitment(&c.actor, c.required("account_id")?)
                    .await
            }
            Op::ImportPreview | Op::ImportCommit => self.import_recruitment(c).await,
            Op::SyncBatches | Op::UndoPreview | Op::UndoCommit => self.recruit_history(c).await,
            Op::Command => self.recruit_command(c).await,
            Op::Archive | Op::Events | Op::Batches => self.recruitment_read(c).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spring_rows_keep_types_and_hide_internal_metadata() {
        let row = doc! {"_id":"u:a:e","userId":"u","accountId":"a","eventId":"e","poolId":"p",
        "poolSnapshot":{"name":"池","game":"如鸢","startDate":"2026-09-01","upAgents":[{"_id":"p:up:1","name":"甲"}]},
        "agentSnapshot":{"agentId":"p:up:1","name":"甲","rarity":5},"pullSpan":30_i64,"sortOrder":42_i64,
        "createdAt":DateTime::from_millis(123),"acquiredDate":local_midnight("2026-09-03").unwrap(),"batchCountDeducted":true};
        let e: Event = decode(row).unwrap();
        assert!(e.batch_count_deducted);
        assert_eq!(e.acquired_date.as_deref(), Some("2026-09-03"));
        let v = json!(e);
        for field in ["id", "user_id", "account_id", "batch_count_deducted"] {
            assert!(v.get(field).is_none())
        }
        assert_eq!(v["pool_snapshot"]["up_agents"][0]["id"], "p:up:1");
        let out = document(v, "Event").unwrap();
        assert_eq!(out.get_i64("pullSpan").unwrap(), 30);
        assert_eq!(
            out.get_document("agentSnapshot")
                .unwrap()
                .get_i32("rarity")
                .unwrap(),
            5
        );
        assert_eq!(
            out.get_datetime("updatedAt").unwrap().timestamp_millis(),
            123
        );
        assert_eq!(out.get_str("acquiredDate").unwrap(), "2026-09-03");
        assert!(
            out.get_str("_class")
                .unwrap()
                .ends_with(".RecruitmentEvent")
        );
    }
    #[test]
    fn catalog_fallback_is_read_only_and_decodes() {
        let seed: Vec<Operator> = serde_json::from_str(include_str!(
            "../../../../backend/src/main/resources/operator/operators.json"
        ))
        .unwrap();
        assert!(!seed.is_empty());
        let p=definition(doc!{"_id":"p","game":"如鸢","name":"池","updatedBy":"u","updatedAt":DateTime::from_millis(0)}).unwrap();
        let response = Catalog::new(vec![p], seed).response(Some("如鸢"));
        assert_eq!(response["catalog_revision"], "db:1:0:1970-01-01T00:00:00Z");
        assert!(response["pools"][0].get("updated_by").is_none());
    }
}
