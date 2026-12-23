use crate::{scripts::ACCESS_LIMIT, store::Stores};
use async_trait::async_trait;
use mongodb::{
    Collection,
    bson::{Bson, DateTime, Document, doc, oid::ObjectId},
};
use redis::{Script, aio::ConnectionManager, cmd};
use sha2::{Digest, Sha256};
use tokio::sync::OnceCell;
use uuid::Uuid;
use yuanhub_application::auth::{Failure, IdentityStore, Result, Session, User, WINDOW_MS};

pub struct MongoIdentity {
    pub(crate) users: Collection<Document>,
    sessions: Collection<Document>,
    index: OnceCell<()>,
    pub(crate) redis: ConnectionManager,
    missing_password: String,
}

fn storage<E>(_: E) -> Failure {
    Failure::Storage
}

pub(crate) fn user_id(id: &str) -> Bson {
    ObjectId::parse_str(id).map(Bson::ObjectId).unwrap_or_else(|_| Bson::String(id.into()))
}

pub(crate) fn account(row: &Document) -> Result<User> {
    let id = match row.get("_id") {
        Some(Bson::ObjectId(oid)) => oid.to_hex(),
        // Spring reads 24-hex @Id values as ObjectId. Never issue a session for
        // a distinct string row which would resolve to another account on read.
        Some(Bson::String(id)) if !id.trim().is_empty() && ObjectId::parse_str(id).is_err() => id.clone(),
        _ => return Err(Failure::Storage),
    };
    let integer = |key: &str| match row.get(key) {
        None | Some(Bson::Null) => Ok(0),
        Some(Bson::Int32(value)) => Ok(*value),
        _ => Err(Failure::Storage),
    };
    Ok(User {
        id,
        name: row.get_str("userName").map_err(storage)?.into(),
        status: integer("status")?,
        closure_deadline: crate::closure::state(row).map_err(storage)?.map(|s| s.deadline),
        password_changed: match row.get("pwdUpdateTime") {
            None | Some(Bson::Null) => i64::MIN,
            Some(Bson::DateTime(date)) => date.timestamp_millis(),
            _ => return Err(Failure::Storage),
        },
        following: integer("followingCount")?,
        fans: integer("fansCount")?,
    })
}

fn new_session(id: &str, owner: &str, start: i64, current: i64, expires: i64) -> Document {
    doc! { "_id": id, "user": owner, "start": start, "current": current,
           "expires": DateTime::from_millis(expires) }
}

fn session(row: &Document, owner: &str) -> Result<Session> {
    if row.get_str("user").map_err(storage)? != owner || !matches!(row.get("revoked"), None | Some(Bson::Null)) {
        return Err(Failure::Invalid);
    }
    Ok(Session {
        start: row.get_i64("start").map_err(storage)?,
        current: row.get_i64("current").map_err(storage)?,
        previous: match row.get("previous") {
            None | Some(Bson::Null) => None,
            Some(Bson::Int64(n)) => Some(*n),
            _ => return Err(Failure::Storage),
        },
        acknowledged: match row.get("acknowledged") {
            None => false,
            Some(Bson::Boolean(b)) => *b,
            _ => return Err(Failure::Storage),
        },
        expires: row.get_datetime("expires").map_err(storage)?.timestamp_millis(),
    })
}

fn rotation(id: &str, owner: &str, issued: i64, now: i64, expires: i64) -> (Document, Document) {
    let mut filter = doc! { "_id": id, "user": owner, "current": issued };
    let changes = if now.saturating_sub(issued) >= WINDOW_MS {
        filter.insert("revoked", Bson::Null);
        doc! { "previous": issued, "current": now, "acknowledged": false, "expires": DateTime::from_millis(expires) }
    } else {
        doc! { "acknowledged": true }
    };
    (filter, doc! { "$set": changes })
}

pub(crate) fn attempt_key(action: &str, email: &str) -> String {
    let digest = Sha256::digest(email.trim().to_lowercase().as_bytes());
    format!("auth-attempt:{action}:{}", hex::encode(digest))
}

impl MongoIdentity {
    pub fn new(stores: &Stores) -> Result<Self> {
        Ok(Self {
            users: stores.maa.collection("maa_user"),
            sessions: stores.hub.collection("login_session"),
            index: OnceCell::new(),
            redis: stores.redis.clone(),
            missing_password: bcrypt::hash(Uuid::new_v4().to_string(), 10).map_err(storage)?,
        })
    }

    async fn sessions(&self) -> Result<&Collection<Document>> {
        self.index.get_or_try_init(|| async {
            let index = crate::indexes::single("sessions", self.sessions.name()).map_err(storage)?;
            self.sessions.create_index(index).await.map_err(storage)?;
            Ok::<(), Failure>(())
        }).await?;
        Ok(&self.sessions)
    }

    async fn increment(&self, key: &str, seconds: u64) -> Result<i64> {
        Script::new(ACCESS_LIMIT).key(key).arg(seconds)
            .invoke_async(&mut self.redis.clone()).await.map_err(storage)
    }
}

#[async_trait]
impl IdentityStore for MongoIdentity {
    async fn limit(&self, key: &str, times: i64, seconds: u64) -> Result<()> {
        if self.increment(key, seconds).await? > times {
            return Err(Failure::IpLimit(seconds));
        }
        Ok(())
    }

    async fn check_attempts(&self, action: &str, email: &str) -> Result<()> {
        let key = attempt_key(action, email);
        if self.increment(&key, 120).await? > 16 {
            // Spring converts PTTL to whole seconds. Redis TTL rounds to the nearest second.
            let millis = cmd("PTTL").arg(key).query_async::<i64>(&mut self.redis.clone()).await.map_err(storage)?;
            return Err(Failure::MailLimit((millis / 1000).max(1) as u64));
        }
        Ok(())
    }

    async fn clear_attempts(&self, email: &str) -> Result<()> {
        cmd("DEL").arg(attempt_key("login", email)).query_async::<i64>(&mut self.redis.clone()).await.map_err(storage)?;
        Ok(())
    }

    async fn credentials(&self, email: &str, password: String) -> Result<User> {
        let mut rows = self.users.find(doc! { "email": email }).limit(2).await.map_err(storage)?;
        let row = if rows.advance().await.map_err(storage)? {
            let row = rows.deserialize_current().map_err(storage)?;
            if rows.advance().await.map_err(storage)? || row.get_str("email").map_err(storage)? != email {
                return Err(Failure::Storage);
            }
            Some(row)
        } else {
            None
        };
        let hash = match &row {
            Some(row) => row.get_str("password").map_err(storage)?.to_owned(),
            None => self.missing_password.clone(),
        };
        let matches = tokio::task::spawn_blocking(move || {
            // BCryptPasswordEncoder excludes the 2x variant accepted by bcrypt.
            hash.len() == 60 && ["$2a$", "$2b$", "$2y$"].iter().any(|prefix| hash.starts_with(prefix))
                && bcrypt::verify(password, &hash).unwrap_or(false)
        })
            .await.map_err(storage)?;
        account(&row.filter(|_| matches).ok_or(Failure::Credentials)?)
    }

    async fn user(&self, id: &str) -> Result<User> {
        let row = self.users.find_one(doc! { "_id": user_id(id) }).projection(doc! { "password": 0 })
            .await.map_err(storage)?.ok_or(Failure::Missing)?;
        let user = account(&row)?;
        if user.id != id { return Err(Failure::Invalid); }
        Ok(user)
    }

    async fn start(&self, id: &str, owner: &str, start: i64, current: i64, expires: i64) -> Result<()> {
        self.sessions().await?.insert_one(new_session(id, owner, start, current, expires)).await.map_err(storage)?;
        Ok(())
    }

    async fn rotate(&self, id: &str, owner: &str, issued: i64, now: i64, expires: i64) -> Result<()> {
        let (filter, update) = rotation(id, owner, issued, now, expires);
        self.sessions().await?.update_one(filter, update).await.map_err(storage)?;
        Ok(())
    }

    async fn active(&self, id: &str, owner: &str) -> Result<Session> {
        let row = self.sessions().await?.find_one(doc! { "_id": id, "user": owner, "revoked": null })
            .await.map_err(storage)?.ok_or(Failure::Invalid)?;
        session(&row, owner)
    }

    async fn acknowledge(&self, id: &str, owner: &str, current: i64) -> Result<bool> {
        let filter = doc! { "_id": id, "user": owner, "revoked": null, "current": current };
        let result = self.sessions().await?.update_one(filter, doc! { "$set": { "acknowledged": true } })
            .await.map_err(storage)?;
        Ok(result.matched_count == 1)
    }

    async fn revoke(&self, id: &str, owner: &str, expires: i64) -> Result<()> {
        if self.users.find_one(doc!{"_id":user_id(owner)}).projection(doc!{"_id":1})
            .await.map_err(storage)?.is_none() { return Ok(()); }
        let changes = doc! {
            "$set": { "revoked": true }, "$setOnInsert": { "user": owner },
            "$max": { "expires": DateTime::from_millis(expires) },
        };
        self.sessions().await?.update_one(doc! { "_id": id }, changes).upsert(true).await.map_err(storage)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kotlin_documents_keep_long_date_and_absent_fields() {
        let mut row = new_session("id", "owner", 1, 2, 3);
        assert_eq!(row.len(), 5);
        assert_eq!(row.get_i64("start").unwrap(), 1);
        assert_eq!(row.get_i64("current").unwrap(), 2);
        assert_eq!(row.get_datetime("expires").unwrap().timestamp_millis(), 3);
        assert!(session(&row, "owner").unwrap().previous.is_none());
        assert!(session(&row, "other").is_err());
        row.insert("revoked", true);
        assert!(session(&row, "owner").is_err());
        let (filter, update) = rotation("id", "owner", 2, 300_002, 310_000);
        assert_eq!(filter, doc! { "_id": "id", "user": "owner", "current": 2_i64, "revoked": null });
        assert_eq!(update.get_document("$set").unwrap().get_i64("previous").unwrap(), 2);
        assert_eq!(rotation("id", "owner", 2, 300_001, 310_000).1, doc! { "$set": { "acknowledged": true } });
    }

    #[test]
    fn spring_id_and_account_defaults() {
        let id = "0123456789abcdef01234567";
        let mut row = doc! { "_id": user_id(id), "userName": "player" };
        assert_eq!(row.get_object_id("_id").unwrap().to_hex(), id);
        assert!(account(&doc! { "_id": id, "userName": "other" }).is_err());
        assert_eq!(account(&row).unwrap().status, 0);
        row.insert("pwdUpdateTime", DateTime::from_millis(123));
        row.insert("status", 1);
        assert_eq!(account(&row).unwrap().password_changed, 123);
        row.insert("pwdUpdateTime", 123_i64);
        assert!(account(&row).is_err());
        assert_eq!(user_id("player"), Bson::String("player".into()));
    }
}
