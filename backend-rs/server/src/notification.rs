use crate::{auth::user_id, beta::mongo, evidence::date};
use async_trait::async_trait;
use chrono::Utc;
use mongodb::{
    ClientSession, Collection, Database, IndexModel,
    bson::{Bson, DateTime, Document, deserialize_from_document, doc},
    options::IndexOptions,
};
use serde::Deserialize;
use std::sync::Arc;
use yuanhub_application::{beta, notification::*};

pub struct MongoNotifications {
    feedback: Arc<dyn FeedbackCards<ClientSession>>,
    rows: Collection<Document>,
    events: Arc<Events>,
}

fn storage<E>(_: E) -> Error { Error::Storage }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    #[serde(rename = "_id")]
    id: Bson,
    user_id: String,
    kind: String,
    title: String,
    body: String,
    ref_type: String,
    ref_id: String,
    message_index: Option<i32>,
    read_at: Option<DateTime>,
    created_at: DateTime,
    event_count: Option<i32>,
    events: Option<Vec<EventRow>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EventRow {
    kind: String,
    actor_user_id: Option<String>,
    summary: String,
    created_at: DateTime,
}

fn instant(value: DateTime) -> Result<Time> {
    Time::from_timestamp_millis(value.timestamp_millis()).ok_or(Error::Storage)
}

fn decode(doc: Document) -> Result<Notification> {
    let row: Row = deserialize_from_document(doc).map_err(storage)?;
    let id = match row.id {
        Bson::String(id) => id,
        Bson::ObjectId(id) => id.to_hex(),
        _ => return Err(Error::Storage),
    };
    let events = row.events.unwrap_or_default().into_iter().map(|e| Ok(Event {
        kind: e.kind, actor_user_id: e.actor_user_id, summary: e.summary, created_at: instant(e.created_at)?,
    })).collect::<Result<_>>()?;
    Ok(Notification {
        id, user_id: row.user_id, kind: row.kind, title: row.title, body: row.body, ref_type: row.ref_type,
        ref_id: row.ref_id, message_index: row.message_index, read_at: row.read_at.map(instant).transpose()?,
        created_at: instant(row.created_at)?, event_count: row.event_count.unwrap_or(1), events,
    })
}

fn granted_row(user: &str, campaign: &str, id: &str, now: Time) -> Document {
    doc! {
        "_id": id, "userId": user, "kind": "BETA_GRANTED",
        "title": "YuanHub 内测资格已开通",
        "body": "你已获得本轮体验资格。可前往内测页面查看状态并开始体验。",
        "refType": "BETA", "refId": campaign, "createdAt": date(now),
        "eventCount": 1, "events": [], "_class": "com.lhs.share.hub.repository.entity.Notification",
    }
}

#[async_trait]
impl beta::Notifications<ClientSession> for MongoNotifications {
    async fn granted(&self, tx: &mut ClientSession, user: &str, campaign: &str) -> beta::Result<Created> {
        let id = format!("ntf_{}", hex::encode(rand::random::<[u8; 12]>()));
        let row = granted_row(user, campaign, &id, Utc::now());
        self.rows.insert_one(row).session(tx).await.map_err(mongo)?;
        Ok(Created { user: user.into(), id })
    }

    async fn clear_granted(&self, tx: &mut ClientSession, campaign: &str) -> beta::Result<()> {
        self.rows.delete_many(doc! { "kind": "BETA_GRANTED", "refId": campaign })
            .session(tx).await.map_err(mongo)?;
        Ok(())
    }

    fn after_commit(&self, created: Created) { self.events.publish(created); }
}

fn kinds(side: Side) -> Document {
    let op = if side == Side::Manage { "$in" } else { "$nin" };
    doc! { (op): MANAGE.to_vec() }
}

// The inbox belongs to the recipient. Ticket access only controls the content projection.
fn visible(cutoff: Time, side: Option<Side>, unread: bool) -> Document {
    let mut filter = doc! {
        "createdAt": { "$gt": date(cutoff) },
        // Scalar fields are required even on bulk updates that don't decode a Row.
        "$expr": { "$and": [
            { "$eq": [{ "$type": "$userId" }, "string"] },
            { "$eq": [{ "$type": "$refType" }, "string"] },
            { "$eq": [{ "$type": "$refId" }, "string"] },
            { "$eq": [{ "$type": "$kind" }, "string"] },
            { "$eq": [{ "$type": "$createdAt" }, "date"] },
        ] },
        "$nor": [
            { "refType": "FEEDBACK", "refId": { "$regex": "^rpt_diag_" } },
            { "refType": { "$ne": "FEEDBACK" }, "kind": { "$regex": "^FEEDBACK_" } },
        ],
    };
    if unread { filter.insert("readAt", Bson::Null); }
    if let Some(side) = side { filter.insert("kind", kinds(side)); }
    filter
}

fn owned(user: &str, cutoff: Time, side: Option<Side>, unread: bool) -> Document {
    let mut filter = visible(cutoff, side, unread);
    filter.insert("userId", user);
    filter
}

impl MongoNotifications {
    pub async fn new(db: &Database, auto: bool, events: Arc<Events>, feedback: Arc<dyn FeedbackCards<ClientSession>>) -> std::result::Result<Self, &'static str> {
        let rows = db.collection("notifications");
        if auto {
            let index = |name: &str, keys| IndexModel::builder().keys(keys)
                .options(IndexOptions::builder().name(name.to_owned()).build()).build();
            rows.create_indexes([
                index("user_id_created_at_desc", doc! { "userId": 1, "createdAt": -1 }),
                index("user_id_read_at", doc! { "userId": 1, "readAt": 1 }),
            ]).await.map_err(|_| "cannot initialize notification indexes")?;
        }
        Ok(Self { rows, events, feedback })
    }

    async fn begin(&self) -> Result<ClientSession> {
        let mut tx = self.rows.client().start_session().await.map_err(storage)?;
        tx.start_transaction().await.map_err(storage)?;
        Ok(tx)
    }

    async fn count(&self, tx: &mut ClientSession, filter: Document) -> Result<u64> {
        self.rows.count_documents(filter).session(tx).await.map_err(storage)
    }

    async fn page(&self, tx: &mut ClientSession, user: &str, q: Query) -> Result<Page> {
        let cutoff = Utc::now() - RETENTION;
        let filter = |side, unread| owned(user, cutoff, side, unread);
        let selected = filter(q.side, q.unread);
        let total = self.count(tx, selected.clone()).await?;
        let mut cursor = self.rows.find(selected).sort(doc! { "createdAt": -1, "_id": -1 })
            .skip(q.offset).limit(q.size).session(&mut *tx).await.map_err(storage)?;
        let mut rows = Vec::new();
        while cursor.advance(tx).await.map_err(storage)? {
            let row = decode(cursor.deserialize_current().map_err(storage)?)?;
            rows.push(row);
        }
        let cards = self.feedback.visible(tx,user,&rows).await?;
        let notifications = rows.into_iter().map(|row|cards.project(user,row,cutoff)).collect::<Result<_>>()?;
        let unread_count = if q.unread && q.side.is_none() { total }
            else { self.count(tx, filter(None, true)).await? };
        let manage = match (unread_count, q.unread, q.side) {
            (0, _, _) => 0,
            (_, true, Some(Side::Manage)) => total,
            (_, true, Some(Side::Personal)) => unread_count.checked_sub(total).ok_or(Error::Storage)?,
            _ => self.count(tx, filter(Some(Side::Manage), true)).await?,
        };
        let personal = unread_count.checked_sub(manage).ok_or(Error::Storage)?;
        let all_total = if q.unread || q.side.is_some() { self.count(tx, filter(None, false)).await? } else { total };
        Ok(Page { notifications, total, unread_count, unread_by_side: Counts { manage, personal }, all_total })
    }

    async fn mark(&self, tx: &mut ClientSession, user: &str, id: &str) -> Result<Item> {
        let now = Utc::now();
        let cutoff = now - RETENTION;
        let mut lookup = visible(cutoff, None, false);
        lookup.insert("_id", user_id(id));
        let doc = self.rows.find_one(lookup).session(&mut *tx).await.map_err(storage)?.ok_or(Error::Missing)?;
        let mut row = decode(doc)?;
        let unread = row.read_at.is_none();
        if unread { row.read_at = Some(now); }
        if row.user_id != user { return Err(Error::Forbidden); }
        let cards = self.feedback.visible(tx,user,std::slice::from_ref(&row)).await?;
        let item = cards.project(user, row, cutoff)?;
        if unread {
            let mut filter = owned(user, cutoff, None, true);
            filter.insert("_id", user_id(id));
            let update = self.rows.update_one(filter, doc! { "$set": { "readAt": date(now) } })
                .session(tx).await.map_err(storage)?;
            if update.matched_count != 1 { return Err(Error::Storage); }
        }
        Ok(item)
    }
}

async fn finish<T>(mut tx: ClientSession, result: Result<T>) -> Result<T> {
    match result {
        Ok(value) => {
            tx.commit_transaction().await.map_err(storage)?;
            Ok(value)
        }
        Err(e) => {
            let _ = tx.abort_transaction().await;
            Err(e)
        }
    }
}

#[async_trait]
impl Store for MongoNotifications {
    async fn list(&self, user: &str, query: Query) -> Result<Page> {
        let mut tx = self.begin().await?;
        let result = self.page(&mut tx, user, query).await;
        finish(tx, result).await
    }

    async fn unread(&self, user: &str) -> Result<u64> {
        let mut tx = self.begin().await?;
        let result = self.count(&mut tx, owned(user, Utc::now() - RETENTION, None, true)).await;
        finish(tx, result).await
    }

    async fn read(&self, user: &str, id: &str) -> Result<Item> {
        let mut tx = self.begin().await?;
        let result = self.mark(&mut tx, user, id).await;
        finish(tx, result).await
    }

    async fn read_all(&self, user: &str) -> Result<i32> {
        let mut tx = self.begin().await?;
        let now = Utc::now();
        let filter = owned(user, now - RETENTION, None, true);
        let result = self.rows.update_many(filter, doc! { "$set": { "readAt": date(now) } })
            .session(&mut tx).await.map_err(storage)
            .and_then(|r| i32::try_from(r.modified_count).map_err(storage));
        finish(tx, result).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn grant() -> Document { granted_row("owner", "round", "ntf_one", Time::UNIX_EPOCH) }

    #[test]
    fn spring_row_and_owner_only_json_are_distinct() {
        let raw = grant();
        assert_eq!(raw.get_str("_class").unwrap(), "com.lhs.share.hub.repository.entity.Notification");
        assert!(!raw.contains_key("readAt") && !raw.contains_key("messageIndex"));
        assert_eq!(raw.get_i32("eventCount").unwrap(), 1);
        assert_eq!(raw.get_datetime("createdAt").unwrap().timestamp_millis(), 0);
        let cards = Cards::default();
        let cutoff = Time::UNIX_EPOCH - RETENTION;
        assert!(matches!(cards.project("other", decode(raw.clone()).unwrap(), cutoff), Err(Error::Forbidden)));
        assert!(matches!(cards.project("other", decode(raw.clone()).unwrap(), Time::UNIX_EPOCH), Err(Error::Missing)));
        let item = cards.project("owner", decode(raw).unwrap(), cutoff).unwrap();
        assert_eq!(serde_json::to_string(&item).unwrap(),
            r#"{"id":"ntf_one","kind":"BETA_GRANTED","title":"YuanHub 内测资格已开通","body":"你已获得本轮体验资格。可前往内测页面查看状态并开始体验。","ref_type":"BETA","ref_id":"round","created_at":"1970-01-01T00:00:00Z","side":"personal","event_count":1,"events":[]}"#);
    }

    #[test]
    fn legacy_missing_and_explicit_null_keep_default_count() {
        let mut raw = grant();
        raw.remove("eventCount");
        raw.remove("events");
        raw.insert("readAt", Bson::Null);
        let row = decode(raw.clone()).unwrap();
        assert!(row.read_at.is_none() && row.events.is_empty());
        assert_eq!(row.event_count, 1);
        raw.insert("eventCount", Bson::Null);
        raw.insert("events", Bson::Null);
        raw.insert("messageIndex", 2);
        raw.insert("readAt", DateTime::from_millis(123));
        let row = decode(raw).unwrap();
        assert_eq!(row.message_index, Some(2));
        assert_eq!(row.read_at.unwrap().timestamp_millis(), 123);
        assert_eq!(row.event_count, 1);
    }

    #[test]
    fn revoked_access_keeps_owned_card_without_ticket_content() {
        let mut raw = grant();
        raw.insert("refType", "FEEDBACK");
        raw.insert("kind", "FEEDBACK_ASSIGNED");
        let mut cards = Cards::default();
        let cutoff = Time::UNIX_EPOCH - RETENTION;
        let query = owned("owner", cutoff, None, true);
        assert_eq!(query.get_str("userId").unwrap(), "owner");
        assert_eq!(query.get("readAt"), Some(&Bson::Null));
        assert_eq!(query.get_document("createdAt").unwrap().get_datetime("$gt").unwrap(), &date(cutoff));
        let redacted = |cards: &Cards, doc| {
            let item = cards.project("owner",decode(doc).unwrap(),cutoff).unwrap();
            let json=serde_json::to_value(item).unwrap();
            assert_eq!(json["can_view_ticket"],false);
            assert_eq!(json["body"],"收到一条新的反馈");
            assert!(json["events"].as_array().unwrap().is_empty());
        };
        redacted(&cards,raw.clone());
        let card = FeedbackCard { summary: None, product: "product".into(), category_label: None,
            reporter_name: None, status: "OPEN".into(), actors: HashMap::new() };
        cards.personal.insert("round".into(), card);
        redacted(&cards,raw.clone());
        raw.insert("kind", "FEEDBACK_REPLY");
        raw.insert("events", vec![
            doc! { "kind": "old", "summary": "expired", "createdAt": date(cutoff) },
            doc! { "kind": "new", "summary": "recent", "createdAt": date(Time::UNIX_EPOCH), "actorUserId": "actor" },
        ]);
        raw.insert("eventCount", 40);
        let item = cards.project("owner", decode(raw.clone()).unwrap(), cutoff).unwrap();
        let json = serde_json::to_value(item).unwrap();
        assert_eq!(json["event_count"], 1);
        assert_eq!(json["events"][0]["summary"], "recent");
        assert!(json["events"][0].get("actor").is_none());
        raw.insert("refId", "rpt_diag_one");
        let card = cards.personal.remove("round").unwrap();
        cards.personal.insert("rpt_diag_one".into(), card);
        assert!(matches!(cards.project("owner",decode(raw).unwrap(),cutoff),Err(Error::Missing)));
    }
}

mod feedback {
    use super::*;
    use mongodb::options::ReturnDocument;
    use yuanhub_application::report::{self,Notice,Notifications};

    fn aggregation(n: &Notice<'_>,now: Time,id: &str) -> report::Result<(Document,Vec<Document>)> {
        let kinds = match n.kind {
            "FEEDBACK_ASSIGNED" | "FEEDBACK_MESSAGE_FROM_REPORTER" => &MANAGE[..2],
            "FEEDBACK_REPLY" | "FEEDBACK_STATUS_UPDATED" => &["FEEDBACK_REPLY","FEEDBACK_STATUS_UPDATED"],
            _ => return Err(report::Error::Storage),
        };
        let filter=doc!{"userId":n.user,"refType":"FEEDBACK","refId":n.ticket,"kind":{"$in":kinds.to_vec()},
            "readAt":null,"createdAt":{"$gt":date(now-RETENTION)}};
        let original=doc!{"kind":"$kind","summary":"$body","createdAt":"$createdAt"};
        let legacy=doc!{"$cond":[{"$ne":[{"$type":"$createdAt"},"missing"]},[original],[]]};
        let previous=doc!{"$ifNull":["$events",legacy]};
        let event=doc!{"kind":n.event.unwrap_or(n.kind),"actorUserId":n.actor,
            "summary":n.summary.as_ref().unwrap_or(&n.body),"createdAt":date(now)};
        let fields=doc!{
            "_id":{"$ifNull":["$_id",id]},"kind":n.kind,"title":{"$literal":&n.title},"body":{"$literal":&n.body},
            "createdAt":date(now),"messageIndex":n.index,
            "eventCount":{"$add":[{"$ifNull":["$eventCount",{"$size":previous.clone()}]},1]},
            "events":{"$slice":[{"$concatArrays":[previous,{"$literal":[event]}]},-20]}
        };
        Ok((filter,vec![doc!{"$set":fields}]))
    }

    #[async_trait]
    impl Notifications<ClientSession> for MongoNotifications {
        async fn merge(&self,tx: &mut ClientSession,n: Notice<'_>) -> report::Result<Created> {
            let id=format!("ntf_{}",hex::encode(rand::random::<[u8;12]>()));
            let (filter,pipeline)=aggregation(&n,Utc::now(),&id)?;
            let row=self.rows.find_one_and_update(filter,pipeline).sort(doc!{"createdAt":-1,"_id":-1})
                .upsert(true).return_document(ReturnDocument::After).session(tx).await.map_err(crate::report::mongo)?
                .ok_or(report::Error::Storage)?;
            let saved=decode(row).map_err(report::storage)?;
            if saved.user_id!=n.user || saved.ref_id!=n.ticket || saved.ref_type!="FEEDBACK" { return Err(report::Error::Storage); }
            Ok(Created { user:saved.user_id,id:saved.id })
        }
        async fn clear(&self,tx: &mut ClientSession,ticket: &str,through: Option<i32>) -> report::Result<()> {
            let mut filter=doc!{"refType":"FEEDBACK","refId":ticket,"readAt":null};
            if let Some(i)=through { filter.insert("messageIndex",doc!{"$ne":null,"$lte":i}); }
            else { filter.insert("kind",doc!{"$nin":["FEEDBACK_REPLY","FEEDBACK_STATUS_UPDATED"]}); }
            // Spring saves these cards as Notification entities, omitting null indices.
            let fields=doc!{"readAt":date(Utc::now()),"_class":"com.lhs.share.hub.repository.entity.Notification",
                "messageIndex":{"$ifNull":["$messageIndex","$$REMOVE"]}};
            self.rows.update_many(filter,vec![doc!{"$set":fields}]).session(tx).await.map_err(crate::report::mongo)?;
            Ok(())
        }
        fn publish(&self,created: Created) { self.events.publish(created); }
    }

    #[test]
    fn literal_content_and_separate_aggregation_keys() {
        let n=Notice { user:"u",actor:"a",ticket:"t",kind:"FEEDBACK_REPLY",title:"$title".into(),body:"$body".into(),
            summary:None,event:None,index:None };
        let (filter,p)=aggregation(&n,Time::UNIX_EPOCH,"ntf_test").unwrap();
        assert_eq!(filter.get_document("kind").unwrap(),&doc!{"$in":["FEEDBACK_REPLY","FEEDBACK_STATUS_UPDATED"]});
        let set=p[0].get_document("$set").unwrap();
        assert_eq!(set.get_document("body").unwrap(),&doc!{"$literal":"$body"});
        let slice=set.get_document("events").unwrap().get_array("$slice").unwrap();
        assert_eq!(slice[1],Bson::Int32(-20));
        let concat=slice[0].as_document().unwrap().get_array("$concatArrays").unwrap();
        assert_eq!(concat[1].as_document().unwrap().get_array("$literal").unwrap()[0].as_document().unwrap().get_str("summary").unwrap(),"$body");
    }
}
