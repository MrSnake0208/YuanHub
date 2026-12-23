//! The identity row is authoritative even when the Hub transaction needs a retry.
use crate::{
    account::{Hub, Session}, accounts::MongoAccounts, auth::{account, user_id},
    evidence::{date, storage}, media::Storage,
};
use chrono::{DateTime, TimeDelta, Utc};
use mongodb::{Collection, bson::{Bson, Document, doc}, options::ReturnDocument};
use serde_json::{Value, json};
use std::sync::Arc;
use yuanhub_application::{
    account::{Store, Work, events}, auth::User, consent::{Accounts, Error, Result, Service},
    notification, user::{Closure, ClosureError, ClosureResult, Purpose},
};

mod cleanup;
#[cfg(test)]
mod tests;

const PERIOD: TimeDelta = TimeDelta::hours(72);
const TOKENS: [(&str, &str); 3] = [
    ("open_api_token", "userId"), ("operator_match_connection", "userId"),
    ("integration_tokens", "ownerUserId"),
];

// The same unique key serializes grants and the final eligibility check across instances.
// The startup index creates this collection before either transaction can implicitly create it.
pub(crate) async fn guard_access(db: &mongodb::Database, tx: &mut mongodb::ClientSession, id: &str) -> Result<()> {
    if id.trim().is_empty() { return Err(Error::Storage); }
    let guards = db.collection::<Document>("account_closure_guards");
    let key = doc!{"_id":user_id(id)};
    guards.update_one(key, doc!{"$inc":{"revision":1_i64},"$set":{"expiresAt":date(Utc::now()+TimeDelta::days(1))}}).upsert(true)
        .session(tx).await.map_err(storage)?;
    Ok(())
}

fn log_id(id: &str) -> &str {
    if id.contains('@') || id.chars().any(char::is_control) { "invalid" } else { id }
}

pub struct Lifecycle {
    pub users: Arc<MongoAccounts>,
    pub hub: Arc<Hub>,
    pub service: Arc<Service>,
    pub accounts: Arc<events::Events>,
    pub notifications: Arc<notification::Events>,
    pub media: Arc<Storage>,
}

pub(crate) struct State {
    requested: DateTime<Utc>,
    pub deadline: DateTime<Utc>,
    closing: bool,
    revoked: bool,
}

fn instant(d: &Document, field: &str) -> Result<DateTime<Utc>> {
    DateTime::from_timestamp_millis(d.get_datetime(field).map_err(storage)?.timestamp_millis())
        .ok_or(Error::Storage)
}

pub(crate) fn state(row: &Document) -> Result<Option<State>> {
    if !row.contains_key("closure") { return Ok(None); }
    let d = row.get_document("closure").map_err(storage)?;
    let requested = instant(d, "requestedAt")?;
    let deadline = instant(d, "deadline")?;
    if requested.checked_add_signed(PERIOD) != Some(deadline) { return Err(Error::Storage); }
    let closing = match d.get_str("state").map_err(storage)? {
        "COOLING" => false,
        "CLOSING" => true,
        _ => return Err(Error::Storage),
    };
    let revoked = d.get_bool("revoked").map_err(storage)?;
    if closing {
        if !revoked || d.len() != 6 || deadline > Utc::now() { return Err(Error::Storage); }
        uuid::Uuid::parse_str(d.get_str("lease").map_err(storage)?).map_err(storage)?;
        instant(d, "leaseUntil")?;
    } else if d.len() != 4 { return Err(Error::Storage); }
    Ok(Some(State { requested, deadline, closing, revoked }))
}

// Scalar equality in a regular Mongo query can also match an array containing the ID.
pub(crate) fn owned(field: &str, id: &str) -> Result<Document> {
    if id.trim().is_empty() { return Err(Error::Storage); }
    Ok(doc!{(field):id, "$expr":{"$eq":[format!("${field}"),{"$literal":id}]}})
}

fn email(row: &Document) -> Result<&str> {
    row.get_str("email").ok().filter(|s| s.rsplit_once('@').is_some_and(|(name, host)|
        !name.is_empty() && !host.is_empty()) && !s.chars().any(char::is_control)).ok_or(Error::Storage)
}

fn cooling(s: &State) -> Value {
    json!({"state":"cooling","requested_at":s.requested,"deadline":s.deadline})
}

impl Lifecycle {
    fn identities(&self) -> &Collection<Document> { &self.users.identity.users }

    async fn row(&self, id: &str) -> Result<Document> {
        let row = self.identities().find_one(doc!{"_id":user_id(id)}).await.map_err(storage)?.ok_or(Error::Login)?;
        let user = account(&row).map_err(storage)?;
        if user.id != id || user.status <= 0 || state(&row)?.is_some_and(|s| s.closing || s.deadline <= Utc::now()) {
            return Err(Error::Login);
        }
        Ok(row)
    }

    async fn blocked(&self, id: &str) -> Result<bool> {
        for table in ["admin_role_bindings", "feedback_access_grants"] {
            if self.hub.rows(table).find_one(doc!{"_id":{"$in":[user_id(id),id]}}).await.map_err(storage)?.is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    async fn eligible(&self, id: &str) -> std::result::Result<Document, ClosureError> {
        let row = self.row(id).await?;
        if row.contains_key("closure") { return Err(Error::Login.into()); }
        if self.blocked(id).await? { return Err(ClosureError::Admin); }
        Ok(row)
    }

    async fn revoke(&self, id: &str, generation: &Document) -> Result<()> {
        let mut tx = Session {
            db: self.hub.db.clone(),
            session: self.hub.db.client().start_session().await.map_err(storage)?,
        };
        tx.session.start_transaction().await.map_err(storage)?;
        for row in tx.list(id).await.map_err(storage)? {
            tx.retire_for_deletion(&row).await.map_err(storage)?;
        }
        for (table, field) in TOKENS {
            self.hub.rows(table).delete_many(owned(field, id)?).session(&mut tx.session).await.map_err(storage)?;
        }
        // Never let a delayed retry revoke credentials created after cancellation.
        let filter = doc!{"_id":user_id(id),"closure.state":"COOLING",
            "closure.requestedAt":generation.get_datetime("requestedAt").map_err(storage)?,
            "closure.deadline":generation.get_datetime("deadline").map_err(storage)?};
        if self.identities().find_one(filter.clone()).await.map_err(storage)?.is_none() { return Err(Error::Login); }
        tx.session.commit_transaction().await.map_err(storage)?;
        self.identities().update_one(filter, doc!{"$set":{"closure.revoked":true}}).await.map_err(storage)?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl Closure for Lifecycle {
    async fn overview(&self, id: &str) -> ClosureResult {
        let row = self.row(id).await?;
        let (local, host) = email(&row)?.rsplit_once('@').ok_or(Error::Storage)?;
        let masked = format!("{}***@{host}", local.chars().next().ok_or(Error::Storage)?);
        let profiles = self.hub.work(false).await.map_err(storage)?.list(id).await.map_err(storage)?;
        let mut value = if let Some(s) = state(&row)? { cooling(&s) } else { json!({"state":"open"}) };
        let mut connections = 0;
        let mut shares = 0;
        if !row.contains_key("closure") {
            for (table, field) in TOKENS {
                let mut q = owned(field, id)?;
                if table == "integration_tokens" {
                    q.extend(doc!{"enabled":true,"revokedAt":null,"$or":[{"expiresAt":null},{"expiresAt":{"$gt":date(Utc::now())}}]});
                }
                connections += self.hub.rows(table).count_documents(q).await.map_err(storage)?;
            }
            shares = profiles.iter().filter(|a| !a.grant.effective().is_empty()).count();
            if self.blocked(id).await? { value["blocked_reason"] = json!("admin_role"); }
        }
        value["email_masked"] = json!(masked);
        value["accounts"] = json!(profiles.iter().map(|a| json!({"name":a.name,"game":a.game})).collect::<Vec<_>>());
        value["share_count"] = json!(shares);
        value["connection_count"] = json!(connections);
        Ok(value)
    }

    async fn code(&self, id: &str) -> ClosureResult {
        let row = self.eligible(id).await?;
        let address = email(&row)?;
        if !self.users.closure_code_available() { return Err(ClosureError::MailUnavailable); }
        if !self.users.reserve(address, Purpose::Closure).await? { return Err(Error::Delivery.into()); }
        self.users.deliver(address.into(), Purpose::Closure, Some(id.into()));
        Ok(json!({}))
    }

    async fn apply(&self, user: &User, password: String, code: String) -> ClosureResult {
        let id = &user.id;
        let row = self.eligible(id).await?;
        let address = email(&row)?;
        let encoded = row.get_str("password").map_err(storage)?;
        if account(&row).map_err(storage)?.password_changed != user.password_changed { return Err(Error::Login.into()); }
        self.users.check_code(address).await?;
        if !self.users.matches(password, encoded.into()).await? {
            return Err(Error::Business(400, "密码错误".into()).into());
        }
        let mut guard = self.hub.db.client().start_session().await.map_err(storage)?;
        guard.start_transaction().await.map_err(storage)?;
        guard_access(&self.hub.db, &mut guard, id).await?;
        if self.blocked(id).await? { return Err(ClosureError::Admin); }
        self.users.verify(address, Purpose::Closure, &code, Some(id.clone())).await?;
        let now = Utc::now();
        let closure = doc!{"state":"COOLING","requestedAt":date(now),"deadline":date(now + PERIOD),"revoked":false};
        let q = doc!{"_id":user_id(id),"closure":{"$exists":false},"password":encoded,"email":address,
            "pwdUpdateTime":row.get("pwdUpdateTime").cloned().unwrap_or(Bson::Null),"status":user.status};
        let saved = self.identities().find_one_and_update(q, doc!{"$set":{"closure":&closure,"pwdUpdateTime":date(now)}})
            .return_document(ReturnDocument::After).await.map_err(storage)?.ok_or(Error::Login)?;
        let _ = guard.abort_transaction().await;
        self.accounts.disconnect(id);
        self.notifications.disconnect(id);
        let s = state(&saved)?.ok_or(Error::Storage)?;
        if self.revoke(id, &closure).await.is_err() {
            tracing::warn!(user_id=%log_id(id), step="revoke", "account closure will retry");
        }
        self.users.notify(address.into(), crate::mail::ClosureNotice::requested(s.deadline));
        Ok(cooling(&s))
    }

    async fn cancel(&self, id: &str) -> ClosureResult {
        let row = self.row(id).await?;
        if state(&row)?.is_some() {
            let original = row.get_document("closure").map_err(storage)?;
            // Recheck all credentials even after a successful initial revocation.
            if let Err(e) = self.revoke(id, original).await {
                if self.row(id).await?.contains_key("closure") { return Err(e.into()); }
                return Ok(json!({"state":"open"}));
            }
            let mut revoked = original.clone();
            revoked.insert("revoked",true);
            let q = doc!{"_id":user_id(id),"closure":revoked,"$expr":{"$gt":["$closure.deadline","$$NOW"]}};
            if self.identities().update_one(q, doc!{"$unset":{"closure":""}}).await.map_err(storage)?.matched_count != 1
                && self.row(id).await?.contains_key("closure") { return Err(Error::Login.into()); }
        }
        Ok(json!({"state":"open"}))
    }
}
