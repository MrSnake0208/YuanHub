use crate::admin::{Authorization, Permission};
use serde_json::Value;
use std::collections::HashMap;
pub use yuanhub_domain::inventory::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Op {
    Current,
    Summary,
    Records,
    Acquired,
    ByDay,
    Export,
    Import,
    Preview,
    Annotate,
    Favorites,
    AddFavorite,
    RemoveFavorite,
    Delete,
    Restore,
    Correct,
    CorrectRewards,
    Undo,
    Catalog,
    Admin,
    ImageHosts,
    Create,
    Update,
    DrawContext,
    Draw,
    MailCurrent,
    MailHistory,
    MailDaily,
    MailSave,
    MailSync,
    MailClaim,
}
impl Op {
    pub fn mailbox(self) -> bool {
        use Op::*;
        matches!(
            self,
            MailCurrent | MailHistory | MailDaily | MailSave | MailSync | MailClaim
        )
    }
}
pub struct Command {
    pub op: Op,
    pub user: String,
    pub id: String,
    pub entry: String,
    pub query: HashMap<String, String>,
    pub items: Vec<String>,
    pub body: Value,
    pub file: Option<Vec<u8>>,
}
impl Command {
    pub fn param(&self, key: &str) -> Option<&str> {
        self.query.get(key).map(String::as_str)
    }
    pub fn require(&self, key: &str) -> Result<&str> {
        self.param(key)
            .ok_or_else(|| schema(format!("Missing query parameter: {key}")))
    }
    pub fn account(&self) -> Result<&str> {
        self.require("account_id")
    }
    pub fn entity(&self) -> Result<Option<&str>> {
        match self.param("entity_type") {
            None => Ok(None),
            Some(v @ ("agent" | "item")) => Ok(Some(v)),
            _ => Err(schema("entity_type must be item or agent")),
        }
    }
}
#[async_trait::async_trait]
pub trait Store: Send + Sync {
    async fn execute(&self, c: Command) -> Result<Value>;
    async fn icon(&self, id: &str, revision: &str) -> Result<Option<Vec<u8>>>;
}
pub async fn execute(store: &dyn Store, auth: &Authorization, c: Command) -> Result<Value> {
    use Op::*;
    if c.op != Catalog && c.user.is_empty() {
        return Err(err(401, "unauthorized", "请先登录"));
    }
    if matches!(c.op, Admin | ImageHosts | Create | Update)
        && !auth
            .has_permission(&c.user, Permission::Operator)
            .await
            .map_err(|_| storage())?
    {
        return Err(err(403, "forbidden", "没有道具目录管理权限"));
    }
    store.execute(c).await
}
/// The connection adapter must supply a verified binding and scope, never a body-supplied user.
#[async_trait::async_trait]
pub trait OpenInventory: Send + Sync {
    type Tx: Send;
    async fn account(&self, user: &str, account: &str) -> Result<Value>;
    async fn current(&self, user: &str, account: &str, entity: Option<&str>) -> Result<Value>;
    async fn import(
        &self,
        user: &str,
        account: &str,
        connection: &str,
        batch: Exchange,
    ) -> Result<Value>;
    /// The caller owns the V2 receipt, credential recheck and commit. An error must abort both writes.
    async fn upload_v2(
        &self,
        user: &str,
        account: &str,
        connection: &str,
        batch: Exchange,
        tx: &mut Self::Tx,
    ) -> Result<()>;
    async fn export(
        &self,
        user: &str,
        account: &str,
        rewards: bool,
        from: Option<Time>,
        to: Option<Time>,
    ) -> Result<Value>;
    async fn first_sync(
        &self,
        user: &str,
        account: &str,
        connection: &str,
    ) -> Result<Option<Value>>;
}
pub struct Agent {
    pub name: String,
    pub games: Vec<String>,
}
impl Agent {
    pub fn supports(&self, game: &str) -> bool {
        self.games.is_empty() || self.games.iter().any(|g| g == game)
    }
}
#[async_trait::async_trait]
pub trait Operators: Send + Sync {
    type Tx: Send;
    async fn agent(&self, id: &str, tx: &mut Self::Tx) -> Result<Option<Agent>>;
    async fn agents(&self) -> Result<(String, Vec<Value>)>;
}
#[async_trait::async_trait]
pub trait LinkedWrites: Send + Sync {
    type Tx: Send;
    /// Publish the returned mailbox version only after the importing transaction commits.
    async fn consume_daily(
        &self,
        user: &str,
        record: &Record,
        tx: &mut Self::Tx,
    ) -> Result<Option<i64>>;
    async fn operator(&self, user: &str, account: &str, tx: &mut Self::Tx) -> Result<()>;
    async fn star(&self, user: &str, account: &str, tx: &mut Self::Tx) -> Result<()>;
}
