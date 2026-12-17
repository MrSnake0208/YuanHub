use super::{Catalogs, STRONGHOLD, mongo, owner_filter};
use mongodb::{
    bson::{DateTime, doc},
    error::Error as MongoError,
    options::ReturnDocument,
};
use serde_json::Value;
use yuanhub_application::stronghold::{Error, Result, Store};
fn failure(e: MongoError) -> Error {
    if e.contains_label("UnknownTransactionCommitResult") || mongo(e).0 == 409 {
        Error::Conflict
    } else {
        Error::Storage
    }
}
#[async_trait::async_trait]
impl Store for Catalogs {
    async fn game(&self, user: &str, id: &str) -> Result<String> {
        self.account(user, id, None).await.map_err(|e| {
            if e.0 == 404 {
                Error::Missing
            } else {
                Error::Storage
            }
        })
    }
    async fn load(&self, user: &str, id: &str) -> Result<Option<(i64, Value)>> {
        self.rows(STRONGHOLD)
            .find_one(owner_filter(user, id))
            .await
            .map_err(|_| Error::Storage)?
            .map(|row| {
                let rev = row
                    .get_i64("revision")
                    .or_else(|_| row.get_i32("revision").map(i64::from))
                    .map_err(|_| Error::Storage)?;
                let payload = row.get_str("payloadJson").map_err(|_| Error::Storage)?;
                Ok((
                    rev,
                    serde_json::from_str(payload).map_err(|_| Error::Storage)?,
                ))
            })
            .transpose()
    }
    async fn replace(
        &self,
        user: &str,
        id: &str,
        game: &str,
        expected: i64,
        payload: String,
    ) -> Result<()> {
        let mut tx = self.begin().await.map_err(|_| Error::Storage)?;
        let mut q = owner_filter(user, id);
        self.fence(&q, game, &mut tx).await.map_err(|e| {
            if e.0 == 409 {
                Error::Conflict
            } else {
                Error::Storage
            }
        })?;
        // MongoDB disallows $expr in an upsert. The deterministic scalar _id also fences first writes.
        let key = format!("{user}:{id}");
        if expected == 0 {
            q.remove("$expr");
            q.insert("userId", doc! {"$eq":user,"$not":{"$type":"array"}});
            q.insert("accountId", doc! {"$eq":id,"$not":{"$type":"array"}});
        }
        q.insert("_id", key);
        q.insert("revision", expected);
        let update = doc! {"$set":{
            "userId":user, "accountId":id, "payloadJson":payload,
            "revision":expected+1, "updatedAt":DateTime::now()
        }};
        self.rows(STRONGHOLD)
            .find_one_and_update(q, update)
            .upsert(expected == 0)
            .return_document(ReturnDocument::After)
            .session(&mut tx)
            .await
            .map_err(failure)?
            .ok_or(Error::Conflict)?;
        tx.commit_transaction().await.map_err(failure)
    }
}
