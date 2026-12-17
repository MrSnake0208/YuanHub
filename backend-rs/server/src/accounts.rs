use crate::{
    auth::{MongoIdentity, account, attempt_key, user_id},
    evidence::{EVENTS, FLOWS, Scope, active, date, optional_string, storage},
    mail::Sender,
    scripts::CONSUME_EMAIL_CODE,
};
use async_trait::async_trait;
use chrono::Utc;
use mongodb::{Collection, Database, IndexModel, bson::{Document, doc}, options::IndexOptions};
use rand::Rng;
use redis::{Script, cmd};
use sha2::{Digest, Sha256};
use std::{sync::Arc, time::Duration};
use tokio::sync::{OnceCell, watch};
use yuanhub_application::{
    auth::{Failure, IdentityStore, User},
    consent::{Accounts, Binding, Error, Flow, Result, Work},
    documents::{Catalog, Time},
    user::Purpose,
};

pub fn load_catalog(checksum: Option<&str>, controlled: bool) -> std::result::Result<Catalog, &'static str> {
    let Some(hash) = checksum else {
        return if controlled { Err("missing document checksum") } else { Ok(Catalog::default()) };
    };
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return Err("invalid document checksum");
    }
    let path = std::path::Path::new("shared/documents").join(format!("{hash}.json"));
    let meta = path.symlink_metadata().map_err(|_| "missing document package")?;
    if !meta.is_file() || !(1..=4_194_304).contains(&meta.len()) { return Err("invalid document package"); }
    let bytes = std::fs::read(path).map_err(|_| "cannot read document package")?;
    if hex::encode(Sha256::digest(&bytes)) != hash { return Err("document checksum mismatch"); }
    Catalog::parse(&bytes, Utc::now()).map_err(|_| "invalid document package")
}

pub struct MongoAccounts {
    identity: Arc<MongoIdentity>,
    db: Database,
    flows: Collection<Document>,
    registration_indexes: OnceCell<()>,
    owner_index: OnceCell<()>,
    sender: Arc<Sender>,
    deliveries: watch::Sender<()>,
    ttl: u64,
}

fn index(keys: Document, options: IndexOptions) -> IndexModel {
    IndexModel::builder().keys(keys).options(options).build()
}

fn code_key(email: &str, purpose: Purpose, registration: Option<String>) -> String {
    let mut hash = Sha256::new();
    hash.update(email.as_bytes());
    if let Some(value) = registration {
        hash.update([0]);
        hash.update(value.as_bytes());
    }
    format!("email-code:{}:{}", purpose.key(), hex::encode(hash.finalize()))
}

fn random_code() -> String {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut rng = rand::rng();
    (0..6).map(|_| alphabet[rng.random_range(0..alphabet.len())] as char).collect()
}

async fn exact(identity: &MongoIdentity, email: &str) -> Result<Option<User>> {
    let mut cursor = identity.users.find(doc! { "email": email }).limit(2).await.map_err(storage)?;
    if !cursor.advance().await.map_err(storage)? { return Ok(None); }
    let row = cursor.deserialize_current().map_err(storage)?;
    if row.get_str("email").map_err(storage)? != email || cursor.advance().await.map_err(storage)? {
        return Err(Error::Storage);
    }
    Ok(Some(account(&row).map_err(storage)?))
}

impl MongoAccounts {
    /// Wait after the HTTP server stops accepting work. Each delivery owns one receiver.
    pub async fn drain_mail(&self) {
        self.deliveries.closed().await;
    }

    pub async fn new(identity: Arc<MongoIdentity>, db: Database, sender: Sender, ttl: u64, auto: bool)
        -> std::result::Result<Self, &'static str>
    {
        if ttl == 0 { return Err("invalid code lifetime"); }
        if auto {
            // Spring names @Indexed after the property. Preserve earlier Rust names in place,
            // still asking Mongo to verify both definitions including the unique email constraint.
            let names = match identity.users.list_index_names().await {
                Ok(names) => names,
                Err(e) if crate::evidence::code(&e) == Some(26) => Vec::new(), // collection not created yet
                Err(_) => return Err("cannot inspect account indexes"),
            };
            let name = |field: &str| {
                let old = format!("{field}_1");
                if names.contains(&old) { old } else { field.to_owned() }
            };
            identity.users.create_indexes([
                index(doc! { "userName": 1 }, IndexOptions::builder().name(name("userName")).build()),
                index(doc! { "email": 1 }, IndexOptions::builder().name(name("email")).unique(true).build()),
            ]).await.map_err(|_| "cannot initialize account indexes")?;
        } else {
            // Registration requires the unique email constraint even on pre-provisioned databases.
            let mut indexes = identity.users.list_indexes().await.map_err(|_| "cannot inspect account indexes")?;
            let mut unique = false;
            while indexes.advance().await.map_err(|_| "cannot read account indexes")? {
                let model = indexes.deserialize_current().map_err(|_| "invalid account index")?;
                if model.keys == doc! { "email": 1 } && model.options.is_some_and(|o|
                    o.unique == Some(true) && o.partial_filter_expression.is_none())
                { unique = true; }
            }
            if !unique { return Err("missing unique email index"); }
        }
        Ok(Self { identity, flows: db.collection(FLOWS), db, sender: Arc::new(sender), ttl,
            deliveries: watch::Sender::new(()),
            registration_indexes: OnceCell::new(), owner_index: OnceCell::new() })
    }
}

#[async_trait]
impl Accounts for MongoAccounts {
    async fn work(&self, transactional: bool) -> Result<Box<dyn Work>> {
        let session = if transactional {
            self.owner_index.get_or_try_init(|| async {
                self.db.collection::<Document>(EVENTS).create_index(index(doc! { "owner": 1 },
                    IndexOptions::default())).await.map_err(storage)?;
                Ok::<_, Error>(())
            }).await?;
            let mut session = self.db.client().start_session().await.map_err(storage)?;
            session.start_transaction().await.map_err(storage)?;
            Some(session)
        } else { None };
        Ok(Box::new(Scope { db: self.db.clone(), session }))
    }

    async fn create_flow(&self, id: &str, lookup: &str, until: Time, expires: Time) -> Result<()> {
        self.registration_indexes.get_or_try_init(|| async {
            self.flows.create_indexes([
                index(doc! { "lookup": 1 }, IndexOptions::builder().unique(true).build()),
                index(doc! { "expires": 1 }, IndexOptions::builder().expire_after(Duration::ZERO).build()),
            ]).await.map_err(storage)?;
            Ok::<_, Error>(())
        }).await?;
        self.flows.insert_one(doc! { "_id": id, "lookup": lookup, "validUntil": date(until),
            "expires": date(expires), "generation": 0_i64, "submitted": false, "cancelled": false,
            "_class": "com.lhs.share.hub.service.consent.Registration" }).await.map_err(storage)?;
        Ok(())
    }

    async fn active(&self, id: &str, at: Time) -> Result<Option<Flow>> {
        self.flows.find_one(active(id, at)).await.map_err(storage)?.map(|row| Ok(Flow {
            generation: row.get_i64("generation").map_err(storage)?,
            email_hash: optional_string(&row, "emailHash")?, delivery: optional_string(&row, "delivery")?,
        })).transpose()
    }

    async fn submitted(&self, binding: &Binding, proof: &str) -> Result<bool> {
        let row = self.flows.find_one(doc! { "_id": &binding.id, "validUntil": { "$gt": date(Utc::now()) },
            "cancelled": false, "submitted": true, "generation": binding.generation }).await.map_err(storage)?;
        Ok(row.is_some_and(|r| r.get_str("submission").ok() == Some(proof)))
    }

    async fn advance(&self, binding: Binding, delivery: String) -> Result<()> {
        let mut filter = active(&binding.id, binding.at);
        filter.insert("generation", binding.generation);
        let update = doc! { "$inc": { "generation": 1_i64 }, "$set": {
            "emailHash": binding.email_hash, "delivery": delivery } };
        if self.flows.update_one(filter, update).await.map_err(storage)?.matched_count != 1 {
            return Err(Error::Conflict);
        }
        Ok(())
    }

    async fn cancel(&self, id: String) -> Result<()> {
        self.flows.update_one(active(&id, Utc::now()), doc! { "$set": { "cancelled": true },
            "$unset": { "emailHash": "", "delivery": "" } }).await.map_err(storage)?;
        Ok(())
    }

    async fn result(&self, lookup: String) -> Result<&'static str> {
        let filter = doc! { "lookup": lookup, "expires": { "$gt": date(Utc::now()) } };
        let Some(row) = self.flows.find_one(filter).await.map_err(storage)? else { return Ok("unknown"); };
        Ok(if row.get_bool("submitted").map_err(storage)? { "completed" }
            else if row.get_bool("cancelled").map_err(storage)?
                || row.get_datetime("validUntil").map_err(storage)?.timestamp_millis() <= Utc::now().timestamp_millis()
            { "expired" } else { "not_confirmed" })
    }

    async fn check_code(&self, email: &str) -> Result<()> {
        self.identity.check_attempts("code", email).await.map_err(|e| match e {
            Failure::MailLimit(s) => Error::Rate(s),
            _ => Error::Storage,
        })
    }

    async fn reserve(&self, email: &str, purpose: Purpose) -> Result<bool> {
        let key = attempt_key(&format!("delivery:{}", purpose.key()), email);
        let ok: Option<String> = cmd("SET").arg(key).arg("1").arg("NX").arg("EX").arg(60)
            .query_async(&mut self.identity.redis.clone()).await.map_err(storage)?;
        Ok(ok.is_some())
    }

    fn deliver(&self, email: String, purpose: Purpose, registration: Option<String>) {
        let (identity, sender, ttl) = (self.identity.clone(), self.sender.clone(), self.ttl);
        let pending = self.deliveries.subscribe();
        tokio::spawn(async move {
            let _pending = pending;
            let send = async {
                let exists = exact(&identity, &email).await?.is_some();
                if (purpose == Purpose::Register) == exists { return Ok(()); }
                let code = random_code();
                cmd("SET").arg(code_key(&email, purpose, registration)).arg(format!("5:{code}"))
                    .arg("EX").arg(ttl).query_async::<()>(&mut identity.redis.clone()).await.map_err(storage)?;
                sender.send(&email, purpose, &code).await.map_err(storage)
            };
            if send.await.is_err() { tracing::error!("code delivery failed"); }
        });
    }

    async fn verify(&self, email: &str, purpose: Purpose, code: &str, registration: Option<String>) -> Result<()> {
        let result: i64 = Script::new(CONSUME_EMAIL_CODE).key(code_key(email, purpose, registration))
            .arg(code.to_uppercase()).invoke_async(&mut self.identity.redis.clone()).await.map_err(storage)?;
        if result != 1 { return Err(Error::Business(401, "验证码错误".into())); }
        Ok(())
    }

    async fn by_email(&self, email: &str) -> Result<Option<User>> { exact(&self.identity, email).await }

    async fn password(&self, id: &str) -> Result<(User, String)> {
        let row = self.identity.users.find_one(doc! { "_id": user_id(id) }).await.map_err(storage)?
            .ok_or(Error::Storage)?;
        let user = account(&row).map_err(storage)?;
        if user.id != id { return Err(Error::Storage); }
        Ok((user, row.get_str("password").map_err(storage)?.into()))
    }

    async fn matches(&self, raw: String, encoded: String) -> Result<bool> {
        tokio::task::spawn_blocking(move || encoded.len() == 60
            && ["$2a$", "$2b$", "$2y$"].iter().any(|prefix| encoded.starts_with(prefix))
            && bcrypt::verify(raw, &encoded).unwrap_or(false)).await.map_err(storage)
    }

    async fn encode(&self, raw: String) -> Result<String> {
        tokio::task::spawn_blocking(move || bcrypt::hash_with_result(raw, 10)
            .map(|hash| hash.format_for_version(bcrypt::Version::TwoA)).map_err(storage)).await.map_err(storage)?
    }

    async fn change(&self, id: &str, previous: String, encoded: String) -> Result<()> {
        let filter = doc! { "_id": user_id(id), "password": previous };
        let update = doc! { "$set": { "password": encoded, "pwdUpdateTime": date(Utc::now()) } };
        if self.identity.users.update_one(filter, update).await.map_err(storage)?.modified_count != 1 {
            return Err(Error::Business(409, "密码已变更，请重试".into()));
        }
        Ok(())
    }

    async fn rename(&self, id: &str, name: &str) -> Result<()> {
        let update = doc! { "$set": { "userName": name } };
        if self.identity.users.update_one(doc! { "_id": user_id(id) }, update).await.map_err(storage)?.matched_count != 1 {
            return Err(Error::Storage);
        }
        Ok(())
    }

    async fn profile(&self, id: &str) -> Result<Option<User>> {
        self.identity.users.find_one(doc! { "_id": user_id(id) }).projection(doc! { "password": 0, "email": 0 })
            .await.map_err(storage)?.map(|row| account(&row).map_err(storage)).transpose()
    }

    async fn search(&self, name: &str, skip: u64, limit: i64) -> Result<Vec<User>> {
        let escaped = format!(r"\Q{}\E", name.replace(r"\E", r"\E\\E\Q"));
        let filter = doc! { "userName": { "$regex": escaped, "$options": "i" }, "status": 1 };
        let mut cursor = self.identity.users.find(filter).projection(doc! { "password": 0, "email": 0 })
            .skip(skip).limit(limit).await.map_err(storage)?;
        let mut users = Vec::new();
        while cursor.advance().await.map_err(storage)? {
            let row = cursor.deserialize_current().map_err(storage)?;
            let mut user = account(&row).map_err(storage)?;
            // Spring projects directly to MaaUserInfo, whose absent activated constructor field defaults to false.
            user.status = if row.get_bool("activated").unwrap_or(false) { 1 } else { 0 };
            users.push(user);
        }
        Ok(users)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delivery_throttle_and_code_have_different_identity_rules() {
        let email = ["Player", "example.com"].join("@");
        let lower = email.to_lowercase();
        assert_eq!(attempt_key("code", &email), attempt_key("code", &lower));
        let key = |name: &str, binding| code_key(name, Purpose::Register, binding);
        assert_ne!(key(&email, None), key(&lower, None));
        assert_ne!(key(&email, None), code_key(&email, Purpose::Reset, None));
        assert_eq!(key(&email, Some("flow:1".into())), key(&format!("{email}\0flow:1"), None));
        assert_ne!(key(&email, Some("flow:2".into())), key(&email, Some("flow:1".into())));
    }
}
