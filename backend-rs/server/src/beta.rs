use crate::{
    admin::{LOGS, MongoAdmin, audit}, auth::user_id, beta_rows::*, cache::Cache,
};
use async_trait::async_trait;
use chrono::Utc;
use mongodb::{
    ClientSession, Collection, IndexModel,
    bson::{Document, deserialize_from_document, doc},
    error::{Error as MongoError, ErrorKind, WriteFailure},
    options::{IndexOptions, ReturnDocument},
};
use std::{sync::Arc, time::Duration};
use tokio::{sync::OnceCell, time::sleep};
use yuanhub_application::{admin::{Grant, Store as AdminStore}, beta::*, notification::Created};

const CAMPAIGNS: &str = "hub_beta_campaign";
const ENROLLMENTS: &str = "hub_beta_enrollments";
const SNAPSHOTS: &str = "hub_beta_snapshot_entries";

fn code(e: &MongoError) -> Option<i32> {
    match e.kind.as_ref() {
        ErrorKind::Write(WriteFailure::WriteError(w)) => Some(w.code),
        ErrorKind::Command(c) => Some(c.code),
        _ => None,
    }
}

pub(crate) fn mongo(e: MongoError) -> Error {
    if e.contains_label("UnknownTransactionCommitResult") { Error::Temporary }
    else if e.contains_label("TransientTransactionError") || matches!(code(&e), Some(112 | 11000 | 11001 | 12582)) {
        Error::Retry
    } else { Error::Temporary }
}

pub struct MongoBeta {
    admin: Arc<MongoAdmin>,
    cfg: Config,
    campaigns: Cache<Campaign>,
    entries: Cache<Option<Enrollment>>,
    notifications: Arc<dyn Notifications<ClientSession>>,
    indexes: OnceCell<()>,
    auto: bool,
}

fn index(name: &str, keys: Document, unique: bool) -> IndexModel {
    let options = IndexOptions::builder().name(name.to_string()).unique(unique).build();
    IndexModel::builder().keys(keys).options(options).build()
}

impl MongoBeta {
    pub fn new(admin: Arc<MongoAdmin>, cfg: Config, ttl: i64, auto: bool, notifications: Arc<dyn Notifications<ClientSession>>)
        -> std::result::Result<Self, &'static str>
    {
        cfg.validate()?;
        Ok(Self { admin, cfg, campaigns: Cache::new(ttl, 1), entries: Cache::new(ttl, 10_000),
            notifications, auto, indexes: OnceCell::new() })
    }

    fn collection(&self, name: &str) -> Collection<Document> { self.admin.collection(name) }
    fn campaign_key(&self) -> Document { doc! { "_id": user_id(&self.cfg.id) } }
    fn member(&self, user: &str) -> Document { doc! { "campaignId": &self.cfg.id, "userId": user } }
    fn queue(&self) -> Document { doc! { "campaignId": &self.cfg.id, "status": "WAITING" } }

    async fn indexes(&self) -> Result<()> {
        self.indexes.get_or_try_init(|| async {
            let user = index("beta_user_unique", doc! { "campaignId": 1, "userId": 1 }, true);
            let snapshot = index("beta_snapshot_user_unique", doc! { "campaignId": 1, "snapshotId": 1, "userId": 1 }, true);
            if self.auto {
                self.collection(ENROLLMENTS).create_indexes([
                    user,
                    index("beta_queue", doc! { "campaignId": 1, "status": 1, "queueSequence": 1 }, false),
                    index("beta_reserved_queue", doc! {
                        "campaignId": 1, "status": 1, "shareSnapshotEligible": 1, "queueSequence": 1
                    }, false),
                ]).await.map_err(mongo)?;
                self.collection(SNAPSHOTS).create_index(snapshot).await.map_err(mongo)?;
            } else {
                for (collection, expected) in [(ENROLLMENTS, user), (SNAPSHOTS, snapshot)] {
                    let mut indexes = self.collection(collection).list_indexes().await.map_err(mongo)?;
                    let mut found = false;
                    while indexes.advance().await.map_err(mongo)? {
                        let model = indexes.deserialize_current().map_err(mongo)?;
                        if model.keys == expected.keys && model.options.is_some_and(|o| o.unique == Some(true)
                            && o.partial_filter_expression.is_none() && o.sparse != Some(true))
                        { found = true; }
                    }
                    if !found { return Err(Error::Temporary); }
                }
            }
            Ok::<_, Error>(())
        }).await?;
        Ok(())
    }

    async fn lookup(&self, c: &Campaign, user: &str, session: Option<&mut ClientSession>) -> Result<bool> {
        if !c.ready() { return Ok(false); }
        if self.cfg.local { return Ok(true); }
        let mut query = self.member(user);
        query.insert("snapshotId", c.snapshot_id.as_deref().ok_or(Error::Temporary)?);
        let snapshots = self.collection(SNAPSHOTS);
        let read = snapshots.find_one(query);
        let row = match session { Some(s) => read.session(s).await, None => read.await }.map_err(mongo)?;
        Ok(row.is_some())
    }

    async fn transaction(&self, op: Option<&Mutation<'_>>, reset: Option<(&str, &str)>) -> Result<bool> {
        self.indexes().await?;
        let mut session = self.admin.db.client().start_session().await.map_err(mongo)?;
        session.start_transaction().await.map_err(mongo)?;
        let mut tx = Work { store: self, session, changed: None, reset: reset.is_some(), created: None };
        let result = match (op, reset) {
            (Some(op), None) => tx.apply(op).await,
            (None, Some((actor, reason))) => tx.reset(actor, reason).await,
            _ => Err(Error::Temporary),
        };
        match result {
            Ok(progress) => {
                tx.session.commit_transaction().await.map_err(mongo)?;
                if let Some(created) = tx.created.take() {
                    self.notifications.after_commit(created);
                }
                Ok(progress)
            }
            Err(e) => {
                let _ = tx.session.abort_transaction().await;
                Err(e)
            }
        }
    }
}

struct Work<'a> {
    store: &'a MongoBeta,
    session: ClientSession,
    changed: Option<String>,
    created: Option<Created>,
    reset: bool,
}

impl Drop for Work<'_> {
    fn drop(&mut self) {
        self.store.campaigns.invalidate(Some(&self.store.cfg.id));
        if self.reset { self.store.entries.invalidate(None); }
        else if let Some(user) = self.changed.as_deref() { self.store.entries.invalidate(Some(user)); }
    }
}

impl Work<'_> {
    async fn apply(&mut self, op: &Mutation<'_>) -> Result<bool> {
        let mut filter = self.store.campaign_key();
        filter.insert("snapshotStatus", "READY");
        let campaigns = self.store.collection(CAMPAIGNS);
        let row = campaigns.find_one_and_update(filter, doc! { "$inc": { "allocationRevision": 1_i64 } })
            .return_document(ReturnDocument::After).session(&mut self.session).await.map_err(mongo)?
            .ok_or_else(|| fail(409, "beta_not_initialized", "活动尚未配置，请等待开放说明。"))?;
        let now = Utc::now();
        let mut c = campaign(row)?;
        c.release(now);
        let limit = self.store.cfg.limit;
        let progress = op.apply(self, &mut c, now, limit).await?;
        c.check()?;
        c.updated_at = now;
        let updated = campaigns.replace_one(self.store.campaign_key(), campaign_row(&c)?)
            .session(&mut self.session).await.map_err(mongo)?;
        if updated.matched_count != 1 { return Err(Error::Temporary); }
        Ok(progress)
    }

    async fn reset(&mut self, actor: &str, reason: &str) -> Result<bool> {
        let now = Utc::now();
        let id = &self.store.cfg.id;
        let campaigns = self.store.collection(CAMPAIGNS);
        let before = campaigns.find_one(self.store.campaign_key()).session(&mut self.session).await.map_err(mongo)?
            .map(campaign).transpose()?.unwrap_or_else(|| Campaign::local(id, now));
        for collection in [ENROLLMENTS, SNAPSHOTS] {
            self.store.collection(collection).delete_many(doc! { "campaignId": id })
                .session(&mut self.session).await.map_err(mongo)?;
        }
        self.store.notifications.clear_granted(&mut self.session, id).await?;
        let mut reset = Campaign::local(id, now);
        reset.config_version = before.config_version.checked_add(1).ok_or(Error::Temporary)?;
        reset.allocation_revision = before.allocation_revision.checked_add(1).ok_or(Error::Temporary)?;
        campaigns.replace_one(self.store.campaign_key(), campaign_row(&reset)?).upsert(true)
            .session(&mut self.session).await.map_err(mongo)?;
        self.audit(actor, &before, &reset, reason, now).await?;
        Ok(true)
    }
}

#[async_trait]
impl Transaction for Work<'_> {
    async fn enrollment(&mut self, user: &str) -> Result<Option<Enrollment>> {
        self.store.collection(ENROLLMENTS).find_one(self.store.member(user)).session(&mut self.session)
            .await.map_err(mongo)?.map(enrollment).transpose()
    }

    async fn eligible(&mut self, c: &Campaign, user: &str) -> Result<bool> {
        self.store.lookup(c, user, Some(&mut self.session)).await
    }

    async fn save(&mut self, entry: &Enrollment) -> Result<()> {
        if entry.campaign_id != self.store.cfg.id { return Err(Error::Temporary); }
        let mut key = self.store.member(&entry.user_id);
        key.insert("_id", user_id(&entry.id));
        self.store.collection(ENROLLMENTS).replace_one(key, enrollment_row(entry)?).upsert(true)
            .session(&mut self.session).await.map_err(mongo)?;
        self.changed = Some(entry.user_id.clone());
        Ok(())
    }

    async fn first(&mut self, reserved: bool) -> Result<Option<Enrollment>> {
        let mut query = self.store.queue();
        if reserved { query.insert("shareSnapshotEligible", true); }
        self.store.collection(ENROLLMENTS).find_one(query).sort(doc! { "queueSequence": 1 })
            .session(&mut self.session).await.map_err(mongo)?.map(enrollment).transpose()
    }

    async fn skip_reason(&mut self, user: &str) -> Result<Option<&'static str>> {
        let admin = &self.store.admin;
        if !admin.active(user).await? { return Ok(Some("ACCOUNT_UNAVAILABLE")); }
        let roles = admin.transaction_roles(&mut self.session, user).await.map_err(mongo)?;
        if MongoAdmin::management_roles(roles)? { return Ok(Some("ADMIN_BYPASS")); }
        let grant = admin.transaction_grant(&mut self.session, user).await.map_err(mongo)?
            .map(deserialize_from_document::<Grant>).transpose().map_err(|_| Error::Temporary)?;
        Ok(grant.is_some_and(|g| g.management()).then_some("ADMIN_BYPASS"))
    }

    async fn notify(&mut self, user: &str) -> Result<()> {
        // Allocation handles one candidate per transaction. Retries get a fresh Work.
        if self.created.is_some() { return Err(Error::Temporary); }
        self.created = Some(self.store.notifications.granted(&mut self.session, user, &self.store.cfg.id).await?);
        Ok(())
    }

    async fn audit(&mut self, actor: &str, before: &Campaign, after: &Campaign, reason: &str, now: Time) -> Result<()> {
        let record = audit(actor, "BETA_UPDATED", &format!("beta:{}", after.id),
            snapshot(before, ""), snapshot(after, reason), now);
        self.store.collection(LOGS).insert_one(record).session(&mut self.session).await.map_err(mongo)?;
        Ok(())
    }
}

#[async_trait]
impl Store for MongoBeta {
    fn config(&self) -> &Config { &self.cfg }

    async fn current(&self) -> Result<Option<Campaign>> {
        self.collection(CAMPAIGNS).find_one(self.campaign_key()).await.map_err(mongo)?.map(campaign).transpose()
    }

    async fn cached(&self) -> Result<Campaign> {
        self.campaigns.get(&self.cfg.id, async {
            Ok(self.current().await?.unwrap_or_else(|| Campaign::closed(&self.cfg.id)))
        }).await
    }

    async fn entry(&self, user: &str) -> Result<Option<Enrollment>> {
        self.entries.get(user, async {
            self.collection(ENROLLMENTS).find_one(self.member(user)).await.map_err(mongo)?.map(enrollment).transpose()
        }).await
    }

    async fn eligible(&self, c: &Campaign, user: &str) -> Result<bool> {
        self.lookup(c, user, None).await
    }

    async fn waiting(&self, first_only: bool) -> Result<u64> {
        let entries = self.collection(ENROLLMENTS);
        if first_only {
            Ok(u64::from(entries.find_one(self.queue()).await.map_err(mongo)?.is_some()))
        } else { entries.count_documents(self.queue()).await.map_err(mongo) }
    }

    async fn mutate(&self, op: Mutation<'_>) -> Result<bool> {
        for attempt in 0..6 {
            match self.transaction(Some(&op), None).await {
                Err(Error::Retry) if attempt < 5 => {
                    sleep(Duration::from_millis((10 << attempt) + rand::random_range(0..=15))).await;
                }
                Err(Error::Retry) => return Err(Error::Temporary),
                other => return other,
            }
        }
        Err(Error::Temporary)
    }

    async fn reset(&self, actor: &str, reason: &str) -> Result<()> {
        if !self.cfg.local || !self.cfg.id.starts_with("yuanhub-beta-local") {
            return Err(fail(404, "beta_local_test_disabled", "当前后端未启用本地内测模式。"));
        }
        self.transaction(None, Some((actor, reason))).await?;
        Ok(())
    }

    async fn ensure_local(&self) -> Result<()> {
        if !self.cfg.local || self.current().await?.is_some() { return Ok(()); }
        let c = Campaign::local(&self.cfg.id, Utc::now());
        match self.collection(CAMPAIGNS).insert_one(campaign_row(&c)?).await {
            Err(e) if code(&e) != Some(11000) => return Err(mongo(e)),
            _ => self.campaigns.invalidate(Some(&self.cfg.id)),
        }
        Ok(())
    }
}

// Intentionally not spawned by main until a single scheduler owns the campaign.
pub async fn run_after_cutover(service: Arc<Service>) -> Result<()> {
    service.on_ready().await?;
    loop {
        sleep(Duration::from_secs(30)).await;
        service.maintain().await;
    }
}
