use crate::{
    beta, consent, integration,
    media::{self, DiagnosticImage},
    report::{self, Integration, Scope, Time},
};
use async_trait::async_trait;
use chrono::Utc;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
pub use yuanhub_domain::diagnostics::*;

use crate::openapi::{OpenTokens, Owner};
pub enum Payload {
    Legacy(Vec<Vec<u8>>),
    Direct(Vec<Declaration>, Option<Declaration>),
}
impl Payload {
    pub fn size(&self) -> i64 {
        match self {
            Self::Legacy(v) => v.iter().map(|b| b.len() as i64).sum(),
            Self::Direct(images, log) => images.iter().chain(log).map(|d| d.size).sum(),
        }
    }
}
#[async_trait]
pub trait Intake: Send + Sync {
    fn direct(&self) -> bool;
    async fn charge(&self, quota: Quota) -> Result<()>;
    async fn recorded(&self, id: &str, digest: &str) -> Result<bool>;
    async fn persist(&self, p: &Owner, m: &Manifest, files: Payload, digest: &str) -> Result<Value>;
    async fn complete(&self, p: &Owner, id: &str) -> Result<Value>;
}
pub struct Service {
    pub tokens: Arc<dyn OpenTokens>,
    pub intake: Arc<dyn Intake>,
    pub jpeg: Arc<dyn DiagnosticImage>,
    pub beta: Arc<beta::Service>,
    pub consent: Arc<consent::Service>,
    pub enabled: bool,
    pub integration: Arc<integration::Service>,
    pub center: Arc<dyn Center>,
}
impl Service {
    pub async fn authenticate(&self, header: &str) -> Result<Owner> {
        let denial = |c| reject(c, "diagnostic_request_rejected");
        let secret = header
            .strip_prefix("Bearer ")
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with("sha256:"))
            .ok_or_else(|| denial(401))?;
        let p = self
            .tokens
            .lookup(secret)
            .await?
            .ok_or_else(|| denial(401))?;
        self.beta.require_access(&p.user).await.map_err(|e| {
            denial(match e {
                beta::Error::Refused(c, ..) => c,
                beta::Error::Business(c, _) => c as u16,
                _ => 503,
            })
        })?;
        if !self.enabled {
            return Err(denial(404));
        }
        self.consent
            .require_account(&p.user, None)
            .await
            .map_err(|e| {
                denial(match e {
                    consent::Error::Restricted
                    | consent::Error::Changed
                    | consent::Error::Conflict
                    | consent::Error::Purpose => 409,
                    consent::Error::Login => 401,
                    consent::Error::Business(c, _) => c as u16,
                    _ => 503,
                })
            })?;
        if !self.tokens.bound(&p).await? {
            return Err(denial(401));
        }
        self.intake.charge(quota(&p.user, None, Utc::now())).await?;
        Ok(p)
    }
    pub async fn website(&self, user: &str, account: String) -> Result<Owner> {
        if !self.enabled {
            return Err(reject(404, "diagnostic_request_rejected"));
        }
        let p = Owner { user: user.into(), account, connection: None };
        self.intake.charge(quota(user, None, Utc::now())).await?;
        if p.account.trim().is_empty() || p.account.len() > 128 || !self.tokens.bound(&p).await? {
            return Err(reject(403, "diagnostic_request_rejected"));
        }
        Ok(p)
    }
    async fn packet(&self, p: &Owner, m: &Manifest, bytes: i64) -> Result<()> {
        self.intake
            .charge(quota(
                &p.user,
                Some((&p.account, bytes, m.feature == "star_backpack_scan")),
                Utc::now(),
            ))
            .await
    }
    pub async fn receive(&self, p: &Owner, manifest: &[u8], files: Vec<Vec<u8>>) -> Result<Value> {
        let m = if p.connection.is_none() {
            Manifest::reward(manifest)?
        } else {
            Manifest::parse(manifest)?
        };
        if m.images.len() != files.len() {
            return Err(reject(422, "Image index/count mismatch"));
        }
        let digest = submission_digest(&p.user, &p.account, "multipart", manifest, &files);
        if self.intake.recorded(&m.event_id, &digest).await? {
            return Ok(json!({"status":"duplicate","event_id":m.event_id}));
        }
        let mut images = vec![];
        for (file, i) in files.iter().zip(&m.images) {
            let roi = (i.roi[2] as usize, i.roi[3] as usize);
            images.push(self.jpeg.jpeg(file, roi, true).map_err(|e| match e {
                media::Error::Status(422, m) => reject(
                    422,
                    match m.as_str() {
                        "Invalid JPEG dimensions or ROI" => "Invalid JPEG dimensions or ROI",
                        "Invalid JPEG" => "Invalid JPEG",
                        _ => "Invalid JPEG pixels",
                    },
                ),
                _ => reject(503, "JPEG encoder unavailable"),
            })?);
        }
        self.packet(p, &m, files.iter().map(|f| f.len() as i64).sum())
            .await?;
        self.intake.persist(p, &m, Payload::Legacy(images), &digest).await
    }
    pub async fn intent(&self, p: &Owner, bytes: &[u8]) -> Result<Value> {
        if !self.intake.direct() {
            return Err(reject(409, "direct_upload_unavailable"));
        }
        let Intent {
            manifest: m,
            uploads,
            log,
        } = Intent::parse(bytes)?;
        let digest = submission_digest(&p.user, &p.account, "direct", bytes, &[]);
        if self.intake.recorded(&m.event_id, &digest).await? {
            return Ok(json!({"status":"duplicate","event_id":m.event_id,"uploads":[]}));
        }
        let files = Payload::Direct(uploads, log);
        self.packet(p, &m, files.size()).await?;
        self.intake.persist(p, &m, files, &digest).await
    }
    pub async fn complete(&self, p: &Owner, id: &str, bytes: &[u8]) -> Result<Value> {
        if !serde_json::from_slice::<Unique>(bytes)
            .is_ok_and(|v| v.0.as_object().is_some_and(|o| o.is_empty()))
        {
            return Err(reject(400, "Expected empty JSON object"));
        }
        self.intake.complete(p, &id.to_lowercase()).await
    }
    pub async fn open(&self, header: &str, scope: Scope, media: bool) -> report::Result<String> {
        let p = self.integration.validate(header, scope).await?;
        if !p.areas.is_some_and(|a| a.contains("MAAYUAN")) {
            return Err(integration::external(
                403,
                "diagnostics_area_missing",
                "Integration token must include MAAYUAN",
            ));
        }
        if scope == Scope::DiagnosticWrite {
            self.center.require_access(&p.user).await?;
        }
        if !media && !self.integration.external {
            return Err(report::Error::Disabled("externalAnalysis"));
        }
        Ok(p.user)
    }
}
pub struct Filter {
    pub status: String,
    pub reason: Option<String>,
    pub q: Option<String>,
    pub sort: String,
    pub page: i32,
    pub size: i32,
    pub feature: Option<String>,
    pub version: Option<String>,
}
#[derive(Deserialize)]
pub struct Update {
    pub status: String,
    pub note: Option<String>,
}
#[derive(Deserialize)]
pub struct Analysis {
    pub summary: String,
    pub suggested_action: String,
    pub model: Option<String>,
    pub source: String,
}
pub enum Contribution {
    Url(String, Time),
    Local(Option<report::Download>),
}
#[async_trait]
pub trait Center: Send + Sync {
    async fn require_access(&self, user: &str) -> report::Result<()>;
    // Only a website operator already checked by require_access has no integration owner.
    async fn list(&self, filter: Filter, integration_owner: Option<&str>) -> report::Result<Value>;
    async fn detail(&self, id: &str, version: Option<&str>, integration_owner: Option<&str>) -> report::Result<Value>;
    async fn events(&self, feature: &str, after: Option<&str>, cursor: Option<&str>, size: i32, integration_owner: Option<&str>) -> report::Result<Value>;
    async fn event(&self, id: &str, integration_owner: Option<&str>) -> report::Result<Value>;
    async fn media(
        &self,
        event: &str,
        id: &str,
        integration_owner: Option<&str>,
    ) -> report::Result<report::Download>;
    async fn log(&self, event: &str) -> report::Result<String>;
    async fn update(
        &self,
        id: &str,
        user: &str,
        r: Update,
        version: Option<&str>,
    ) -> report::Result<Value>;
    async fn analysis(&self, id: &str, r: Analysis) -> report::Result<Value>;
    async fn contribution(
        &self,
        user: &str,
        id: &str,
        index: usize,
        url_only: bool,
    ) -> report::Result<Contribution>;
}
