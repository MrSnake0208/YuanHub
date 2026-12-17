use crate::{clients::ClientStatistics, features::{Settings, ShareMode}};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use subtle::ConstantTimeEq;

pub struct Info {
    pub title: String,
    pub description: String,
    pub version: String,
    pub product_version: String,
}

#[derive(Serialize)]
pub struct Git {
    pub branch: &'static str,
    pub commit_id: &'static str,
    pub short_commit_id: &'static str,
    pub commit_time: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShareState {
    pub epoch: i64,
    pub operator: i64,
    pub star: i64,
    pub locked: bool,
    pub operator_mode: ShareMode,
    pub star_mode: ShareMode,
}

impl ShareState {
    pub fn local(features: &Settings) -> Self {
        Self {
            epoch: 1,
            operator: 0,
            star: 0,
            locked: false,
            operator_mode: features.view_mode("shareOperatorBox"),
            star_mode: features.view_mode("shareStarBag"),
        }
    }

    pub fn valid_after(&self, previous: Option<Self>) -> bool {
        self.epoch > 0
            && (0..=self.epoch).contains(&self.operator)
            && (0..=self.epoch).contains(&self.star)
            && (self.operator_mode != ShareMode::Disabled || self.operator != 0)
            && (self.star_mode != ShareMode::Disabled || self.star != 0)
            && previous.is_none_or(|old| {
                self.epoch >= old.epoch && self.operator >= old.operator && self.star >= old.star
            })
    }
}

/// Metadata snapshots do not authorize a share read or participate in draining.
#[async_trait]
pub trait Snapshots: Send + Sync {
    async fn snapshot(&self) -> Option<ShareState>;
    async fn enter(&self) -> Option<Box<dyn Send + Sync>>;
}

pub struct System {
    pub git: Option<Git>,
    pub info: Info,
    pub features: Settings,
    pub snapshots: Arc<dyn Snapshots>,
    pub documents_sha256: Option<String>,
    pub clients: ClientStatistics,
    pub release_token: ReleaseToken,
}

pub struct ReleaseToken(String);

impl ReleaseToken {
    pub fn new(token: String) -> Self {
        Self(token)
    }

    pub fn accepts(&self, credential: Option<&[u8]>) -> bool {
        !self.0.trim().is_empty()
            && credential.is_some_and(|input| bool::from(self.0.as_bytes().ct_eq(input)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_metadata_requires_an_exact_nonblank_token() {
        assert!(!ReleaseToken::new(" ".into()).accepts(Some(b" ")));
        let token = ReleaseToken::new("example".into());
        assert!(!token.accepts(None));
        assert!(!token.accepts(Some(b"example ")));
        assert!(token.accepts(Some(b"example")));
    }

    #[test]
    fn managed_epochs_never_go_backwards() {
        let old = ShareState {
            epoch: 5, operator: 3, star: 4, locked: true,
            operator_mode: ShareMode::Disabled, star_mode: ShareMode::Structured,
        };
        assert!(old.valid_after(None));
        assert!(!ShareState { epoch: 6, star: 3, ..old }.valid_after(Some(old)));
        assert!(!ShareState { operator: 0, ..old }.valid_after(None));
    }
}
