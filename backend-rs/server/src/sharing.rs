use crate::{account::{FLOWS, Hub, storage, time}, evidence::date};
use async_trait::async_trait;
use mongodb::{
    IndexModel,
    bson::{DateTime, Document, deserialize_from_document, doc, serialize_to_document},
    options::{IndexOptions, ReturnDocument},
};
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;
use yuanhub_application::{account::*, sharing::*};

pub struct PendingProjection;

#[async_trait]
impl Projection for PendingProjection {
    async fn tags(&self, _: &Account, _: Option<&Value>) -> Result<Option<Tags>> { Err(UNAVAILABLE) }
    async fn operator(&self, _: &Account, _: bool, _: &[String]) -> Result<Value> { Err(UNAVAILABLE) }
    async fn star(&self, _: &Account, _: &[String]) -> Result<Value> { Err(UNAVAILABLE) }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    #[serde(rename = "_id")]
    id: String,
    binding: String,
    choices: Vec<Target>,
    verified_until: DateTime,
    selected: Option<Target>,
    confirmation: Option<String>,
    version: Option<String>,
    deadline: Option<DateTime>,
    status: String,
    completed_at: Option<DateTime>,
}

fn decode(doc: Document, owner: &str) -> Result<Flow> {
    let row: Record = deserialize_from_document(doc).map_err(storage)?;
    if row.binding != owner { return Err(ABSENT); }
    Ok(Flow {
        id: row.id, choices: row.choices, until: time(row.verified_until)?, selected: row.selected,
        confirmation: row.confirmation, version: row.version, deadline: row.deadline.map(time).transpose()?,
        status: row.status, completed: row.completed_at.is_some(),
    })
}

fn verified(owner: &str, hash: &str) -> Document {
    doc!{"binding":owner,"choices.hash":hash,"verifiedUntil":{"$gt":DateTime::now()},"status":{"$in":["verified","ready"]}}
}

fn credential(owner: &str, hash: &str) -> Document {
    doc!{"binding":owner,"confirmation":hash,"deadline":{"$gt":DateTime::now()}}
}

impl Hub {
    async fn flow(&self, owner: &str, query: Document) -> Result<Flow> {
        decode(self.rows(FLOWS).find_one(query).await.map_err(storage)?.ok_or(ABSENT)?, owner)
    }
}

#[async_trait]
impl Revocations for Hub {
    async fn verified(&self, id: String, owner: &str, targets: Vec<Target>, until: Time, expires: Time) -> Result<()> {
        let collection = self.rows(FLOWS);
        self.revocation_indexes.get_or_try_init(|| async {
            let ttl = IndexOptions::builder().expire_after(Duration::ZERO).build();
            collection.create_indexes([
                IndexModel::builder().keys(doc!{"expires":1}).options(ttl).build(),
                IndexModel::builder().keys(doc!{"binding":1}).build(),
            ]).await.map_err(storage)?;
            Ok::<_, Error>(())
        }).await?;
        let choices = targets.iter().map(serialize_to_document).collect::<std::result::Result<Vec<_>,_>>().map_err(storage)?;
        collection.insert_one(doc!{"_id":id,"binding":owner,"choices":choices,"verifiedUntil":date(until),
            "expires":date(expires),"status":"verified","_class":"com.lhs.share.hub.service.sharing.Revocation"})
            .await.map_err(storage)?;
        Ok(())
    }

    async fn choices(&self, owner: &str, selection: &str) -> Result<Flow> {
        self.flow(owner, verified(owner, selection)).await
    }

    async fn select(&self, id: &str, owner: &str, selection: Selection) -> Result<()> {
        let mut q = verified(owner, &selection.target.hash);
        q.insert("_id", id);
        let update = doc!{"$set":{"selected":serialize_to_document(&selection.target).map_err(storage)?,
            "confirmation":selection.confirmation,"request":selection.request,"version":selection.version,
            "deadline":date(selection.deadline),"status":"ready"}};
        if self.rows(FLOWS).update_one(q, update).await.map_err(storage)?.matched_count != 1 { return Err(ABSENT); }
        Ok(())
    }

    async fn claim(&self, owner: &str, confirmation: &str) -> Result<(Flow, bool)> {
        let mut q = credential(owner, confirmation);
        q.insert("status", "ready");
        let row = self.rows(FLOWS).find_one_and_update(q, doc!{"$set":{"status":"processing"}})
            .return_document(ReturnDocument::After).await.map_err(storage)?;
        match row {
            Some(row) => Ok((decode(row, owner)?, true)),
            None => Ok((self.flow(owner, credential(owner, confirmation)).await?, false)),
        }
    }

    async fn receipt(&self, owner: &str, request: &str) -> Result<Flow> {
        self.flow(owner, doc!{"binding":owner,"request":request,"expires":{"$gt":DateTime::now()}}).await
    }
}
