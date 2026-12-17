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
    pub file: Option<journal::Fingerprint>,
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
/// All stages share the caller's account deletion transaction.
#[derive(Clone, Copy)]
pub enum CascadeStep {
    Mailbox,
    Inventory,
    OperatorCurrent,
    OperatorRecords,
    OperatorCorrections,
    OperatorImports,
    OperatorReviews,
    OperatorAnnotations,
    OperatorGrowthTargets,
    OperatorHeartTargets,
    OperatorUpgrades,
    OperatorResets,
    StarReceipts,
    OperatorTrainingWorkspace,
    OperatorReserveWorkspace,
    OperatorTrainingReceipts,
    OperatorStaminaSchedule,
    OperatorDailyTasks,
    OperatorPlannerImports,
    OperatorMilestones,
    OperatorRelationships,
    OperatorOrganization,
    StarWorkspace,
    Recruitment,
    RecruitmentSync,
    InventoryRevision,
    Stronghold,
    Ledger,
    Redeem,
    Calendar,
    Achievement,
    Bond,
    Connections,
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
    ) -> crate::account::Result<()>;
}
pub async fn execute(store: &dyn Store, auth: &Authorization, mut c: Command) -> Result<Value> {
    let rule = match c.op {
        Events
        | Rewards
        | Subscriptions
        | Summary
        | Subscription
        | Subscribe
        | Completion
        | Progress
        | Collect
        | PrivateItems
        | PrivateItem
        | NewPrivate
        | EditPrivate
        | DeletePrivate
        | SuggestEvent
        | MyEvents
        | EventSuggestion
        | MyAchievements
        | SuggestAchievement
        | SuggestOptions
        | AchievementSuggestion
        | BattleRecord
        | BattleBatch
        | BondCatalog
        | BondArchive
        | BondRecord
        | BondBatch
        | BondExport
        | BondPreview
        | BondConfirm
        | AchievementCatalog
        | AchievementArchive
        | AchievementRecord
        | AchievementBatch
        | AchievementExport
        | AchievementPreview
        | AchievementConfirm => None,
        EditRewards | CopyRewards | PreviewRewards | SaveRewards => {
            Some((Permission::Reward, "需要活动奖励维护权限"))
        }
        AdminEvents | NewEvent | EditEvent | ExportEvents | ClassPreview | ClassCommit
        | EventPreview | EventCommit | EventQueue | AcceptEvent | RejectEvent => {
            Some((Permission::Calendar, "需要活动日历维护权限"))
        }
        AchievementQueue
        | ReviewOptions
        | ReviewAchievement
        | AcceptAchievement
        | RejectAchievement
        | AdminAchievement
        | AchievementCatalogExport
        | AchievementAction => Some((Permission::Achievement, "需要成就目录管理权限")),
        AdminBond | BondCatalogExport | BondAction => {
            Some((Permission::Bond, "需要羁绊目录管理权限"))
        }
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
        let code = match c.op {
            AdminBond | BondCatalogExport | BondAction => "bond_catalog_forbidden",
            AdminAchievement | AchievementCatalogExport | AchievementAction => {
                "achievement_catalog_forbidden"
            }
            AchievementQueue | ReviewOptions | ReviewAchievement | AcceptAchievement
            | RejectAchievement => "achievement_suggestion_forbidden",
            _ => "forbidden",
        };
        return Err(err(403, code, msg));
    }
    c.query.remove("@editor");
    if c.op == EventSuggestion
        && auth
            .has_permission(&c.actor, Permission::Calendar)
            .await
            .map_err(|_| storage())?
    {
        c.query.insert("@editor".into(), "1".into());
    }
    store.execute(c).await
}
