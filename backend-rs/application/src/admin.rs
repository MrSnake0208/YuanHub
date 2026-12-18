pub use yuanhub_domain::admin::*;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::{collections::BTreeSet, sync::Arc};

#[derive(Serialize)]
pub struct RoleUser {
    pub user_id: String,
    pub user_name: String,
    pub activated: bool,
    pub roles: BTreeSet<String>,
    pub granted_by: String,
    pub granted_at: DateTime<Utc>,
    pub updated_by: String,
    pub updated_at: DateTime<Utc>,
}

impl RoleUser {
    pub fn new(b: Binding, user_name: String, activated: bool) -> Self {
        Self {
            user_id: b.id, user_name, activated, roles: b.roles.into_iter().collect(),
            granted_by: b.granted_by, granted_at: b.granted_at, updated_by: b.updated_by, updated_at: b.updated_at,
        }
    }
}

#[derive(Serialize)]
pub struct Page {
    pub has_next: bool,
    pub page: i32,
    pub total: u64,
    pub data: Vec<AuditLog>,
}

#[async_trait]
pub trait Store: Send + Sync {
    async fn active(&self, user: &str) -> Result<bool>;
    async fn roles(&self, user: &str) -> Result<Names>;
    async fn grant(&self, user: &str, fresh: bool) -> Result<Grant>;
    async fn categories(&self) -> Result<Names>;
    async fn users(&self) -> Result<Vec<RoleUser>>;
    async fn recipients(&self, area: Option<&str>) -> Result<Names>;
    // Recheck actor within the same transaction as the binding and audit.
    async fn replace(&self, actor: &str, target: &str, values: &[String]) -> Result<RoleUser>;
    async fn logs(&self, page: i32, size: i32) -> Result<Page>;
    fn invalidate_roles(&self, user: &str);
    fn invalidate_grant(&self, user: &str);
}

pub struct Authorization(Arc<dyn Store>);

impl Authorization {
    pub fn new(store: Arc<dyn Store>) -> Self { Self(store) }

    pub async fn active(&self, user: &str) -> Result<bool> { self.0.active(user).await }

    pub fn invalidate_roles(&self, user: &str) { self.0.invalidate_roles(user); }
    pub fn invalidate_grant(&self, user: &str) { self.0.invalidate_grant(user); }

    pub async fn super_admin_user_ids(&self) -> Result<Names> { self.0.recipients(None).await }
    pub async fn manager_user_ids_for(&self, area: &str) -> Result<Names> { self.0.recipients(Some(area)).await }

    pub async fn can_read_maayuan_diagnostics(&self, user: &str) -> Result<bool> {
        if !self.active(user).await? { return Ok(false); }
        let roles = self.0.roles(user).await?;
        if roles.contains("MAAYUAN_DIAGNOSTICS_READER") { return Ok(true); }
        let areas = if roles.contains(SUPER) { self.0.categories().await? }
            else { self.0.grant(user, true).await?.effective_areas() };
        Ok(areas.contains("MAAYUAN"))
    }

    pub async fn can_manage_feedback(&self, user: &str, area: &str) -> Result<bool> {
        if !self.active(user).await? { return Ok(false); }
        if self.0.roles(user).await?.contains(SUPER) { return Ok(self.0.categories().await?.contains(area)); }
        Ok(self.0.grant(user, false).await?.manage_areas.contains(area))
    }

    pub async fn require_feedback_read(&self, user: &str, area: &str) -> Result<()> {
        if self.can_manage_feedback(user, area).await? { return Ok(()); }
        Err(Error::Business(403, "没有该反馈模块的查看权限".into()))
    }

    pub async fn require_feedback_manage(&self, user: &str, area: &str) -> Result<()> {
        if self.can_manage_feedback(user, area).await? { return Ok(()); }
        Err(Error::Business(403, "没有该反馈模块的管理权限".into()))
    }

    pub async fn roles(&self, user: &str) -> Result<Names> {
        if !self.0.active(user).await? { return Ok(Names::new()); }
        self.0.roles(user).await
    }

    pub async fn has_permission(&self, user: &str, permission: Permission) -> Result<bool> {
        Ok(permission.allowed(&self.roles(user).await?))
    }

    pub async fn require_permission(&self, user: &str, permission: Permission) -> Result<()> {
        permission.require(&self.roles(user).await?)
    }

    pub async fn admin_capability(&self, user: &str) -> Result<bool> {
        if !self.0.active(user).await? { return Ok(false); }
        self.active_admin_capability(user).await
    }

    pub(crate) async fn active_admin_capability(&self, user: &str) -> Result<bool> {
        Ok(management(&self.0.roles(user).await?) || self.0.grant(user, false).await?.management())
    }

    pub async fn access(&self, user: &str) -> Result<Access> {
        if !self.0.active(user).await? { return Ok(Access::default()); }
        let roles = self.0.roles(user).await?;
        let grant = self.0.grant(user, false).await?;
        let (manage, operators) = if roles.contains(SUPER) {
            let keys = self.0.categories().await?;
            (keys.clone(), keys)
        } else {
            (grant.manage_areas.clone(), self.0.grant(user, true).await?.effective_areas())
        };
        Ok(Access::new(roles, grant, manage, operators))
    }

    pub async fn users(&self, actor: &str) -> Result<Vec<RoleUser>> {
        self.require_permission(actor, Permission::Roles).await?;
        let mut users = self.0.users().await?;
        users.sort_by(|a, b| a.user_name.encode_utf16().cmp(b.user_name.encode_utf16()));
        Ok(users)
    }

    pub async fn replace(&self, actor: &str, target: &str, values: &[String]) -> Result<RoleUser> {
        self.0.replace(actor, target, values).await
    }

    pub async fn logs(&self, actor: &str, page: i32, size: i32) -> Result<Page> {
        self.require_permission(actor, Permission::Audit).await?;
        if page < 1 { return Err(Error::Business(400, "page 必须大于等于 1".into())); }
        if !(1..=100).contains(&size) { return Err(Error::Business(400, "size 必须在 1..100 之间".into())); }
        self.0.logs(page, size).await
    }
}
