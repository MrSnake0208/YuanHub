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
    GrowthTargets,
    PutGrowth,
    DeleteGrowth,
    HeartPickups,
    PutHeartPickup,
    HeartTargets,
    PutHeart,
    DeleteHeart,
    UpgradePreview,
    UpgradeExecute,
    UpgradeUndoPreview,
    UpgradeUndo,
    ResetHistory,
    ResetPreview,
    ResetExecute,
    ResetUndoPreview,
    ResetUndo,
}
impl Op {
    pub fn growth_body(self) -> bool {
        use Op::*;
        matches!(
            self,
            UpgradePreview
                | UpgradeExecute
                | UpgradeUndoPreview
                | UpgradeUndo
                | ResetPreview
                | ResetExecute
                | ResetUndoPreview
                | ResetUndo
        )
    }
    pub fn reset(self) -> bool {
        use Op::*;
        matches!(
            self,
            ResetHistory | ResetPreview | ResetExecute | ResetUndoPreview | ResetUndo
        )
    }
    pub fn admin(self) -> bool {
        use Op::*;
        matches!(self, Admin | Create | Update | Delete | Image(_) | Preview)
    }
}
#[derive(Clone)]
pub struct Command {
    pub idempotency_key: Option<String>,
    pub user_agent: Option<String>,
    pub op: Op,
    pub user: String,
    pub account: String,
    pub game: Option<String>,
    pub id: String,
    pub body: Value,
    pub file: Option<Vec<u8>>,
}
pub struct Screenshot {
    pub name: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}
pub struct Contribution {
    pub action: contribution::Action,
    pub user: String,
    pub manager: bool,
    pub id: String,
    pub page: i32,
    pub body: Value,
    pub files: Vec<Screenshot>,
}
pub async fn contribute(
    store: &dyn Store,
    auth: &Authorization,
    mut c: Contribution,
) -> Result<Value> {
    if c.user.is_empty() {
        return Err(err(401, "unauthorized", "请先登录"));
    }
    if c.action.management() || c.action == contribution::Action::Overview {
        c.manager = auth
            .has_permission(&c.user, Permission::Contribution)
            .await
            .map_err(|_| storage())?;
        if c.action.management() && !c.manager {
            return Err(err(403, "forbidden", "没有面板共建站务权限"));
        }
    }
    store.contribute(c).await
}
pub async fn infer(
    store: &dyn Store,
    auth: &Authorization,
    user: &str,
    action: inference::Action,
    body: Value,
) -> Result<Value> {
    use inference::{Action, Request};
    let export = store.can_export_growth(user);
    if user.is_empty() || !auth.roles(user).await.map_err(|_| storage())?.contains(crate::admin::SUPER)
        || action == Action::Export && !export
    {
        return Err(err(403, "forbidden", "没有该操作的访问权限"));
    }
    if action != Action::Export {
        store.audit_growth(user, "OPERATOR_GROWTH_QUERY", action.name()).await?;
    }
    let request = Request::parse(action, body)?;
    let (version, model) = store.active_growth(request.expected()?).await?;
    match request {
        Request::Context => Ok(model.context(&version, export)),
        Request::Resolve(q) => model.resolve(&q),
        Request::Preview(p) => model.preview(&p),
        Request::Export(e) => {
            let rule = model.export(&e)?;
            e.check_catalog(&store.growth_entry(&e.operator_id).await?)?;
            store.audit_growth(user, "OPERATOR_GROWTH_EXPORT", &e.operator_id).await?;
            Ok(rule)
        }
    }
}

#[async_trait::async_trait]
pub trait Store: Send + Sync {
    fn can_export_growth(&self, user: &str) -> bool;
    async fn audit_growth(&self, user: &str, action: &str, target: &str) -> Result<()>;
    async fn active_growth(&self, expected: Option<&str>) -> Result<(String, std::sync::Arc<inference::Model>)>;
    async fn growth_entry(&self, id: &str) -> Result<Value>;
    async fn panel(&self, user: &str, request: panel::Request) -> Result<Value>;
    async fn contribute(&self, c: Contribution) -> Result<Value>;
    async fn training(&self, c: Training) -> Result<Value>;
    async fn execute(&self, c: Command) -> Result<Value>;
    async fn preview(&self, file: Vec<u8>) -> Result<Vec<u8>>;
}
pub struct GrowthResult {
    pub data: Value,
    pub event: Option<(&'static str, Value)>,
}
impl GrowthResult {
    pub fn read(data: Value) -> Self {
        Self { data, event: None }
    }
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
    async fn upgrade(&self, c: &Command, tx: &mut Self::Tx) -> Result<GrowthResult>;
    async fn reset(&self, c: &Command, tx: &mut Self::Tx) -> Result<GrowthResult>;
    async fn battle_panel(&self, c: &Command, tx: &mut Self::Tx) -> Result<Value>;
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

pub struct Training {
    pub action: training::Action,
    pub user: String,
    pub account: String,
    pub plan: String,
    pub date: String,
    pub id: String,
    pub body: Value,
}
#[async_trait::async_trait]
pub trait TrainingConnection: Send + Sync {
    type Tx: Send;
    async fn bind_training(
        &self,
        request: &Training,
        connection: &str,
        tx: &mut Self::Tx,
    ) -> Result<i64>;
}
