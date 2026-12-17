pub use yuanhub_domain::report::*;
use crate::{admin::Names,notification::Created};
use async_trait::async_trait;
use serde::Deserialize;
use serde_json::Value;
pub mod projection;

#[derive(Default,Deserialize)]
pub struct Create {
    #[serde(rename="type",default="legacy")] pub ty: String,
    pub area: Option<String>, pub category: Option<String>, pub title: Option<String>, pub content: String,
    #[serde(default)] pub media_ids: Vec<String>, #[serde(default)] pub public_consent: bool,
    #[serde(default)] pub client_info_consent: bool, pub diagnostics: Option<ClientDiagnostics>,
    #[serde(skip)] pub agent: Option<String>, #[serde(skip)] pub address: Option<String>,
}
fn legacy() -> String { "FEEDBACK".into() }
#[derive(Deserialize)]
pub struct ClientDiagnostics { pub product_version: Option<String>, pub frontend_commit: Option<String>, pub build_time: Option<String> }
#[derive(Deserialize)]
pub struct Append {
    pub content: String, pub actor_mode: Option<String>, #[serde(default)] pub media_ids: Vec<String>,
}
#[derive(Deserialize)]
pub struct Status {
    pub status: String, pub actor_mode: Option<String>, pub reason: Option<String>,
    #[serde(default="complete")] pub complete_public_feedback: bool,
}
fn complete() -> bool { true }
pub struct Query {
    pub mine: bool, pub page: i32, pub size: i32, pub queue: Option<String>, pub needs_reply: bool,
    pub sort: String, pub order: String, pub status: Option<String>, pub ty: Option<String>,
    pub category: Option<String>, pub area: Option<String>, pub reporter: Option<String>,
    pub product: Option<String>, pub q: Option<String>, pub counts: bool, pub source: Option<String>,
    pub diagnostic: Vec<(&'static str,String)>,
}
pub enum CategoryChange {
    Add(String), Rename(String,String), Visibility(String,bool), Order(Vec<String>,Vec<String>),
}
pub enum Workflow {
    Area(String,String), Park(Option<String>,Option<String>), Unpark, Merge(String),
    Publish(String,Option<String>,Option<String>), Unpublish, PublicStatus(String), Type(String),
    Versions(Option<String>,Option<String>),
}
pub enum Command {
    Create(Create), List(Query), Detail(String,bool), Append(String,Append), Status(String,Status),
    Products, Summary, Read(String,String), Events(String), Change(String,Workflow), Versions,
    Access, Grants, Candidates(String,i32,i32), Update(String,Box<access::GrantUpdate>),
    Delete(String,Option<String>), Category(CategoryChange),
}
pub struct Download { pub bytes: Vec<u8>, pub mime: String, pub name: String }
#[async_trait]
pub trait Store: Send+Sync {
    async fn execute(&self,user: &str,command: Command) -> Result<Value>;
    async fn download(&self,user: &str,ticket: &str,media: &str) -> Result<Download>;
}

pub struct Notice<'a> {
    pub user: &'a str, pub actor: &'a str, pub ticket: &'a str, pub kind: &'static str,
    pub title: String, pub body: String, pub summary: Option<String>, pub event: Option<&'static str>, pub index: Option<i32>,
}
#[async_trait]
pub trait Notifications<T>: Send+Sync {
    async fn merge(&self,tx: &mut T,notice: Notice<'_>) -> Result<Created>;
    async fn clear(&self,tx: &mut T,ticket: &str,through: Option<i32>) -> Result<()>;
    fn publish(&self,created: Created);
}

// No implementation is installed until integration can check revocation, expiry, scope and owner.
#[derive(Clone,Copy,PartialEq)]
pub enum Scope { Read, AnalysisWrite }
pub struct Principal {
    pub user: String, pub token_id: String, pub areas: Option<Names>,
}
#[async_trait]
pub trait Integration: Send+Sync {
    async fn validate(&self,authorization: &str,scope: Scope) -> Result<Principal>;
}
pub struct Automation {
    principal: Principal,
    scope: Scope,
}
impl Automation {
    pub async fn authorize(integration: &dyn Integration,authorization: &str,scope: Scope) -> Result<Self> {
        let principal=integration.validate(authorization,scope).await?;
        if principal.user.trim().is_empty() || principal.token_id.trim().is_empty() {
            return Err(forbidden("没有该反馈模块的后台查看权限"));
        }
        Ok(Self {principal,scope})
    }
    pub fn require(&self,scope: Scope) -> Result<&Principal> {
        if self.scope!=scope { return Err(forbidden("没有该反馈模块的后台查看权限")); }
        Ok(&self.principal)
    }
}
#[async_trait]
pub trait AutomationReports: Send+Sync {
    async fn queue(&self,auth: Automation,query: Query) -> Result<Value>;
    async fn detail_without_read(&self,auth: Automation,id: &str,include_email: bool) -> Result<Value>;
    async fn events(&self,auth: Automation,id: &str) -> Result<Value>;
    async fn attachment(&self,auth: Automation,id: &str,media: &str) -> Result<Download>;
}
pub struct Review {
    pub id: String, pub ticket: String, pub ticket_updated: Time, pub token: String, pub actor: String,
    pub analysis: review::Analysis, pub created: Time, pub updated: Time, pub stale: bool,
}
#[async_trait]
pub trait Reviews: Send+Sync {
    async fn latest(&self,auth: Automation,id: &str) -> Result<Option<Review>>;
    async fn save(&self,auth: Automation,id: &str,expected: Time,input: review::Analysis) -> Result<Review>;
}
#[async_trait]
pub trait DiagnosticTickets<T>: Send+Sync {
    async fn insert(&self,tx: &mut T,user: &str,account: &str,event: &str,summary: DiagnosticReport,assets: &[crate::media::Asset]) -> Result<String>;
}
