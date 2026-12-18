use crate::auth::{account, user_id};
use async_trait::async_trait;
use chrono::Utc;
use mongodb::{
    ClientSession, Collection, Database,
    bson::{Bson, DateTime, Document, doc, oid::ObjectId},
    error::{Error as MongoError, ErrorKind, WriteFailure},
};
use yuanhub_application::{
    auth::User,
    consent::{Binding, Choice, Error, Event, Result, Work},
    documents::{Purposes, Time},
};

pub(crate) const FLOWS: &str = "yuanhub_registration";
pub(crate) const EVENTS: &str = "yuanhub_choice_events";
const CHOICES: &str = "yuanhub_choices";

pub(crate) fn date(t: Time) -> DateTime { DateTime::from_millis(t.timestamp_millis()) }
pub(crate) fn storage<E>(_: E) -> Error { Error::Storage }

pub(crate) fn code(e: &MongoError) -> Option<i32> {
    match e.kind.as_ref() {
        ErrorKind::Write(WriteFailure::WriteError(w)) => Some(w.code),
        ErrorKind::Command(c) => Some(c.code),
        _ => None,
    }
}

fn write(e: MongoError) -> Error {
    if matches!(code(&e), Some(11000 | 112 | 251)) || e.contains_label("TransientTransactionError")
        || e.contains_label("UnknownTransactionCommitResult")
    { Error::Conflict } else { Error::Storage }
}

pub(crate) fn active(id: &str, at: Time) -> Document {
    doc! { "_id": id, "submitted": false, "cancelled": false, "validUntil": { "$gt": date(at) } }
}

pub(crate) fn optional_string(row: &Document, key: &str) -> Result<Option<String>> {
    match row.get(key) {
        None | Some(Bson::Null) => Ok(None),
        Some(Bson::String(v)) => Ok(Some(v.clone())),
        _ => Err(Error::Unavailable),
    }
}

fn choice(row: &Document) -> Result<Choice> {
    let flag = |key| match row.get(key) {
        None => Ok(false),
        Some(Bson::Boolean(b)) => Ok(*b),
        _ => Err(Error::Unavailable),
    };
    let number = |key| match row.get(key) {
        None | Some(Bson::Null) => Ok(None),
        Some(Bson::Int64(n)) => Ok(Some(*n)),
        _ => Err(Error::Unavailable),
    };
    let mut purposes = Purposes::new();
    if let Some(value) = row.get("purposes") {
        for (key, n) in value.as_document().ok_or(Error::Unavailable)? {
            purposes.insert(key.clone(), n.as_i64().ok_or(Error::Unavailable)?);
        }
    }
    let changed_at = match row.get("changedAt") {
        None | Some(Bson::Null) => None,
        Some(Bson::DateTime(t)) => Some(Time::from_timestamp_millis(t.timestamp_millis()).ok_or(Error::Unavailable)?),
        _ => return Err(Error::Unavailable),
    };
    Ok(Choice {
        id: row.get_str("_id").map_err(|_| Error::Unavailable)?.into(),
        revision: number("revision")?.unwrap_or_default(), adult: flag("adult")?,
        generation: number("generation")?, accepted: optional_string(row, "accepted")?,
        notified: optional_string(row, "notified")?, purposes, upcoming: optional_string(row, "upcoming")?,
        upcoming_generation: number("upcomingGeneration")?, paused: flag("paused")?, changed_at,
        existing_account: flag("existingAccount")?, age_corrected: flag("ageCorrected")?,
    })
}

fn choice_row(c: &Choice) -> Document {
    let purposes: Document = c.purposes.iter().map(|(k, n)| (k.clone(), Bson::Int64(*n))).collect();
    let mut row = doc! { "_id": &c.id, "revision": c.revision, "adult": c.adult };
    if let Some(n) = c.generation { row.insert("generation", n); }
    if let Some(v) = &c.accepted { row.insert("accepted", v); }
    if let Some(v) = &c.notified { row.insert("notified", v); }
    row.insert("purposes", purposes);
    if let Some(v) = &c.upcoming { row.insert("upcoming", v); }
    if let Some(n) = c.upcoming_generation { row.insert("upcomingGeneration", n); }
    row.insert("paused", c.paused);
    if let Some(t) = c.changed_at { row.insert("changedAt", date(t)); }
    row.insert("existingAccount", c.existing_account);
    row.insert("ageCorrected", c.age_corrected);
    row.insert("_class", "com.lhs.share.hub.service.consent.AccountChoice");
    row
}

fn event_row(c: &Choice, e: Event<'_>) -> Result<Document> {
    let mut row = doc! { "_id": e.id, "owner": &c.id, "revision": c.revision,
        "action": e.action, "at": date(c.changed_at.ok_or(Error::Storage)?) };
    if let Some(v) = e.terms { row.insert("terms", &v.id); }
    if let Some(v) = e.privacy { row.insert("privacy", &v.id); }
    if let Some(v) = e.terms { row.insert("termsDigest", &v.sha256); }
    if let Some(v) = e.privacy { row.insert("privacyDigest", &v.sha256); }
    if let Some(v) = e.declared_adult { row.insert("declaredAdult", v); }
    row.insert("requestDigest", e.request_digest);
    row.insert("_class", "com.lhs.share.hub.service.consent.ChoiceEvent");
    Ok(row)
}

pub(crate) struct Scope {
    pub db: Database,
    pub session: Option<ClientSession>,
}

impl Scope {
    async fn find(
        &mut self, collection: &str, filter: Document, projection: Option<Document>,
    ) -> Result<Option<Document>> {
        let table: Collection<Document> = self.db.collection(collection);
        let action = table.find_one(filter);
        let action = if let Some(fields) = projection { action.projection(fields) } else { action };
        match &mut self.session {
            Some(s) => action.session(s).await,
            None => action.await,
        }.map_err(write)
    }

    async fn exists(&mut self, table: &str, filter: Document) -> Result<bool> {
        Ok(self.find(table, filter, Some(doc! { "_id": 1 })).await?.is_some())
    }
}

#[async_trait]
impl Work for Scope {
    async fn record(&mut self, user: &str, owner: &str) -> Result<Choice> {
        let filter = doc! { "_id": user_id(user), "status": { "$gt": 0 } };
        let unavailable = |_| Error::Unavailable;
        if !self.exists("maa_user", filter).await.map_err(unavailable)? {
            return Err(Error::Unavailable);
        }
        if let Some(row) = self.find(CHOICES, doc! { "_id": owner }, None).await.map_err(unavailable)? {
            return choice(&row);
        }
        if self.exists(EVENTS, doc! { "owner": owner }).await.map_err(unavailable)? {
            return Err(Error::Unavailable);
        }
        Ok(Choice { id: owner.into(), existing_account: true, ..Default::default() })
    }

    async fn previous(&mut self, id: &str, owner: &str) -> Result<Option<(String, Option<i64>)>> {
        self.find(EVENTS, doc! { "_id": id }, None).await?.map(|row| {
            if row.get_str("owner").ok() != Some(owner) { return Err(Error::Conflict); }
            let digest = row.get_str("requestDigest").map_err(storage)?.to_owned();
            Ok((digest, row.get_datetime("at").ok().map(|t| t.timestamp_millis())))
        }).transpose()
    }

    async fn save(&mut self, c: Choice, event: Event<'_>) -> Result<()> {
        let session = self.session.as_mut().ok_or(Error::Storage)?;
        let choices = self.db.collection::<Document>(CHOICES);
        let row = choice_row(&c);
        if c.revision == 1 {
            choices.insert_one(row).session(&mut *session).await.map_err(write)?;
        } else {
            let filter = doc! { "_id": &c.id, "revision": c.revision - 1 };
            let result = choices.replace_one(filter, row).session(&mut *session).await.map_err(write)?;
            if result.matched_count != 1 { return Err(Error::Conflict); }
        }
        self.db.collection::<Document>(EVENTS).insert_one(event_row(&c, event)?)
            .session(session).await.map_err(write)?;
        Ok(())
    }

    async fn submit(&mut self, binding: &Binding, proof: &str) -> Result<()> {
        let mut filter = active(&binding.id, binding.at);
        filter.insert("generation", binding.generation);
        filter.insert("emailHash", &binding.email_hash);
        let update = doc! { "$set": { "submitted": true, "submission": proof }, "$unset": { "emailHash": "", "delivery": "" } };
        let result = self.db.collection::<Document>(FLOWS).update_one(filter, update)
            .session(self.session.as_mut().ok_or(Error::Storage)?).await.map_err(write)?;
        if result.matched_count != 1 { return Err(Error::Conflict); }
        Ok(())
    }

    async fn name_exists(&mut self, name: &str) -> Result<bool> {
        self.exists("maa_user", doc! { "userName": name }).await
    }

    async fn insert(&mut self, name: &str, email: &str, password: String) -> Result<User> {
        let row = doc! { "_id": ObjectId::new(), "userName": name, "email": email, "password": password,
            "status": 1, "pwdUpdateTime": date(Utc::now()), "followingCount": 0, "fansCount": 0,
            "_class": "com.lhs.share.repository.entity.MaaUser" };
        let user = account(&row).map_err(storage)?;
        let table = self.db.collection::<Document>("maa_user");
        let insert = table.insert_one(row);
        match &mut self.session {
            Some(s) => insert.session(s).await,
            None => insert.await,
        }.map_err(|e| if code(&e) == Some(11000) {
            Error::Business(400, "用户已存在".into())
        } else { Error::Storage })?;
        Ok(user)
    }

    async fn commit(mut self: Box<Self>) -> Result<()> {
        self.session.as_mut().ok_or(Error::Storage)?.commit_transaction().await.map_err(write)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_choice_rows_omit_absent_values_and_keep_long_and_date() {
        let c = Choice { id: "example:u".into(), revision: 2, paused: true, existing_account: true,
            purposes: Purposes::from([("feedbackDevice".into(), 3)]),
            changed_at: Time::from_timestamp_millis(123), ..Default::default() };
        let row = choice_row(&c);
        assert_eq!(row.get_i64("revision").unwrap(), 2);
        assert_eq!(row.get_datetime("changedAt").unwrap().timestamp_millis(), 123);
        assert_eq!(row.get_document("purposes").unwrap().get_i64("feedbackDevice").unwrap(), 3);
        assert!(!row.contains_key("generation"));
        assert!(choice(&row).unwrap().paused);
        let event = event_row(&c, Event { id: "id".into(), action: "withdraw", terms: None,
            privacy: None, declared_adult: None, request_digest: "digest".into() }).unwrap();
        assert!(!event.contains_key("declaredAdult"));
        assert!(!event.contains_key("termsDigest"));
        assert_eq!(event.get_str("owner").unwrap(), "example:u");
        assert!(choice(&doc! { "_id": "example:u", "paused": 0 }).is_err());
    }
}
