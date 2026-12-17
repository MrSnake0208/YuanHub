use crate::{
    admin::{Authorization, Names},
    report::{
        AutomationReports, Error, Integration, Principal, Result, Reviews, Scope, Time, storage,
        upper,
    },
};
use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub const SCOPES: [(&str, &str); 4] = [
    ("feedback:read", "读取授权范围内的反馈工单"),
    ("feedback:analysis:write", "写入反馈 Agent 分析"),
    ("diagnostics:read", "读取 MaaYuan 诊断问题与事件"),
    ("diagnostics:analysis:write", "写入 MaaYuan 诊断 AI 分析"),
];
impl Scope {
    pub fn key(self) -> &'static str {
        SCOPES[match self {
            Self::Read => 0,
            Self::AnalysisWrite => 1,
            Self::DiagnosticRead => 2,
            Self::DiagnosticWrite => 3,
        }]
        .0
    }
}
pub fn external(status: u16, code: &'static str, message: impl Into<String>) -> Error {
    Error::External(status, code, message.into())
}
pub fn schema(message: impl Into<String>) -> Error {
    external(400, "schema_validation_failed", message)
}
#[derive(Deserialize)]
pub struct Create {
    pub name: String,
    pub scopes: Vec<String>,
    pub feedback_areas: Option<Names>,
    pub expires_at: Option<Time>,
}
pub struct Token {
    pub id: String,
    pub user: String,
    pub name: String,
    pub scopes: Names,
    pub areas: Option<Names>,
    pub enabled: bool,
    pub created: Time,
    pub expires: Option<Time>,
    pub used: Option<Time>,
    pub revoked: Option<Time>,
}
impl Token {
    pub fn response(&self, secret: Option<&str>) -> Value {
        let mut scopes = self.scopes.iter().collect::<Vec<_>>();
        scopes.sort();
        let mut v = json!({"token_id":self.id});
        if let Some(s) = secret {
            v["token"] = json!(s);
        }
        v["name"] = json!(self.name);
        v["scopes"] = json!(scopes);
        v["feedback_areas"] = json!(self.areas);
        if secret.is_none() {
            v["enabled"] = json!(self.enabled && self.revoked.is_none());
        }
        v["created_at"] = json!(self.created);
        v["expires_at"] = json!(self.expires);
        if secret.is_none() {
            v["last_used_at"] = json!(self.used);
            v["revoked_at"] = json!(self.revoked);
        }
        v
    }
    fn check(&self, scope: Scope, now: Time) -> Result<()> {
        if !self.enabled || self.revoked.is_some() {
            return Err(external(
                401,
                "integration_token_revoked",
                "Integration token has been revoked",
            ));
        }
        if self.expires.is_some_and(|t| t <= now) {
            return Err(external(
                401,
                "integration_token_expired",
                "Integration token has expired",
            ));
        }
        if !self.scopes.contains(scope.key()) {
            return Err(external(
                403,
                "integration_scope_missing",
                format!("Integration token lacks {}", scope.key()),
            ));
        }
        Ok(())
    }
}
#[async_trait]
pub trait Credentials: Send + Sync {
    async fn keys(&self) -> Result<Names>;
    async fn insert(&self, t: &Token, secret: &str) -> Result<()>;
    async fn find(&self, secret: &str) -> Result<Option<Token>>;
    async fn touch(&self, id: &str, now: Time) -> Result<()>;
    async fn list(&self, user: &str) -> Result<Vec<Token>>;
    async fn revoke(&self, user: &str, id: &str) -> Result<Token>;
}
pub struct Service {
    pub store: Arc<dyn Credentials>,
    pub auth: Arc<Authorization>,
    pub external: bool,
    pub reports: Arc<dyn AutomationReports>,
    pub reviews: Arc<dyn Reviews>,
}
impl Service {
    pub async fn create(&self, user: &str, c: Create) -> Result<Value> {
        let areas = c
            .feedback_areas
            .map(|v| v.iter().map(|a| upper(a)).collect::<Names>());
        let reader = c.scopes == [Scope::DiagnosticRead.key()]
            && areas
                .as_ref()
                .is_some_and(|v| v.len() == 1 && v.contains("MAAYUAN"));
        if !(self.auth.admin_capability(user).await.map_err(storage)?
            || reader
                && self
                    .auth
                    .can_read_maayuan_diagnostics(user)
                    .await
                    .map_err(storage)?)
        {
            return Err(external(
                403,
                "integration_admin_required",
                "当前账号没有签发此范围令牌的权限",
            ));
        }
        if c.name.trim().is_empty() {
            return Err(external(400, "invalid_name", "name 不能为空"));
        }
        if c.name.trim().encode_utf16().count() > 80 {
            return Err(external(400, "invalid_name", "name 最长 80 个字符"));
        }
        if c.scopes.is_empty() {
            return Err(external(400, "invalid_scopes", "scopes 不能为空"));
        }
        let scopes: Names = c.scopes.iter().cloned().collect();
        if scopes.len() != c.scopes.len() {
            return Err(external(400, "invalid_scopes", "scopes 不得重复"));
        }
        if let Some(s) = scopes.iter().find(|s| !SCOPES.iter().any(|(k, _)| k == *s)) {
            return Err(external(400, "invalid_scope", format!("未知 scope: {s}")));
        }
        if let Some(v) = &areas {
            if v.is_empty() {
                return Err(external(
                    400,
                    "invalid_feedback_areas",
                    "feedback_areas 为空时请省略该字段",
                ));
            }
            let keys = self.store.keys().await?;
            if let Some(a) = v.iter().find(|a| !keys.contains(*a)) {
                return Err(external(
                    400,
                    "invalid_feedback_area",
                    format!("未知反馈板块: {a}"),
                ));
            }
        }
        let now = Utc::now();
        if c.expires_at.is_some_and(|e| e <= now) {
            return Err(external(
                400,
                "invalid_expiry",
                "expires_at 必须晚于当前时间",
            ));
        }
        if !self.external {
            return Err(Error::Disabled("externalAnalysis"));
        }
        let secret = format!("yhi_{}", URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>()));
        let token = Token {
            id: format!("int_{}", uuid::Uuid::new_v4().simple()),
            user: user.into(),
            name: c.name.trim().into(),
            scopes,
            areas,
            created: now,
            enabled: true,
            used: None,
            revoked: None,
            expires: c.expires_at,
        };
        self.store.insert(&token, &secret).await?;
        Ok(token.response(Some(&secret)))
    }
}
#[async_trait]
impl Integration for Service {
    async fn validate(&self, authorization: &str, scope: Scope) -> Result<Principal> {
        let secret = authorization
            .strip_prefix("Bearer ")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                external(
                    401,
                    "integration_token_missing",
                    "Integration token is missing",
                )
            })?;
        let t = self.store.find(secret).await?.ok_or_else(|| {
            external(
                401,
                "integration_token_invalid",
                "Integration token is invalid",
            )
        })?;
        let now = Utc::now();
        t.check(scope, now)?;
        let allowed = if scope == Scope::DiagnosticRead {
            self.auth.can_read_maayuan_diagnostics(&t.user).await
        } else {
            self.auth.admin_capability(&t.user).await
        }
        .map_err(storage)?;
        if !allowed {
            return Err(external(
                403,
                "integration_owner_forbidden",
                "Integration token owner lacks the required access",
            ));
        }
        if self.external {
            let _ = self.store.touch(&t.id, now).await;
        }
        Ok(Principal {
            user: t.user,
            token_id: t.id,
            areas: t.areas,
        })
    }
}

pub fn bounded_areas(granted: &Names, allowed: Option<&Names>) -> Names {
    match allowed {
        None => granted.clone(),
        Some(v) => granted & &v.iter().map(|s| upper(s)).collect::<Names>(),
    }
}
pub fn queue_projection(page: &Value) -> Value {
    let items=page["reports"].as_array().into_iter().flatten().map(|r|
        json!({"id":r["id"],"content":r["content"],"type":r["type"],"area":r["area"],"status":r["status"],
            "work_area":r["work_area"],"merged_into_id":r["merged_into_id"],"merged_count":r["merged_count"],
            "team_unread":r["team_unread"],"needs_reply":r["needs_reply"],"created_at":r["created_at"],"updated_at":r["updated_at"],
            "source":r["source"],"diagnostic_report":r["diagnostic_report"]})).collect::<Vec<_>>();
    json!({"reports":items,"total":page["total"],"page":page["page"],"page_size":page["page_size"],
        "sort_by":page["sort_by"],"sort_order":page["sort_order"],"diagnostic_counts":page["diagnostic_counts"]})
}
pub fn detail_projection(t: &crate::report::Ticket, email: Option<String>) -> Value {
    let url = |id: &str| format!("/open-api/feedback/{}/attachments/{id}", t.id);
    let messages=t.messages.iter().map(|m|json!({"id":m.id,"sender_kind":m.sender_kind,"content":m.content,
        "images":m.images.iter().map(|a|json!({"id":a.id,"download_url":url(&a.id)})).collect::<Vec<_>>(),
        "files":m.files.iter().map(|a|json!({"id":a.id,"name":a.name,"mime":a.mime,"size":a.size,"download_url":url(&a.id)})).collect::<Vec<_>>(),
        "created_at":m.created_at})).collect::<Vec<_>>();
    json!({"id":t.id,"title":t.title,"reporter_email":email,"content":t.content,"type":t.normalized_type(),
        "area":t.board(),"status":t.status,"work_area":t.board(),"merged_into_id":t.merged_into_id,"merged_count":t.merged_count,
        "team_unread":t.last()>=0 && t.team_read_reporter_index.is_some_and(|i|i<t.last()),"needs_reply":t.needs_reply(),
        "messages":messages,"diagnostics":null,"created_at":t.created_at,"updated_at":t.updated_at,"source":t.source,"diagnostic_report":t.diagnostic_report})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allowed_areas_only_narrow_grants() {
        let granted: Names = ["BUG".into(), "OTHER".into()].into();
        assert_eq!(
            bounded_areas(&granted, Some(&[" other ".into(), "MAAYUAN".into()].into())),
            Names::from(["OTHER".into()])
        );
        assert!(bounded_areas(&granted, Some(&Names::new())).is_empty());
    }
    #[test]
    fn scopes_are_not_implied_and_expiry_is_exclusive() {
        let now = Utc::now();
        let mut t = Token {
            id: String::new(),
            user: String::new(),
            name: String::new(),
            scopes: [Scope::AnalysisWrite.key().into()].into(),
            areas: None,
            created: now,
            expires: None,
            enabled: true,
            revoked: None,
            used: None,
        };
        assert!(matches!(
            t.check(Scope::Read, now),
            Err(Error::External(403, "integration_scope_missing", _))
        ));
        t.expires = Some(now);
        assert!(matches!(
            t.check(Scope::AnalysisWrite, now),
            Err(Error::External(401, "integration_token_expired", _))
        ));
        t.enabled = false;
        assert!(matches!(
            t.check(Scope::Read, now),
            Err(Error::External(401, "integration_token_revoked", _))
        ));
        assert!(t.response(None).get("token").is_none());
    }
}
