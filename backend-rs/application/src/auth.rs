use async_trait::async_trait;
use chrono::{DateTime, TimeDelta, Utc};
use std::sync::Arc;
use uuid::Uuid;
pub use yuanhub_domain::auth::{Claims, Failure, Jwt, Kind, Result, Session, WINDOW_MS};

#[derive(Clone)]
pub struct User {
    pub id: String,
    pub name: String,
    pub status: i32,
    pub closure_deadline: Option<DateTime<Utc>>,
    pub password_changed: i64,
    pub following: i32,
    pub fans: i32,
}

impl User {
    fn enabled(&self) -> Result<()> {
        if self.status <= 0 || self.closure_deadline.is_some_and(|at| at <= Utc::now()) { Err(Failure::Disabled) } else { Ok(()) }
    }
}

#[derive(Clone)]
pub struct Principal {
    user: User,
    pub(crate) access: Claims,
}

impl Principal {
    pub fn user(&self) -> &User {
        &self.user
    }

    pub fn authorities(&self) -> impl Iterator<Item = &str> {
        self.access.authorities.as_deref().unwrap_or_default().split(',').filter(|s| !s.is_empty())
    }
}

pub struct Token {
    pub value: String,
    pub before: DateTime<Utc>,
    pub after: DateTime<Utc>,
}

pub struct Login {
    pub access: Token,
    pub refresh: Token,
    pub user: User,
}

#[async_trait]
pub trait IdentityStore: Send + Sync {
    async fn limit(&self, key: &str, times: i64, seconds: u64) -> Result<()>;
    async fn check_attempts(&self, action: &str, email: &str) -> Result<()>;
    async fn clear_attempts(&self, email: &str) -> Result<()>;
    async fn credentials(&self, email: &str, password: String) -> Result<User>;
    async fn user(&self, id: &str) -> Result<User>;
    async fn start(&self, id: &str, owner: &str, start: i64, current: i64, expires: i64) -> Result<()>;
    async fn rotate(&self, id: &str, owner: &str, issued: i64, now: i64, expires: i64) -> Result<()>;
    async fn active(&self, id: &str, owner: &str) -> Result<Session>;
    async fn acknowledge(&self, id: &str, owner: &str, current: i64) -> Result<bool>;
    async fn revoke(&self, id: &str, owner: &str, expires: i64) -> Result<()>;
}

pub struct Auth {
    store: Arc<dyn IdentityStore>,
    jwt: Jwt,
    access_ttl: TimeDelta,
    refresh_ttl: TimeDelta,
}

impl Auth {
    pub fn new(store: Arc<dyn IdentityStore>, jwt: Jwt, access: i64, refresh: i64) -> Result<Self> {
        let ttl = |n| TimeDelta::try_seconds(n).filter(|t| *t > TimeDelta::zero()).ok_or(Failure::Invalid);
        Ok(Self { store, jwt, access_ttl: ttl(access)?, refresh_ttl: ttl(refresh)? })
    }

    pub async fn limit(&self, key: &str, times: i64, seconds: u64) -> Result<()> {
        self.store.limit(key, times, seconds).await
    }

    fn pair(&self, user: User, id: String, issued: DateTime<Utc>) -> Result<Login> {
        let now = Utc::now();
        let expires = issued.checked_add_signed(self.refresh_ttl).ok_or(Failure::Invalid)?;
        let access_expires = now.checked_add_signed(self.access_ttl).ok_or(Failure::Invalid)?;
        let refresh = Claims {
            sub: user.id.clone(), jti: Some(id), iat: issued.timestamp_millis(),
            exp: expires.timestamp_millis(), nbf: issued.timestamp_millis(), typ: Kind::Refresh,
            authorities: None, refresh_iat: None,
        };
        let roles = (0..=user.status).map(|n| n.to_string()).collect::<Vec<_>>().join(",");
        let access = Claims {
            sub: user.id.clone(), jti: refresh.jti.clone(), iat: now.timestamp_millis(),
            exp: access_expires.timestamp_millis(), nbf: now.timestamp_millis(), typ: Kind::Auth,
            authorities: Some(roles), refresh_iat: Some(refresh.iat),
        };
        Ok(Login {
            access: Token { value: self.jwt.sign(&access)?, before: access_expires, after: now },
            refresh: Token { value: self.jwt.sign(&refresh)?, before: expires, after: issued },
            user,
        })
    }

    pub async fn login(&self, email: &str, password: String) -> Result<Login> {
        self.store.check_attempts("login", email).await?;
        let start = Utc::now().timestamp_millis();
        let user = self.store.credentials(email, password).await?;
        user.enabled()?;
        let id = Uuid::new_v4().to_string();
        let issued = Utc::now();
        let expires = issued.checked_add_signed(self.refresh_ttl).ok_or(Failure::Invalid)?;
        self.store.start(&id, &user.id, start, issued.timestamp_millis(), expires.timestamp_millis()).await?;
        let result = self.pair(user, id, issued)?;
        self.store.clear_attempts(email).await?;
        Ok(result)
    }

    pub async fn refresh(&self, token: &str) -> Result<Login> {
        let old = self.jwt.verify(token, Kind::Refresh, Utc::now().timestamp_millis())?;
        let user = self.store.user(&old.sub).await?;
        user.enabled()?;
        if old.iat < user.password_changed {
            return Err(Failure::PasswordChanged);
        }
        let id = old.jti.ok_or(Failure::Invalid)?;
        let now = Utc::now();
        let expires = now.checked_add_signed(self.refresh_ttl).ok_or(Failure::Invalid)?;
        self.store.rotate(&id, &old.sub, old.iat, now.timestamp_millis(), expires.timestamp_millis()).await?;
        let session = self.store.active(&id, &old.sub).await?;
        let current = session.successor(old.iat, now.timestamp_millis(), user.password_changed)?;
        self.pair(user, id, DateTime::from_timestamp_millis(current).ok_or(Failure::Invalid)?)
    }

    pub async fn authenticate(&self, bearer: &str) -> Result<Principal> {
        let access = self.jwt.verify(bearer, Kind::Auth, Utc::now().timestamp_millis())?;
        let id = access.jti.as_deref().ok_or(Failure::Invalid)?;
        let user = self.store.user(&access.sub).await?;
        let mut session = self.store.active(id, &access.sub).await?;
        if session.needs_ack(&access) && !self.store.acknowledge(id, &access.sub, session.current).await? {
            session = self.store.active(id, &access.sub).await?;
        }
        if user.enabled().is_err() || session.start < user.password_changed {
            return Err(Failure::Invalid);
        }
        Ok(Principal { user, access })
    }

    // High-risk operations must re-read both documents and require the current generation.
    pub async fn fresh_user(&self, principal: &Principal) -> Result<User> {
        let access = &principal.access;
        let id = access.jti.as_deref().ok_or(Failure::Invalid)?;
        let session = self.store.active(id, &access.sub).await?;
        let user = self.store.user(&access.sub).await?;
        if !session.fresh(access, Utc::now().timestamp_millis())
            || user.status <= 0 || user.closure_deadline.is_some() || user.id != access.sub || session.start < user.password_changed
        {
            return Err(Failure::Invalid);
        }
        Ok(user)
    }

    pub async fn logout(&self, token: &str) -> Result<()> {
        // As in UserService, expired or malformed refresh credentials are idempotent no-ops.
        let Ok(refresh) = self.jwt.verify(token, Kind::Refresh, Utc::now().timestamp_millis()) else {
            return Ok(());
        };
        let id = refresh.jti.unwrap_or_else(|| format!("legacy-refresh:{}:{}", refresh.sub, refresh.iat));
        self.store.revoke(&id, &refresh.sub, refresh.exp).await
    }
}
