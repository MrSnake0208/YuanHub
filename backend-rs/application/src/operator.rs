use crate::admin::{Authorization, Permission};
use serde_json::Value;
pub use yuanhub_domain::operator::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Image {
    Avatar,
    Xinzhi,
    Portrait,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Public,
    Admin,
    Create,
    Update,
    Delete,
    Image(Image),
    Preview,
    Current,
    Import,
    ImportPreview,
    Reviews,
    CloseReview,
    Records,
    DeleteRecord,
    Export,
    Patch,
    Orphan,
    Annotations,
    Annotate,
    Organization,
    SaveOrganization,
    Rules,
    Relationships,
    ChangeRelationships,
    Milestones,
    SaveMilestones,
}
impl Op {
    pub fn admin(self) -> bool {
        use Op::*;
        matches!(self, Admin | Create | Update | Delete | Image(_) | Preview)
    }
}
#[derive(Clone)]
pub struct Command {
    pub user_agent: Option<String>,
    pub op: Op,
    pub user: String,
    pub account: String,
    pub game: Option<String>,
    pub id: String,
    pub body: Value,
    pub file: Option<Vec<u8>>,
}
#[async_trait::async_trait]
pub trait Store: Send + Sync {
    async fn execute(&self, c: Command) -> Result<Value>;
    async fn preview(&self, file: Vec<u8>) -> Result<Vec<u8>>;
}
/// Later batches must join the caller's transaction. No partial update on unavailable dependencies.
#[async_trait::async_trait]
pub trait LinkedWrites: Send + Sync {
    type Tx: Send;
    async fn first_recruitment(
        &self,
        user: &str,
        account: &str,
        game: &str,
        id: &str,
        tx: &mut Self::Tx,
    ) -> Result<Value>;
    async fn prune_star(&self, user: &str, account: &str, tx: &mut Self::Tx) -> Result<()>;
    async fn upgrade(&self, c: &Command, tx: &mut Self::Tx) -> Result<Value>;
    async fn reset(&self, c: &Command, tx: &mut Self::Tx) -> Result<Value>;
    async fn training(&self, c: &Command, tx: &mut Self::Tx) -> Result<Value>;
}
pub async fn authorize(auth: &Authorization, c: &Command) -> Result<()> {
    if c.op != Op::Public && c.user.is_empty() {
        return Err(err(401, "unauthorized", "请先登录"));
    }
    if matches!(c.op, Op::Create | Op::Update) {
        catalog::validate_request(&c.body)?
    }
    if c.op.admin()
        && !auth
            .has_permission(&c.user, Permission::Operator)
            .await
            .map_err(|_| storage())?
    {
        return Err(err(
            403,
            "forbidden",
            "Administrator privileges are required",
        ));
    }
    Ok(())
}
