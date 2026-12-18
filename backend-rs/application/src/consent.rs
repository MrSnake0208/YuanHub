use crate::{auth::{Auth, Failure, Principal, User}, documents::{Time, Version}, user::{Purpose, Registration}};
use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{TimeDelta, Utc};
use serde::Serialize;
use std::sync::Arc;
pub use yuanhub_domain::consent::*;

#[derive(Serialize)]
pub struct Start {
    flow: String,
    lookup: String,
    notice: Proof,
    expires_at: Time,
}

pub struct Flow {
    pub generation: i64,
    pub email_hash: Option<String>,
    pub delivery: Option<String>,
}

pub struct Binding {
    pub id: String,
    pub email_hash: String,
    pub generation: i64,
    pub at: Time,
}

// A write scope owns one Maa connection/session. Dropping an uncommitted transaction aborts it.
#[async_trait]
pub trait Work: Send {
    async fn record(&mut self, user: &str, owner: &str) -> Result<Choice>;
    async fn previous(&mut self, id: &str, owner: &str) -> Result<Option<(String, Option<i64>)>>;
    async fn save(&mut self, choice: Choice, event: Event<'_>) -> Result<()>;
    async fn submit(&mut self, binding: &Binding, proof: &str) -> Result<()>;
    async fn name_exists(&mut self, name: &str) -> Result<bool>;
    async fn insert(&mut self, name: &str, email: &str, password: String) -> Result<User>;
    async fn commit(self: Box<Self>) -> Result<()>;
}

#[async_trait]
pub trait Accounts: Send + Sync {
    async fn work(&self, transactional: bool) -> Result<Box<dyn Work>>;
    async fn create_flow(&self, id: &str, lookup: &str, until: Time, expires: Time) -> Result<()>;
    async fn active(&self, id: &str, at: Time) -> Result<Option<Flow>>;
    async fn submitted(&self, binding: &Binding, proof: &str) -> Result<bool>;
    async fn advance(&self, binding: Binding, delivery: String) -> Result<()>;
    async fn cancel(&self, id: String) -> Result<()>;
    async fn result(&self, lookup: String) -> Result<&'static str>;
    async fn check_code(&self, email: &str) -> Result<()>;
    async fn reserve(&self, email: &str, purpose: Purpose) -> Result<bool>;
    fn deliver(&self, email: String, purpose: Purpose, registration: Option<String>);
    async fn verify(&self, email: &str, purpose: Purpose, code: &str, registration: Option<String>) -> Result<()>;
    async fn by_email(&self, email: &str) -> Result<Option<User>>;
    async fn password(&self, id: &str) -> Result<(User, String)>;
    async fn matches(&self, raw: String, encoded: String) -> Result<bool>;
    async fn encode(&self, raw: String) -> Result<String>;
    async fn change(&self, id: &str, previous: String, encoded: String) -> Result<()>;
    async fn rename(&self, id: &str, name: &str) -> Result<()>;
    async fn profile(&self, id: &str) -> Result<Option<User>>;
    async fn search(&self, name: &str, skip: u64, limit: i64) -> Result<Vec<User>>;
}

pub struct Service {
    pub auth: Arc<Auth>,
    pub policy: Policy,
    pub store: Arc<dyn Accounts>,
    pub visible: bool,
}

impl Service {
    async fn actor(&self, p: &Principal) -> Result<String> {
        self.auth.fresh_user(p).await.map_err(|e| match e {
            Failure::Storage => Error::Storage,
            _ => Error::Login,
        })?;
        self.policy.sign(("actor", &p.access.sub, &p.access.jti, p.access.refresh_iat))
    }

    pub async fn status(&self, user: &str) -> Result<Status> {
        if !self.policy.catalog.enabled() { return Ok(Status::default()); }
        let value = self.store.work(false).await?.record(user, &self.policy.owner(user)).await?;
        self.policy.status(&value, &self.policy.catalog.index(Utc::now())?)
    }

    pub async fn require_account(&self, user: &str, purpose: Option<&str>) -> Result<()> {
        let status = self.status(user).await?;
        if status.restricted { return Err(Error::Restricted); }
        if purpose.is_some_and(|p| status.review.iter().any(|key| key == p)) { return Err(Error::Purpose); }
        Ok(())
    }

    pub async fn choices(&self, p: &Principal) -> Result<Status> {
        self.actor(p).await?;
        self.status(&p.user().id).await
    }

    pub async fn notice(&self, p: &Principal, upcoming: bool) -> Result<Proof> {
        let actor = self.actor(p).await?;
        if upcoming {
            let state = self.status(&p.user().id).await?;
            if state.restricted || !(state.accepted || state.continuing) || state.needs_age {
                return Err(Error::Conflict);
            }
        }
        self.policy.notice(&actor, upcoming, Utc::now())
    }

    pub async fn display(&self, p: &Principal, proof: Proof) -> Result<Receipt> {
        self.policy.display(&self.actor(p).await?, proof, Utc::now())
    }

    pub async fn decide(&self, p: &Principal, expected: Option<&str>, command: Decision) -> Result<Status> {
        let actor = self.actor(p).await?;
        command.check()?;
        let expected = expected.ok_or(Error::Missing)?;
        let user = &p.user().id;
        let id = self.policy.sign(("decision", user, &command.request_id))?;
        let request_digest = self.policy.sign(("intent", actor.as_str(), expected, &command.action,
            command.adult, command.accept_terms, &command.notice))?;
        let owner = self.policy.owner(user);
        let result = async {
            let mut work = self.store.work(true).await?;
            if let Some((previous, _)) = work.previous(&id, &owner).await? {
                if previous != request_digest { return Err(Error::Conflict); }
            } else {
                let index = self.policy.catalog.index(Utc::now())?;
                let old = work.record(user, &self.policy.owner(user)).await?;
                let state = self.policy.status(&old, &index)?;
                if state.version.as_deref() != Some(expected) { return Err(Error::Conflict); }
                let proof = command.notice.as_ref().map(|notice|
                    self.policy.receipt(&actor, notice, Utc::now())).transpose()?;
                let next = command.apply(old, state, &index, proof, Utc::now())?;
                work.save(next, Event {
                    id: id.clone(), action: &command.action, declared_adult: command.adult, request_digest: request_digest.clone(),
                    terms: proof.map(|v| v.0).filter(|_| command.action != "notice_displayed"),
                    privacy: proof.map(|v| v.1),
                }).await?;
                if self.policy.catalog.index(Utc::now())? != index { return Err(Error::Changed); }
                self.actor(p).await?;
            }
            work.commit().await
        }.await;
        if result == Err(Error::Conflict) {
            for ms in [0, 10, 30, 60] {
                if ms > 0 { tokio::time::sleep(std::time::Duration::from_millis(ms)).await; }
                if let Some((previous, _)) = self.store.work(false).await?.previous(&id, &owner).await? {
                    if previous != request_digest { return Err(Error::Conflict); }
                    self.actor(p).await?;
                    return self.status(user).await;
                }
            }
        }
        result?;
        self.status(user).await
    }

    pub async fn start(&self) -> Result<Start> {
        let reference = || URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
        let (flow, lookup) = (reference(), reference());
        let id = self.policy.sign(("flow", &flow))?;
        let notice = self.policy.notice(&id, false, Utc::now())?;
        let now = Utc::now();
        let expires_at = now + TimeDelta::seconds(900);
        self.store.create_flow(&id, &self.policy.sign(("lookup", &lookup))?, expires_at,
            now + TimeDelta::days(1)).await?;
        Ok(Start { flow, lookup, notice, expires_at })
    }

    pub async fn display_flow(&self, flow: String, notice: Proof) -> Result<Receipt> {
        let id = self.policy.sign(("flow", flow))?;
        self.store.active(&id, Utc::now()).await?.ok_or(Error::Missing)?;
        self.policy.display(&id, notice, Utc::now())
    }

    pub async fn send_registration(&self, email: String, input: Option<Confirmation>) -> Result<()> {
        if !self.policy.catalog.enabled() { return self.request_code(email, Purpose::Register).await; }
        let command = input.ok_or(Error::Missing)?;
        let (id, _, _) = self.policy.registration(&command, Utc::now())?;
        let email_hash = self.policy.sign(("mail", &email))?;
        let delivery = self.policy.sign(("send", &id, &command.request_id))?;
        let record = self.store.active(&id, Utc::now()).await?.ok_or(Error::Missing)?;
        if record.email_hash.is_some_and(|v| v != email_hash) { return Err(Error::Conflict); }
        let retry = record.delivery.as_ref() == Some(&delivery);
        if retry && record.generation == command.generation + 1 { return Ok(()); }
        if retry || record.generation != command.generation { return Err(Error::Conflict); }
        if !self.store.reserve(&email, Purpose::Register).await? { return Err(Error::Delivery); }
        let binding = Binding { id, generation: record.generation, email_hash, at: Utc::now() };
        let key = format!("{}:{}", binding.id, binding.generation + 1);
        self.store.advance(binding, delivery).await?;
        self.store.deliver(email, Purpose::Register, Some(key));
        Ok(())
    }

    pub async fn register(&self, input: Registration, command: Option<Confirmation>) -> Result<User> {
        if !self.policy.catalog.enabled() {
            self.store.check_code(&input.email).await?;
            let mut work = self.store.work(false).await?;
            return self.create_user(&mut *work, input, None).await;
        }
        let command = command.ok_or(Error::Missing)?;
        if command.accept_terms != Some(true) || command.generation == 0 { return Err(Error::Missing); }
        let (id, terms, privacy) = self.policy.registration(&command, Utc::now())?;
        let binding = Binding { id, email_hash: self.policy.sign(("mail", &input.email))?,
            generation: command.generation, at: Utc::now() };
        // The flow stores a keyed proof only. Verify the password against the original
        // account hash, never persist another password verifier or a clear delivery code.
        let proof = self.policy.sign(("submission", &command.flow, &command.request_id, command.generation,
            &command.notice, &input.email, &input.name, &input.token))?;
        let active = self.store.active(&binding.id, binding.at).await?;
        let email = input.email.clone();
        let password = input.password.clone();
        let name = input.name.trim().to_owned();
        let mut contended = false;
        if let Some(record) = active {
            if record.generation != binding.generation || record.email_hash.as_ref() != Some(&binding.email_hash) {
                return Err(Error::Conflict);
            }
            self.store.check_code(&email).await?;
            let result = async {
                let mut work = self.store.work(true).await?;
                work.submit(&binding, &proof).await?;
                let key = format!("{}:{}", binding.id, binding.generation);
                let user = self.create_user(&mut *work, input, Some(key)).await?;
                self.evidence(&mut *work, &user.id, terms, privacy, &command.request_id).await?;
                work.commit().await?;
                Ok(user)
            }.await;
            if !matches!(result, Err(Error::Conflict)) { return result; }
            contended = true;
        }
        // The winning transaction can still be hashing the password.
        for ms in [0, 10, 30, 60, 120, 240] {
            if ms > 0 {
                if !contended { break; }
                tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
            }
            if !self.store.submitted(&binding, &proof).await? { continue; }
            let user = self.store.by_email(&email).await?.ok_or(Error::Conflict)?;
            let event = self.policy.sign(("register", &user.id, &command.request_id))?;
            let digest = self.policy.sign(("register-evidence", &command.request_id))?;
            let Some((previous, Some(at))) = self.store.work(false).await?
                .previous(&event, &self.policy.owner(&user.id)).await? else { return Err(Error::Conflict); };
            if user.name != name || user.status <= 0 || previous != digest {
                return Err(Error::Conflict);
            }
            let (fresh, hash) = self.store.password(&user.id).await?;
            // A later reset cannot be used to authenticate the original submission.
            if fresh.status <= 0 || fresh.name != name || fresh.password_changed == i64::MIN
                || fresh.password_changed > at || !self.store.matches(password, hash).await?
            {
                return Err(Error::Conflict);
            }
            return Ok(fresh);
        }
        Err(Error::Conflict)
    }

    async fn evidence(&self, work: &mut dyn Work, user: &str, terms: &Version, privacy: &Version,
                      request: &str) -> Result<()> {
        let index = self.policy.catalog.index(Utc::now())?;
        if !current(terms, &index) || privacy.purposes != index.privacy.purposes { return Err(Error::Changed); }
        work.save(Choice {
            id: self.policy.owner(user), revision: 1, adult: true, generation: Some(terms.generation),
            accepted: Some(terms.id.clone()), notified: Some(privacy.id.clone()),
            purposes: privacy.purposes.clone(), changed_at: Some(Utc::now()), ..Default::default()
        }, Event {
            id: self.policy.sign(("register", user, request))?, action: "register", terms: Some(terms),
            privacy: Some(privacy), declared_adult: Some(true),
            request_digest: self.policy.sign(("register-evidence", request))?,
        }).await
    }
}
