use crate::{auth::User, consent::{Error, Result, Service, Work}};
use chrono::Utc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Purpose { Register, Reset, Closure }

impl Purpose {
    pub fn key(self) -> &'static str {
        match self { Self::Register => "REGISTER", Self::Reset => "RESET_PASSWORD", Self::Closure => "ACCOUNT_CLOSURE" }
    }
}

pub struct Registration {
    pub email: String,
    pub name: String,
    pub password: String,
    pub token: String,
}

fn name(raw: &str) -> Result<&str> {
    let name = raw.trim();
    if name.encode_utf16().count() < 4 {
        return Err(Error::Business(400, "用户名长度应在4-24位之间".into()));
    }
    Ok(name)
}

fn duplicate() -> Error { Error::Business(400, "用户名已存在,请重新取个名字吧".into()) }

impl Service {
    pub async fn request_code(&self, email: String, purpose: Purpose) -> Result<()> {
        if self.store.reserve(&email, purpose).await? {
            self.store.deliver(email, purpose, None);
        }
        Ok(())
    }

    pub(crate) async fn create_user(&self, work: &mut dyn Work, input: Registration, key: Option<String>) -> Result<User> {
        let name = name(&input.name)?;
        if work.name_exists(name).await? { return Err(duplicate()); }
        self.store.verify(&input.email, Purpose::Register, input.token.trim(), key).await?;
        let encoded = self.store.encode(input.password).await?;
        work.insert(name, &input.email, encoded).await
    }

    pub async fn reset(&self, email: String, code: String, password: String) -> Result<()> {
        self.store.check_code(&email).await?;
        self.store.verify(&email, Purpose::Reset, &code, None).await?;
        let user = self.store.by_email(&email).await?.ok_or_else(|| Error::Business(401, "验证码错误或已过期，请核对或重新获取".into()))?;
        self.modify(&user.id, None, password).await
    }

    pub async fn modify(&self, id: &str, original: Option<String>, password: String) -> Result<()> {
        let (user, previous) = self.store.password(id).await?;
        if let Some(raw) = original {
            if !self.store.matches(raw, previous.clone()).await? {
                return Err(Error::Business(400, "原密码错误".into()));
            }
            if Utc::now().timestamp_millis().saturating_sub(user.password_changed) < 600_000 {
                return Err(Error::Business(400, "密码修改过于频繁".into()));
            }
        }
        let encoded = self.store.encode(password).await?;
        // No account cache: both access and refresh re-read pwdUpdateTime.
        self.store.change(id, previous, encoded).await
    }

    pub async fn rename(&self, id: &str, raw: &str) -> Result<()> {
        let user = self.store.profile(id).await?.ok_or(Error::Storage)?;
        let name = name(raw)?;
        if user.name == name { return Ok(()); }
        if self.store.work(false).await?.name_exists(name).await? { return Err(duplicate()); }
        self.store.rename(id, name).await
    }

    pub async fn search(&self, raw: &str, page: i32, size: i32) -> Result<Vec<User>> {
        let term = raw.trim();
        if !(2..=48).contains(&term.encode_utf16().count()) {
            return Err(Error::Business(400, "请输入 2 至 48 个字符的用户名".into()));
        }
        self.store.search(term, (page as u64 - 1) * size as u64, size.into()).await
    }
}

#[derive(Debug)]
pub enum ClosureError {
    MailUnavailable,
    Admin,
    Account(Error),
}

impl From<Error> for ClosureError {
    fn from(error: Error) -> Self { Self::Account(error) }
}

pub type ClosureResult = std::result::Result<serde_json::Value, ClosureError>;

#[async_trait::async_trait]
pub trait Closure: Send + Sync {
    async fn overview(&self, user: &str) -> ClosureResult;
    async fn code(&self, user: &str) -> ClosureResult;
    async fn apply(&self, user: &User, password: String, code: String) -> ClosureResult;
    async fn cancel(&self, user: &str) -> ClosureResult;
}
