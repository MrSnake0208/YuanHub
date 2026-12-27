//! The upload and roster credentials are distinct. A diagnostic owner grants no data scopes.
use crate::diagnostics;
use async_trait::async_trait;

pub struct Owner {
    pub user: String,
    pub account: String,
    pub connection: Option<String>,
}
#[async_trait]
pub trait OpenTokens: Send + Sync {
    async fn lookup(&self, secret: &str) -> diagnostics::Result<Option<Owner>>;
    async fn bound(&self, owner: &Owner) -> diagnostics::Result<bool>;
}

pub mod upload;
pub use crate::operator::training::run::tool::Call;
use crate::{beta, consent, recruitment};
use serde::Deserialize;
use serde_json::Value;
pub use yuanhub_domain::openapi::*;
pub enum Error {
    Operator(crate::operator::Error),
    Catalog(crate::catalogs::Error),
    Inventory(crate::inventory::Error),
    Business(i32, String),
    Denied(u16, &'static str, String),
    Disabled(&'static str),
    Beta(beta::Error),
    Consent(consent::Error),
    Recruitment(recruitment::Error),
    Storage,
}
pub type Result<T> = std::result::Result<T, Error>;
pub fn business(n: i32, s: impl Into<String>) -> Error {
    Error::Business(n, s.into())
}
pub fn denied(n: u16, k: &'static str, s: impl Into<String>) -> Error {
    Error::Denied(n, k, s.into())
}
#[derive(Deserialize)]
pub struct Create {
    pub account_id: String,
    pub scopes: Vec<String>,
    pub remark: Option<String>,
    pub preset_kind: Option<String>,
    pub confirmed_scopes: Option<Vec<String>>,
}
#[derive(Deserialize)]
pub struct Change {
    #[serde(default)]
    pub grant_scopes: Vec<String>,
    #[serde(default)]
    pub revoke_scopes: Vec<String>,
    pub scopes: Option<Vec<String>>,
    pub confirmed_scopes: Option<Vec<String>>,
}
pub enum Manage {
    List,
    Create(Create),
    Secret(String),
    First(String),
    Delete(String, Option<String>),
    Update(String, Option<String>, Change),
}
pub enum Match {
    List,
    Create,
    Secret(String),
    Revoke(String),
}
pub struct Identity {
    pub grant: upload::Grant,
    pub existing_pairs_only: bool,
}
#[async_trait]
pub trait Store: Send + Sync {
    async fn training(&self, h: &str, call: Call) -> Result<Value>;
    async fn operator_catalog(&self) -> Result<Value>;
    async fn achievement_scan_catalog(&self, game: &str) -> Result<Value>;
    async fn achievement_sync(&self, grant: &upload::Grant, body: Value) -> Result<Value>;
    async fn achievements(&self, header: &str, game: &str) -> Result<Value>;
    async fn calendar_broadcast(&self, header: &str) -> Result<Value>;
    async fn calendar(
        &self,
        grant: &upload::Grant,
        events: bool,
        query: std::collections::HashMap<String, String>,
    ) -> crate::catalogs::Result<Value>;
    async fn scan(
        &self,
        c: crate::operator::Command,
        connection: &str,
    ) -> crate::operator::Result<Value>;
    async fn connection(&self, u: &str, op: Match) -> Result<Value>;
    async fn roster(&self, h: &str, account: Option<&str>) -> Result<Value>;
    async fn upload(
        &self,
        header: &str,
        scope: upload::Scope,
        key: &str,
        body: Value,
    ) -> upload::Result<()>;
    async fn inventory_import(&self, header: &str, p: &upload::Grant, body: Value)
    -> Result<Value>;
    async fn manage(&self, user: &str, op: Manage) -> Result<Value>;
    async fn authenticate(&self, header: &str, scopes: &[i32]) -> Result<Identity>;
    async fn sync(
        &self,
        id: Identity,
        call: recruitment::SyncCall,
    ) -> Result<recruitment::SyncResponse>;
}
