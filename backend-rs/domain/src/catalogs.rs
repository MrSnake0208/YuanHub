use serde_json::{Value, json};
pub mod images;
pub mod journal;
pub mod ledger;
pub mod level;
pub mod plan;
pub mod redeem;
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Op {
    Levels,
    Level,
    AdminLevels,
    CreateLevel,
    UpdateLevel,
    Archive,
    Restore,
    History,
    PreviewImport,
    CommitImport,
    Export,
    Catalog,
    AdminCatalog,
    CreatePackage,
    UpdatePackage,
    CreateCampaign,
    PreviewCampaign,
    UpdateCampaign,
    Settings,
    Plans,
    CreatePlan,
    Plan,
    UpdatePlan,
    DeletePlan,
    Purchases,
    SetQuantity,
    Codes,
    Mark,
    Unmark,
    AdminCodes,
    CreateCode,
    PreviewCodes,
    BatchCodes,
    UpdateCode,
    Enable,
    Events,
    Rewards,
    EditRewards,
    CopyRewards,
    PreviewRewards,
    SaveRewards,
    Subscriptions,
    Summary,
    Subscription,
    Subscribe,
    Completion,
    Progress,
    Collect,
    PrivateItems,
    PrivateItem,
    NewPrivate,
    EditPrivate,
    DeletePrivate,
    SuggestEvent,
    MyEvents,
    EventSuggestion,
    AdminEvents,
    NewEvent,
    EditEvent,
    ExportEvents,
    ClassPreview,
    ClassCommit,
    EventPreview,
    EventCommit,
    EventQueue,
    AcceptEvent,
    RejectEvent,
    MyAchievements,
    SuggestAchievement,
    SuggestOptions,
    AchievementSuggestion,
    AchievementQueue,
    ReviewOptions,
    ReviewAchievement,
    AcceptAchievement,
    RejectAchievement,
    BattleRecord,
    BattleBatch,
    BondCatalog,
    BondArchive,
    BondRecord,
    BondBatch,
    BondExport,
    BondPreview,
    BondConfirm,
    AdminBond,
    BondCatalogExport,
    BondAction,
    AchievementCatalog,
    AchievementArchive,
    AchievementRecord,
    AchievementBatch,
    AchievementExport,
    AchievementPreview,
    AchievementConfirm,
    AdminAchievement,
    AchievementCatalogExport,
    AchievementAction,
}
#[derive(Debug)]
pub struct Error(pub u16, pub Value);
pub type Result<T> = std::result::Result<T, Error>;
pub fn err(status: u16, code: &str, msg: impl AsRef<str>) -> Error {
    Error(status, json!({"code":code,"message":msg.as_ref()}))
}
pub fn invalid(msg: impl AsRef<str>) -> Error {
    err(422, "schema_validation_failed", msg)
}
pub fn storage() -> Error {
    err(503, "service_unavailable", "服务暂时不可用，请稍后重试")
}
pub fn fields(v: &Value, keys: &str) -> Value {
    Value::Object(
        keys.split_whitespace()
            .map(|k| (k.into(), v[k].clone()))
            .collect(),
    )
}
pub fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
pub fn len(v: &str) -> usize {
    v.encode_utf16().count()
}
pub fn instant(v: &Value) -> Result<chrono::DateTime<chrono::Utc>> {
    s(v).parse().map_err(|_| invalid("日期格式不正确"))
}
pub fn timestamp() -> Value {
    json!(chrono::Utc::now())
}
