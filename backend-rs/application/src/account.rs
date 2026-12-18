use crate::{auth::Principal, beta, consent, sharing::{Projection, Revocations, Target}, system::System};
use async_trait::async_trait;
use chrono::Utc;
use serde::Serialize;
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;
pub use yuanhub_domain::account::*;
pub mod events;

#[async_trait]
pub trait Cascade: Send + Sync {
    // One Hub transaction owns the entire sequence, including share retirement.
    async fn delete_all(&self, user: &str, account: &str) -> Result<Account>;
}

#[async_trait]
pub trait Today: Send + Sync {
    async fn summary(&self, account: &Account) -> Result<Summary>;
}

#[derive(Serialize)]
pub struct Summary {
    pub account_id: String,
    pub operator_count: Option<usize>,
    pub star_count: Option<usize>,
}

#[async_trait]
pub trait Store: Revocations + Send + Sync {
    async fn work(&self, transaction: bool) -> Result<Box<dyn Work>>;
    async fn create(&self, row: &Account) -> Result<()>;
    async fn preference(&self, row: &Account, game: &str, expected: Option<&str>, value: &str) -> Result<Account>;
    async fn recruitment(&self, user: &str) -> Result<bool>;
    async fn shared(&self, code: &str) -> Result<Option<Account>>;
    async fn retired(&self, digest: &str) -> Result<bool>;
}

#[async_trait]
pub trait Work: Send {
    async fn list(&mut self, user: &str) -> Result<Vec<Account>>;
    async fn get(&mut self, user: &str, account: &str) -> Result<Account>;
    async fn fence(&mut self, row: &Account) -> Result<()>;
    async fn check_archives(&mut self, row: &Account) -> Result<()>;
    async fn check_connections(&mut self, row: &Account) -> Result<()>;
    async fn update(&mut self, row: &Account, next: &Account) -> Result<()>;
    /// After token revocation, before deleting the sub-account, in the same transaction.
    async fn retire_for_deletion(&mut self, row:&Account)->Result<()> {
        if row.grant.exists() { self.share(row,&row.grant.revoked()?).await?; }
        Ok(())
    }
    async fn share(&mut self, row: &Account, grant: &Grant) -> Result<Account>;
    async fn complete(&mut self, id: &str, owner: &str, confirmation: &str, target: &Target) -> Result<()>;
    async fn commit(self: Box<Self>) -> Result<()>;
}

pub struct Service {
    pub store: Arc<dyn Store>,
    pub today: Arc<dyn Today>,
    pub cascade: Arc<dyn Cascade>,
    pub projection: Arc<dyn Projection>,
    pub users: Arc<consent::Service>,
    pub beta: Arc<beta::Service>,
    pub system: Arc<System>,
    pub versions: Versions,
    pub events: Arc<events::Events>,
}

#[derive(Serialize)]
pub struct GameCheck {
    name: String,
    game: String,
    requires_revocation: bool,
    version: String,
    revocation_version: Option<String>,
}

pub struct Patch {
    pub name: Option<String>,
    pub game: Option<String>,
    pub auto: Option<bool>,
}

impl Service {
    pub async fn delete(&self, user:&str, account:&str) -> Result<()> {
        let row = self.cascade.delete_all(user, account).await?;
        self.publish_change(&row, "account_deleted", serde_json::json!({})).await;
        Ok(())
    }

    pub async fn create(&self, user: &str, name: String, requested: Option<String>) -> Result<Account> {
        let requested = requested.unwrap_or_else(|| DEFAULT_GAME.into());
        game(&requested)?;
        let now = Utc::now();
        let row = Account {
            id: String::new(), user: user.into(), account: format!("acc_{}", Uuid::new_v4().simple()),
            name, game: requested, created: now, updated: now, auto: true,
            preference: None, preferences: Default::default(), game_changed: None, grant: Grant::default(),
        };
        self.store.create(&row).await?;
        Ok(row)
    }

    pub async fn require(&self, user: &str, id: &str) -> Result<Account> {
        self.store.work(false).await?.get(user, id).await
    }

    pub async fn preference(&self, user: &str, id: &str, requested: &str, expected: Option<&str>, value: &str) -> Result<Account> {
        let valid = |v: &str| matches!(v, "zhuyu" | "baijinbi");
        if game(requested).is_err() || !valid(value) || !expected.is_none_or(valid) {
            return Err(Error(422, "schema_validation_failed", "茱萸记账设置无效"));
        }
        let row = self.require(user, id).await?;
        let saved = self.store.preference(&row, requested, expected, value).await?;
        if expected != Some(value) {
            self.publish_change(&saved, "daily_zhuyu_preference_changed", json!({})).await;
        }
        Ok(saved)
    }

    async fn game_check(&self, work: &mut dyn Work, p: &Principal, row: &Account, name: &str, next: &str) -> Result<GameCheck> {
        work.check_archives(row).await?;
        self.users.auth.fresh_user(p).await.map_err(|_| Error(401, "login_required", "请重新登录"))?;
        if work.list(&row.user).await?.iter().any(|r| r.account != row.account && r.name == name && r.game == next) {
            return Err(DUPLICATE);
        }
        work.check_connections(row).await?;
        let snapshot = self.system.snapshots.snapshot().await;
        let version = self.issue(row, snapshot, "game", (&row.name, name, next))?;
        let requires_revocation = row.grant.exists();
        let revocation_version = if requires_revocation { Some(self.settings_version(row, self.active().await)?) } else { None };
        Ok(GameCheck { name: row.name.clone(), game: row.game.clone(), requires_revocation, version, revocation_version })
    }

    pub async fn check(&self, p: &Principal, id: &str, patch: Patch) -> Result<GameCheck> {
        let mut work = self.store.work(false).await?;
        let row = work.get(&p.user().id, id).await?;
        let next = patch.game.filter(|g| *g != row.game).ok_or(Error(422, "invalid_game", "请选择新的所属游戏"))?;
        game(&next)?;
        self.game_check(&mut *work, p, &row, patch.name.as_deref().unwrap_or(&row.name), &next).await
    }

    pub async fn update(&self, p: &Principal, id: &str, patch: Patch, version: Option<&str>) -> Result<Account> {
        if patch.name.is_none() && patch.game.is_none() && patch.auto.is_none() {
            return Err(Error(422, "schema_validation_failed", "name、game 或 operator_panel_auto_fill 至少提供一项"));
        }
        let mut work = self.store.work(true).await?;
        let row = work.get(&p.user().id, id).await?;
        let mut next = row.clone();
        if let Some(name) = patch.name { next.name = name; }
        if let Some(value) = patch.game { game(&value)?; next.game = value; }
        if let Some(auto) = patch.auto { next.auto = auto; }
        work.fence(&row).await?;
        if next.game != row.game {
            let check = self.game_check(&mut *work, p, &row, &next.name, &next.game).await?;
            if check.requires_revocation {
                return Err(Error(409, "share_revocation_required", "请先单独撤销该档案的全部分享，再重新保存"));
            }
            Versions::check(version, &check.version)?;
            next.grant.revision = row.grant.next()?;
            if let Some(old) = &row.preference { next.preferences.insert(row.game.clone(), old.clone()); }
            next.preference = next.preferences.get(&next.game).cloned();
        } else if version.is_some() { return Err(CONFLICT); }
        next.updated = Utc::now();
        if next.game != row.game { next.game_changed = Some(next.updated); }
        work.update(&row, &next).await?;
        work.commit().await?;
        self.publish_change(&next, "account_updated", json!({"game":next.game})).await;
        Ok(next)
    }
}
