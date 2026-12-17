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

pub struct NoFeedback;

#[async_trait]
impl FeedbackCards for NoFeedback {
    async fn visible(&self, _: &str) -> Result<Cards> { Ok(Cards::default()) }
}

pub struct MongoNotifications {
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

// Apply the same visibility predicate before counting, paginating or writing.
// The single-row lookup omits the owner only to distinguish foreign from missing.
fn visible(cards: &Cards, cutoff: Time, side: Option<Side>, unread: bool) -> Document {
    let mut allowed = vec![doc! {
        "refType": { "$ne": "FEEDBACK" }, "kind": { "$not": { "$regex": "^FEEDBACK_" } }
    }];
    for (scope, refs) in [(Side::Manage, &cards.manage), (Side::Personal, &cards.personal)] {
        if !refs.is_empty() && side.is_none_or(|s| s == scope) {
            allowed.push(doc! {
                "refType": "FEEDBACK", "kind": kinds(scope),
                "refId": { "$in": refs.keys().cloned().collect::<Vec<_>>() }
            });
        }
    }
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
        "$nor": [{ "refType": "FEEDBACK", "refId": { "$regex": "^rpt_diag_" } }],
        "$or": allowed,
    };
    if unread { filter.insert("readAt", Bson::Null); }
    if let Some(side) = side { filter.insert("kind", kinds(side)); }
    filter
}

fn owned(user: &str, cards: &Cards, cutoff: Time, side: Option<Side>, unread: bool) -> Document {
    let mut filter = visible(cards, cutoff, side, unread);
    filter.insert("userId", user);
    filter
}

impl MongoNotifications {
    pub async fn new(db: &Database, auto: bool, events: Arc<Events>) -> std::result::Result<Self, &'static str> {
        let rows = db.collection("notifications");
        if auto {
            let index = |name: &str, keys| IndexModel::builder().keys(keys)
                .options(IndexOptions::builder().name(name.to_owned()).build()).build();
            rows.create_indexes([
                index("user_id_created_at_desc", doc! { "userId": 1, "createdAt": -1 }),
                index("user_id_read_at", doc! { "userId": 1, "readAt": 1 }),
            ]).await.map_err(|_| "cannot initialize notification indexes")?;
        }
        Ok(Self { rows, events })
    }

    async fn begin(&self) -> Result<ClientSession> {
        let mut tx = self.rows.client().start_session().await.map_err(storage)?;
        tx.start_transaction().await.map_err(storage)?;
        Ok(tx)
    }

    async fn count(&self, tx: &mut ClientSession, filter: Document) -> Result<u64> {
        self.rows.count_documents(filter).session(tx).await.map_err(storage)
    }

    async fn page(&self, tx: &mut ClientSession, user: &str, cards: &Cards, q: Query) -> Result<Page> {
        let cutoff = Utc::now() - RETENTION;
        let filter = |side, unread| owned(user, cards, cutoff, side, unread);
        let selected = filter(q.side, q.unread);
        let total = self.count(tx, selected.clone()).await?;
        let mut cursor = self.rows.find(selected).sort(doc! { "createdAt": -1, "_id": -1 })
            .skip(q.offset).limit(q.size).session(&mut *tx).await.map_err(storage)?;
        let mut notifications = Vec::new();
        while cursor.advance(tx).await.map_err(storage)? {
            let row = decode(cursor.deserialize_current().map_err(storage)?)?;
            notifications.push(cards.project(user, row, cutoff)?);
        }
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

    async fn mark(&self, tx: &mut ClientSession, user: &str, cards: &Cards, id: &str) -> Result<Item> {
        let now = Utc::now();
        let cutoff = now - RETENTION;
        let mut lookup = visible(cards, cutoff, None, false);
        lookup.insert("_id", user_id(id));
        let doc = self.rows.find_one(lookup).session(&mut *tx).await.map_err(storage)?.ok_or(Error::Missing)?;
        let mut row = decode(doc)?;
        let unread = row.read_at.is_none();
        if unread { row.read_at = Some(now); }
        let item = cards.project(user, row, cutoff)?;
        if unread {
            let mut filter = owned(user, cards, cutoff, None, true);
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
    async fn list(&self, user: &str, cards: &Cards, query: Query) -> Result<Page> {
        let mut tx = self.begin().await?;
        let result = self.page(&mut tx, user, cards, query).await;
        finish(tx, result).await
    }

    async fn unread(&self, user: &str, cards: &Cards) -> Result<u64> {
        let mut tx = self.begin().await?;
        let result = self.count(&mut tx, owned(user, cards, Utc::now() - RETENTION, None, true)).await;
        finish(tx, result).await
    }

    async fn read(&self, user: &str, cards: &Cards, id: &str) -> Result<Item> {
        let mut tx = self.begin().await?;
        let result = self.mark(&mut tx, user, cards, id).await;
        finish(tx, result).await
    }

    async fn read_all(&self, user: &str, cards: &Cards) -> Result<i32> {
        let mut tx = self.begin().await?;
        let now = Utc::now();
        let filter = owned(user, cards, now - RETENTION, None, true);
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
    fn no_report_access_blocks_cards_and_all_unread_operations() {
        let mut raw = grant();
        raw.insert("refType", "FEEDBACK");
        raw.insert("kind", "FEEDBACK_ASSIGNED");
        let mut cards = Cards::default();
        let cutoff = Time::UNIX_EPOCH - RETENTION;
        let query = owned("owner", &cards, cutoff, None, true);
        assert_eq!(query.get_str("userId").unwrap(), "owner");
        assert_eq!(query.get("readAt"), Some(&Bson::Null));
        assert_eq!(query.get_document("createdAt").unwrap().get_datetime("$gt").unwrap(), &date(cutoff));
        assert_eq!(query.get_array("$or").unwrap(), &vec![Bson::Document(doc! {
            "refType": { "$ne": "FEEDBACK" }, "kind": { "$not": { "$regex": "^FEEDBACK_" } }
        })]);
        let denied = |cards: &Cards, doc| matches!(cards.project("owner", decode(doc).unwrap(), cutoff), Err(Error::Missing));
        assert!(denied(&cards, raw.clone()));
        let card = FeedbackCard { summary: None, product: "product".into(), category_label: None,
            reporter_name: None, status: "OPEN".into(), actors: HashMap::new() };
        cards.personal.insert("round".into(), card);
        assert!(denied(&cards, raw.clone()));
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
        assert!(denied(&cards, raw));
    }
}
