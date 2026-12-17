use crate::admin::{Authorization, Permission};
use Op::*;
use serde_json::Value;
use std::collections::HashMap;
pub use yuanhub_domain::catalogs::*;
pub struct Command {
    pub op: Op,
    pub actor: String,
    pub id: String,
    pub query: HashMap<String, String>,
    pub body: Value,
}
impl Command {
    pub fn param(&self, k: &str) -> Option<&str> {
        self.query.get(k).map(String::as_str)
    }
}
#[async_trait::async_trait]
pub trait Store: Send + Sync {
    async fn execute(&self, c: Command) -> Result<Value>;
}
/// Both stages share the caller's account deletion transaction.
pub enum CascadeStep {
    Ledger,
    Redeem,
}
#[async_trait::async_trait]
pub trait OwnedRecords: Send + Sync {
    type Transaction: Send;
    async fn delete_owned(
        &self,
        step: CascadeStep,
        user: &str,
        account: &str,
        tx: &mut Self::Transaction,
    ) -> Result<()>;
}
pub async fn execute(store: &dyn Store, auth: &Authorization, c: Command) -> Result<Value> {
    let rule = match c.op {
        Levels | Level | Catalog | Codes => return store.execute(c).await,
        AdminLevels | CreateLevel | UpdateLevel | Archive | Restore | History | PreviewImport
        | CommitImport | Export => {
            Some((Permission::Level, "Administrator privileges are required"))
        }
        AdminCatalog | CreatePackage | UpdatePackage | CreateCampaign | PreviewCampaign
        | UpdateCampaign | Settings => Some((Permission::Ledger, "需要广陵账房公共数据维护权限")),
        AdminCodes | CreateCode | PreviewCodes | BatchCodes | UpdateCode | Enable => {
            Some((Permission::Calendar, "需要活动日历维护权限"))
        }
        Plans | Plan | CreatePlan | UpdatePlan | DeletePlan | Purchases | SetQuantity | Mark
        | Unmark => None,
    };
    if c.actor.is_empty() {
        return Err(err(401, "unauthorized", "请先登录"));
    }
    if let Some((p, msg)) = rule
        && !auth
            .has_permission(&c.actor, p)
            .await
            .map_err(|_| storage())?
    {
        return Err(err(403, "forbidden", msg));
    }
    store.execute(c).await
}
