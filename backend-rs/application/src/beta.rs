pub use yuanhub_domain::beta::*;
use crate::admin::{Authorization, Permission};
use crate::notification::Created;
use async_trait::async_trait;
use chrono::Utc;
use serde::Serialize;
use std::sync::{Arc, Mutex};
use uuid::Uuid;


#[derive(Clone)]
pub struct Config {
    pub id: String,
    pub local: bool,
    pub limit: i32,
}

impl Config {
    pub fn validate(&self) -> std::result::Result<(), &'static str> {
        if self.id.trim().is_empty() || self.local && !self.id.starts_with("yuanhub-beta-local") {
            return Err("invalid or non-isolated beta campaign");
        }
        Ok(())
    }
}

#[derive(Serialize)]
pub struct Public {
    pub campaign_id: String,
    pub access_mode: Mode,
    pub admissions_paused: bool,
    pub pause_reason: Option<String>,
    pub starts_at: Time,
    pub reserved_until: Time,
    pub server_now: Time,
    pub announcement_timezone: String,
    pub snapshot_at: Option<Time>,
    pub rules_version: String,
    pub initial_capacity: i32,
    pub capacity: i32,
    pub max_capacity: i32,
    pub reserved_initial: i32,
    pub reserved_remaining: i32,
    pub granted_count: i32,
    pub public_remaining: i32,
    pub public_state: &'static str,
    pub local_test_mode: bool,
}

#[derive(Serialize)]
pub struct Me {
    pub campaign: Public,
    pub campaign_id: String,
    pub access_mode: Mode,
    pub server_now: Time,
    pub enrollment_status: &'static str,
    pub share_snapshot_eligible: bool,
    pub slot_pool: Option<Pool>,
    pub joined_at: Option<Time>,
    pub granted_at: Option<Time>,
    pub wait_reason: Option<&'static str>,
    pub next_action: &'static str,
    pub can_use_beta_features: bool,
    pub can_reset_local_test: bool,
}

#[derive(Serialize)]
pub struct Admin {
    pub campaign: Public,
    pub configured: bool,
    pub config_version: i64,
    pub capacity_hard_limit: i32,
    pub reserved_granted_count: i32,
    pub public_granted_count: i32,
    pub released_count: i32,
    pub released_at: Option<Time>,
    pub waiting_count: u64,
    pub snapshot_id: Option<String>,
    pub snapshot_status: SnapshotStatus,
    pub snapshot_locked_at: Option<Time>,
    pub snapshot_count: i64,
    pub snapshot_source_note: String,
    pub public_opened_at: Option<Time>,
    pub last_maintenance_at: Option<Time>,
    pub last_maintenance_error: Option<&'static str>,
}

/// Both operations must participate in the caller's Hub transaction.
#[async_trait]
pub trait Notifications<T>: Send + Sync {
    async fn granted(&self, tx: &mut T, user: &str, campaign: &str) -> Result<Created>;
    async fn clear_granted(&self, tx: &mut T, campaign: &str) -> Result<()>;
    fn after_commit(&self, created: Created);
}

#[async_trait]
pub trait Store: Send + Sync {
    fn config(&self) -> &Config;
    async fn current(&self) -> Result<Option<Campaign>>;
    async fn cached(&self) -> Result<Campaign>;
    async fn entry(&self, user: &str) -> Result<Option<Enrollment>>;
    async fn eligible(&self, campaign: &Campaign, user: &str) -> Result<bool>;
    async fn waiting(&self, first_only: bool) -> Result<u64>;
    async fn mutate(&self, op: Mutation<'_>) -> Result<bool>;
    async fn reset(&self, actor: &str, reason: &str) -> Result<()>;
    async fn ensure_local(&self) -> Result<()>;
}

#[async_trait]
pub trait Transaction: Send {
    async fn enrollment(&mut self, user: &str) -> Result<Option<Enrollment>>;
    async fn eligible(&mut self, campaign: &Campaign, user: &str) -> Result<bool>;
    async fn save(&mut self, entry: &Enrollment) -> Result<()>;
    async fn first(&mut self, reserved: bool) -> Result<Option<Enrollment>>;
    async fn skip_reason(&mut self, user: &str) -> Result<Option<&'static str>>;
    async fn notify(&mut self, user: &str) -> Result<()>;
    async fn audit(&mut self, actor: &str, before: &Campaign, after: &Campaign, reason: &str, now: Time) -> Result<()>;
}

pub enum Mutation<'a> {
    Join(&'a str, &'a Join),
    Withdraw(&'a str),
    Detach(&'a str),
    Allocate(&'a str),
    Change(&'a str, &'a Change, &'a str, i64),
}

impl Mutation<'_> {
    pub async fn apply(&self, tx: &mut dyn Transaction, c: &mut Campaign, now: Time, limit: i32) -> Result<bool> {
        match *self {
            Self::Join(user, request) => {
                if request.campaign_id != c.id || request.rules_version != c.rules_version {
                    return Err(fail(409, "beta_rules_changed", "本轮说明已更新，请重新阅读后报名。"));
                }
                let existing = tx.enrollment(user).await?;
                if existing.as_ref().is_some_and(|e| e.status != Status::Withdrawn) || c.access_mode == Mode::Open {
                    return Ok(false);
                }
                if !c.started(now) { return Err(fail(409, "beta_not_started", "本轮尚未开放报名，请查看开放说明。")); }
                c.next_queue_sequence = c.next_queue_sequence.checked_add(1).ok_or(Error::Temporary)?;
                let mut e = match existing {
                    Some(e) => e,
                    None => Enrollment {
                        id: Uuid::new_v4().to_string(), campaign_id: c.id.clone(), user_id: user.into(),
                        status: Status::Waiting, share_snapshot_eligible: tx.eligible(c, user).await?,
                        snapshot_id: c.snapshot_id.clone(), queue_sequence: c.next_queue_sequence,
                        joined_at: now, created_at: now, granted_at: None, slot_pool: None, grant_trigger: None,
                        accepted_rules_version: c.rules_version.clone(), accepted_at: now,
                        intent_tags: Default::default(), withdrawn_at: None, withdraw_reason: None,
                    },
                };
                e.status = Status::Waiting;
                e.queue_sequence = c.next_queue_sequence;
                e.joined_at = now;
                e.accepted_rules_version.clone_from(&c.rules_version);
                e.accepted_at = now;
                e.intent_tags.clone_from(&request.intent_tags);
                e.withdrawn_at = None;
                e.withdraw_reason = None;
                tx.save(&e).await?;
            }
            Self::Withdraw(user) | Self::Detach(user) => {
                let Some(mut e) = tx.enrollment(user).await? else { return Ok(false); };
                if e.status == Status::Withdrawn { return Ok(false); }
                if matches!(self, Self::Detach(_)) {
                    c.detach(&mut e, now);
                } else {
                    if e.status == Status::Active {
                        return Err(fail(409, "beta_state_conflict", "已开通的资格不能通过取消候补回收。"));
                    }
                    e.withdraw(now, "USER_CANCELLED");
                }
                tx.save(&e).await?;
            }
            Self::Allocate(trigger) => {
                if !c.started(now) || c.admissions_paused { return Ok(false); }
                let reserved = if c.reserved_remaining > 0 { tx.first(true).await? } else { None };
                let (mut e, pool) = if let Some(e) = reserved { (e, Pool::ShareReserved) }
                    else if c.public(now) > 0 {
                        let Some(e) = tx.first(false).await? else { return Ok(false); };
                        (e, Pool::Public)
                    } else { return Ok(false); };
                if let Some(reason) = tx.skip_reason(&e.user_id).await? {
                    e.withdraw(now, reason);
                    tx.save(&e).await?;
                } else {
                    c.assign(&mut e, pool, trigger, now)?;
                    tx.save(&e).await?;
                    tx.notify(&e.user_id).await?;
                }
            }
            Self::Change(actor, change, reason, version) => {
                let before = c.clone();
                c.update(change, reason, version, limit, now)?;
                tx.audit(actor, &before, c, reason.trim(), now).await?;
            }
        }
        Ok(true)
    }
}

#[derive(Default)]
struct Maintenance {
    at: Option<Time>,
    error: Option<&'static str>,
}

pub struct Service {
    pub authorization: Arc<Authorization>,
    store: Arc<dyn Store>,
    maintenance: Mutex<Maintenance>,
}

impl Service {
    pub fn new(authorization: Arc<Authorization>, store: Arc<dyn Store>) -> Self {
        Self { authorization, store, maintenance: Mutex::default() }
    }

    async fn active(&self, user: &str) -> Result<()> {
        Self::check_active(self.authorization.active(user).await?)
    }

    fn check_active(active: bool) -> Result<()> {
        if !active {
            return Err(Error::Business(401, "账号不可用，请重新登录或联系管理员".into()));
        }
        Ok(())
    }

    async fn allocate(&self, trigger: &str) -> Result<()> {
        for _ in 0..50 {
            if !self.store.mutate(Mutation::Allocate(trigger)).await? { break; }
        }
        Ok(())
    }

    async fn bypass(&self, user: &str) -> Result<bool> {
        self.detach_if_admin(user, self.authorization.admin_capability(user).await?).await
    }

    async fn detach_if_admin(&self, user: &str, admin: bool) -> Result<bool> {
        if !admin { return Ok(false); }
        // Detachment is best effort only after the capability check succeeds.
        if self.store.entry(user).await?.is_some_and(|e| e.status != Status::Withdrawn)
            && self.store.cached().await?.ready()
            && let Ok(true) = self.store.mutate(Mutation::Detach(user)).await
        {
            let _ = self.allocate("ADMIN_BYPASS").await;
        }
        Ok(true)
    }

    // Only for the incoming request. Rechecks on a live stream, token-based
    // access and writes continue to look up the account by ID.
    pub async fn require_read_access(&self, principal: &crate::auth::Principal) -> Result<()> {
        let user = principal.user();
        Self::check_active(user.status > 0)?;
        self.check_access(&user.id, self.authorization.active_admin_capability(&user.id)).await
    }

    pub async fn require_access(&self, user: &str) -> Result<()> {
        self.active(user).await?;
        self.check_access(user, self.authorization.admin_capability(user)).await
    }

    async fn check_access(
        &self, user: &str, capability: impl Future<Output = crate::admin::Result<bool>>,
    ) -> Result<()> {
        let c = self.store.cached().await?;
        if c.access_mode == Mode::Open || self.detach_if_admin(user, capability.await?).await? { return Ok(()); }
        if !c.started(Utc::now()) {
            return Err(fail(403, "beta_service_closed", "内测功能暂未开放或正在维护，账号和反馈入口仍可使用。"));
        }
        if !self.store.entry(user).await?.is_some_and(|e| e.status == Status::Active) {
            return Err(fail(403, "beta_access_required", "请先报名本轮内测，名额已满时可登记候补。"));
        }
        Ok(())
    }

    async fn public(&self, c: &Campaign, now: Time) -> Result<Public> {
        let waiting = c.started(now) && !c.admissions_paused && c.public(now) > 0 && self.store.waiting(true).await? > 0;
        let cfg = self.store.config();
        Ok(Public {
            campaign_id: c.id.clone(), access_mode: c.access_mode, admissions_paused: c.admissions_paused,
            pause_reason: c.pause_reason.clone(), starts_at: c.starts_at, reserved_until: c.reserved_until,
            server_now: now, announcement_timezone: c.announcement_timezone.clone(), snapshot_at: c.snapshot_at,
            rules_version: c.rules_version.clone(), initial_capacity: c.initial_capacity, capacity: c.capacity,
            max_capacity: cfg.limit, reserved_initial: c.reserved_initial, reserved_remaining: c.reserved(now),
            granted_count: c.granted_count, public_remaining: c.public(now), public_state: c.state(now, waiting),
            local_test_mode: cfg.local,
        })
    }

    pub async fn status(&self) -> Result<Public> {
        self.public(&self.store.cached().await?, Utc::now()).await
    }

    pub async fn me(&self, user: &str) -> Result<Me> {
        self.active(user).await?;
        let bypass = self.bypass(user).await?;
        let c = self.store.cached().await?;
        let now = Utc::now();
        let entry = if bypass { None } else { self.store.entry(user).await? };
        let e = entry.as_ref();
        let campaign = self.public(&c, now).await?;
        let status = e.map(|e| e.status);
        let can_use = bypass || c.access_mode == Mode::Open || c.started(now) && status == Some(Status::Active);
        let waiting = status == Some(Status::Waiting);
        let eligible = match e {
            Some(e) => e.share_snapshot_eligible,
            None => !bypass && self.store.eligible(&c, user).await?,
        };
        Ok(Me {
            wait_reason: waiting.then_some(campaign.public_state), campaign, campaign_id: c.id.clone(),
            access_mode: c.access_mode, server_now: now,
            enrollment_status: match status {
                Some(Status::Waiting) => "WAITING", Some(Status::Active) => "ACTIVE",
                Some(Status::Withdrawn) => "WITHDRAWN", None => "NOT_JOINED",
            },
            share_snapshot_eligible: eligible, slot_pool: e.and_then(|e| e.slot_pool),
            joined_at: e.map(|e| e.joined_at), granted_at: e.and_then(|e| e.granted_at),
            next_action: if can_use { "ENTER" } else if !c.started(now) { "NONE" }
                else if waiting { "VIEW_WAITLIST" } else { "JOIN" },
            can_use_beta_features: can_use, can_reset_local_test: self.store.config().local,
        })
    }

    pub async fn join(&self, user: &str, request: Join) -> Result<Me> {
        self.active(user).await?;
        if !self.bypass(user).await? {
            request.validate()?;
            self.store.mutate(Mutation::Join(user, &request)).await?;
            self.allocate("JOIN").await?;
        }
        self.me(user).await
    }

    pub async fn withdraw(&self, user: &str) -> Result<Me> {
        self.active(user).await?;
        if !self.bypass(user).await? { self.store.mutate(Mutation::Withdraw(user)).await?; }
        self.me(user).await
    }

    pub async fn admin(&self, user: &str) -> Result<Admin> {
        self.authorization.require_permission(user, Permission::Beta).await?;
        let existing = self.store.current().await?;
        let configured = existing.is_some();
        let cfg = self.store.config();
        let c = existing.unwrap_or_else(|| Campaign::closed(&cfg.id));
        let campaign = self.public(&c, Utc::now()).await?;
        let waiting_count = self.store.waiting(false).await?;
        let maintenance = self.maintenance.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(Admin {
            campaign, configured, config_version: c.config_version, capacity_hard_limit: cfg.limit,
            reserved_granted_count: c.reserved_granted_count, public_granted_count: c.granted_count - c.reserved_granted_count,
            released_count: c.released_count, released_at: c.released_at, waiting_count,
            snapshot_id: c.snapshot_id, snapshot_status: c.snapshot_status, snapshot_locked_at: c.snapshot_locked_at,
            snapshot_count: c.snapshot_count, snapshot_source_note: c.snapshot_source_note,
            public_opened_at: c.public_opened_at, last_maintenance_at: maintenance.at, last_maintenance_error: maintenance.error,
        })
    }

    pub async fn change(&self, actor: &str, change: Change, reason: &str, version: i64) -> Result<Admin> {
        self.authorization.require_permission(actor, Permission::Beta).await?;
        validate_reason(reason)?;
        self.store.mutate(Mutation::Change(actor, &change, reason, version)).await?;
        self.allocate(if matches!(change, Change::Capacity(_)) { "EXPAND" } else { "RESUME" }).await?;
        self.admin(actor).await
    }

    pub async fn reset_admin(&self, actor: &str, reason: &str) -> Result<Admin> {
        self.authorization.require_permission(actor, Permission::Beta).await?;
        validate_reason(reason)?;
        self.store.reset(actor, reason.trim()).await?;
        self.admin(actor).await
    }

    pub async fn reset_self(&self, user: &str) -> Result<Me> {
        self.active(user).await?;
        self.store.reset(user, "本地测试：账号自助重置").await?;
        self.me(user).await
    }

    pub async fn on_ready(&self) -> Result<()> {
        self.store.ensure_local().await?;
        self.maintain().await;
        Ok(())
    }

    pub async fn maintain(&self) {
        let result = match self.store.current().await {
            Ok(Some(c)) if c.ready() => self.allocate("SCHEDULED").await,
            Ok(_) => return,
            Err(e) => Err(e),
        };
        *self.maintenance.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Maintenance {
            at: Some(Utc::now()),
            error: result.err().map(|_| "名额维护暂时失败，已保留报名记录；请检查数据库与服务日志。"),
        };
    }
}

fn validate_reason(reason: &str) -> Result<()> {
    if !(2..=300).contains(&reason.trim().encode_utf16().count()) {
        return Err(fail(400, "beta_reason_required", "请填写 2～300 字的变更原因。"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_campaign_requires_explicit_isolation_and_reason_uses_utf16() {
        let mut cfg = Config { id: "formal".into(), local: true, limit: 100_000 };
        assert!(cfg.validate().is_err());
        cfg.id = "yuanhub-beta-local-test".into();
        cfg.validate().unwrap();
        assert!(validate_reason(" 测 ").is_err());
        assert!(validate_reason("😀").is_ok());
        assert!(validate_reason(&"😀".repeat(151)).is_err());
    }
}
