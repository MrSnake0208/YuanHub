//! The upload and roster credentials are distinct. A diagnostic owner grants no data scopes.
use crate::{diagnostics, report};
use async_trait::async_trait;

pub struct Owner {
    pub user: String,
    pub account: String,
    pub connection: String,
}
#[async_trait]
pub trait OpenTokens: Send + Sync {
    async fn lookup(&self, secret: &str) -> diagnostics::Result<Option<Owner>>;
    async fn bound(&self, owner: &Owner) -> diagnostics::Result<bool>;
}

pub struct MatchOwner {
    pub user: String,
    pub connection: String,
}
#[async_trait]
pub trait MatchConnections: Send + Sync {
    /// Validate the retained connection, Beta, operatorMatch and tools consent.
    async fn authenticate(&self, authorization: &str) -> report::Result<MatchOwner>;
}

pub mod upload;
