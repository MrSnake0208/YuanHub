use chrono::Utc;
use mongodb::{
    ClientSession, Collection, Database, IndexModel,
    bson::{Bson, DateTime, Document, doc},
    error::{Error as MongoError, ErrorKind, WriteFailure},
    options::{IndexOptions, ReturnDocument},
};
use serde_json::{Value, json};
use uuid::Uuid;
use yuanhub_application::catalogs::{Op::*, *};
mod stronghold;
mod battle;
mod star;
mod recruitment;
mod upload;
mod openapi;
mod inventory;
mod operator;
pub use operator::panels::Panels;
pub struct PanelServices {
    pub panels: std::sync::Arc<Panels>,
    pub media: std::sync::Arc<crate::media::Storage>,
    pub directory: std::sync::Arc<crate::report::Directory>,
    pub max_size: usize,
}
pub mod yearreview;
const STRONGHOLD: &str = "stronghold_record";
mod archives;
mod billing;
mod calendar;
mod manage;
mod suggestions;
use journal::*;
const SUB: &str = "activity_calendar_subscriptions";
const PRIVATE: &str = "activity_calendar_private_items";
const ACH: &str = "achievement_archives";
const BOND: &str = "bond_archives";
const EVENTS: &str = "activity_calendar_events";
const REWARDS: &str = "activity_calendar_rewards";
mod codec;
// Keep a second local writer out of the snapshot until its peer has committed.
// Bounded stripes retain no request IDs. A collision only queues unrelated work.
// Ownership, content and revision checks still run against Mongo.
async fn receipt_guard(key: impl std::hash::Hash) -> tokio::sync::MutexGuard<'static, ()> {
    use std::{hash::{BuildHasher, RandomState}, sync::LazyLock};
    use tokio::sync::Mutex;
    static HASH: LazyLock<RandomState> = LazyLock::new(RandomState::new);
    static LOCKS: [Mutex<()>; 1024] = [const { Mutex::const_new(()) }; 1024];
    LOCKS[HASH.hash_one(key) as usize % LOCKS.len()].lock().await
}
mod codes;
mod levels;
use codec::*;
const LEVEL: &str = "level_catalog";
const HISTORY: &str = "level_catalog_revisions";
const PLAN: &str = "hub_ledger_plan";
const PURCHASE: &str = "hub_ledger_purchases";
const PACKAGE: &str = "hub_ledger_packages";
const CAMPAIGN: &str = "hub_ledger_campaigns";
const SETTINGS: &str = "hub_ledger_settings";
const CODE: &str = "redeem_codes";
const RECORD: &str = "redeem_code_records";
pub struct Catalogs {
    panel_index: tokio::sync::OnceCell<()>,
    tokens: openapi::Settings,
    contributions: PanelServices,
    operators: operator::State,
    images: images::ImageLinks,
    items: inventory::Items,
    accounts: std::sync::Arc<yuanhub_application::account::Service>,
    db: Database,
    max: i64,
    public_levels: crate::cache::Cache<Vec<Value>>,
    recruitment_previews:recruitment::Previews,
    sync_actions:std::collections::BTreeSet<String>,
    public_recruitment: crate::cache::Cache<Value>,
    public_ledger: crate::cache::Cache<Value>,
}
fn owner_filter(user: &str, account: &str) -> Document {
    doc! {"userId":user,"accountId":account,"$expr":{"$and":[
       {"$eq":["$userId",{"$literal":user}]},
       {"$eq":["$accountId",{"$literal":account}]}
    ]}}
}
fn mongo(e: MongoError) -> Error {
    let code = match e.kind.as_ref() {
        ErrorKind::Write(WriteFailure::WriteError(w)) => w.code,
        ErrorKind::Command(c) => c.code,
        _ => 0,
    };
    if e.contains_label("UnknownTransactionCommitResult") {
        storage()
    } else if matches!(code, 11000 | 11001 | 12582) {
        err(409, "duplicate", "记录重复")
    } else if e.contains_label("TransientTransactionError") || matches!(code, 112 | 251) {
        err(409, "conflict", "记录正在修改")
    } else {
        storage()
    }
}
impl Catalogs {
    pub async fn new(
        db: Database,
        auto: bool,
        max: i64,
        ttl: i64,
        config: &crate::config::Properties,
        contributions: PanelServices,
        accounts: std::sync::Arc<yuanhub_application::account::Service>,
    ) -> std::result::Result<Self, &'static str> {
        let store = Self {
            panel_index: tokio::sync::OnceCell::new(),
            tokens: openapi::Settings::new(config)?,
            operators: operator::State::new(config, ttl)?,
            contributions,
            images: images::ImageLinks::new(config.get("share.catalog.image-hosts"))
                .map_err(|_| "invalid catalog image defaults")?,
            items: inventory::Items::new(ttl),
            accounts,
            db,
            max,
            public_levels: crate::cache::Cache::new(ttl, 1),
            recruitment_previews:Default::default(),
            sync_actions:yuanhub_application::recruitment::sync::actions(config.get("share.openapi.yuanassist-recruitment-sync-actions"))?,
            public_recruitment: crate::cache::Cache::new(ttl, 2),
            public_ledger: crate::cache::Cache::new(ttl, 1),
        };
        let mut indexes = crate::store::Indexes::default();
        for (table, name, keys, unique, conditional) in [
            ("operator_match_connection","userId",doc!{"userId":1},false,true),
            ("operator_match_connection","token",doc!{"token":1},true,true),
            ("recruitment_archives","idx_recruitment_owner",doc!{"userId":1,"accountId":1},true,true),
            ("recruitment_events","idx_recruitment_event_unique",doc!{"userId":1,"accountId":1,"eventId":1},true,true),
            ("recruitment_events","idx_recruitment_event_page",doc!{"userId":1,"accountId":1,"deletedAt":1,"sortOrder":-1,"eventId":-1},false,true),
            ("recruitment_events","idx_recruitment_pool_page",doc!{"userId":1,"accountId":1,"poolId":1,"deletedAt":1,"sortOrder":-1,"eventId":-1},false,true),
            ("recruitment_events","idx_recruitment_batch_events",doc!{"userId":1,"accountId":1,"batchId":1},false,true),
            ("recruitment_batches","idx_recruitment_batch_unique",doc!{"userId":1,"accountId":1,"batchId":1},true,true),
            ("recruitment_batches","idx_recruitment_batch_page",doc!{"userId":1,"accountId":1,"deletedAt":1,"createdAt":-1,"batchId":-1},false,true),
            ("recruitment_requests","idx_recruitment_request_unique",doc!{"userId":1,"accountId":1,"requestId":1},true,true),
            (STRONGHOLD, "stronghold_record_owner", doc! {"userId":1,"accountId":1}, true, true),
            ("battle_drafts", "battle_draft_slot", doc! {"userId":1,"accountId":1,"slot":1}, true, true),
            ("battle_presets", "battle_preset_slot", doc! {"userId":1,"accountId":1,"slot":1}, true, true),
            ("battle_presets", "battle_preset_name", doc! {"userId":1,"accountId":1,"game":1,"name":1}, true, true),
            (
                "activity_calendar_suggestions",
                "suggestion_request_unique",
                doc! {"submitterId":1,"clientRequestId":1},
                true,
                true,
            ),
            (
                "activity_calendar_suggestions",
                "suggestion_mine",
                doc! {"submitterId":1,"createdAt":-1,"_id":-1},
                false,
                true,
            ),
            (
                "activity_calendar_suggestions",
                "suggestion_mine_status",
                doc! {"submitterId":1,"status":1,"createdAt":-1,"_id":-1},
                false,
                true,
            ),
            (
                "activity_calendar_suggestions",
                "suggestion_queue",
                doc! {"createdAt":1,"_id":1},
                false,
                true,
            ),
            (
                "activity_calendar_suggestions",
                "suggestion_queue_status",
                doc! {"status":1,"createdAt":1,"_id":1},
                false,
                true,
            ),
            (
                "activity_calendar_suggestions",
                "suggestion_queue_game",
                doc! {"original.game":1,"createdAt":1,"_id":1},
                false,
                true,
            ),
            (
                "activity_calendar_suggestions",
                "suggestion_queue_status_game",
                doc! {"status":1,"original.game":1,"createdAt":1,"_id":1},
                false,
                true,
            ),
            (
                "achievement_suggestions",
                "achievement_suggestion_request",
                doc! {"submitterId":1,"clientRequestId":1},
                true,
                true,
            ),
            (
                "achievement_suggestions",
                "achievement_suggestion_mine",
                doc! {"submitterId":1,"createdAt":-1,"_id":-1},
                false,
                true,
            ),
            (
                "achievement_suggestions",
                "achievement_suggestion_mine_status",
                doc! {"submitterId":1,"status":1,"createdAt":-1,"_id":-1},
                false,
                true,
            ),
            (
                "achievement_suggestions",
                "achievement_suggestion_queue",
                doc! {"createdAt":1,"_id":1},
                false,
                true,
            ),
            (
                "achievement_suggestions",
                "achievement_suggestion_queue_status",
                doc! {"status":1,"createdAt":1,"_id":1},
                false,
                true,
            ),
            (
                "achievement_suggestions",
                "achievement_suggestion_queue_game",
                doc! {"original.game":1,"createdAt":1,"_id":1},
                false,
                true,
            ),
            (
                "achievement_suggestions",
                "achievement_suggestion_queue_status_game",
                doc! {"status":1,"original.game":1,"createdAt":1,"_id":1},
                false,
                true,
            ),
            (
                ACH,
                "achievement_owner",
                doc! {"userId":1,"accountId":1},
                true,
                true,
            ),
            (
                BOND,
                "bond_owner",
                doc! {"userId":1,"accountId":1},
                true,
                true,
            ),
            (
                SUB,
                "calendar_subscription_owner_event",
                doc! {"userId":1,"accountId":1,"eventId":1},
                true,
                true,
            ),
            (SUB, "eventId", doc! {"eventId":1}, false, true),
            (
                PRIVATE,
                "calendar_private_owner_date",
                doc! {"userId":1,"accountId":1,"game":1,"date":1,"_id":1},
                false,
                true,
            ),
            (
                PURCHASE,
                "ledger_purchase_owner_batch",
                doc! {"userId":1,"accountId":1,"game":1,"contentId":1,"quotaKey":1},
                true,
                false,
            ),
            (
                CODE,
                "redeem_code_game_code",
                doc! {"game":1,"code":1},
                true,
                false,
            ),
            (
                RECORD,
                "redeem_code_record_owner_code",
                doc! {"userId":1,"accountId":1,"codeId":1},
                true,
                false,
            ),
            (
                PLAN,
                "idx_user_updated",
                doc! {"userId":1,"updatedAt":-1},
                false,
                true,
            ),
            (PLAN, "userId", doc! {"userId":1}, false, true),
            (
                LEVEL,
                "idx_level_catalog_level_key_unique",
                doc! {"levelKey":1},
                true,
                true,
            ),
            (
                LEVEL,
                "idx_level_catalog_game_stage_unique",
                doc! {"game":1,"stageId":1},
                true,
                true,
            ),
            (
                LEVEL,
                "idx_level_catalog_game_level_unique",
                doc! {"game":1,"levelId":1},
                true,
                true,
            ),
            (
                HISTORY,
                "idx_level_catalog_revision_key_time",
                doc! {"levelKey":1,"occurredAt":-1},
                false,
                true,
            ),
        ] {
            if conditional && !auto {
                continue;
            }
            let options = IndexOptions::builder()
                .name(name.to_string())
                .unique(unique)
                .build();
            indexes.add(table, IndexModel::builder().keys(keys).options(options).build());
        }
        indexes.create(&store.db).await.map_err(|_| "catalog index unavailable")?;
        if auto { store.recruit_sync_indexes().await.map_err(|_| "recruitment sync index unavailable")?; }
        store.star_indexes(auto, !config.active("test")).await.map_err(|_| "star indexes unavailable")?;
        if auto { store.operator_indexes().await.map_err(|_| "operator index unavailable")?; }
        if auto { store.inventory_indexes().await.map_err(|_| "inventory index unavailable")?; }
        store
            .seed()
            .await
            .map_err(|_| "ledger initialization failed")?;
        Ok(store)
    }
    fn rows(&self, t: &str) -> Collection<Document> {
        self.db.collection(t)
    }
    async fn list(&self, t: &str, q: Document, sort: Document) -> Result<Vec<Value>> {
        let mut cursor = self.rows(t).find(q).sort(sort).await.map_err(mongo)?;
        let mut out = vec![];
        while cursor.advance().await.map_err(mongo)? {
            out.push(read(cursor.deserialize_current().map_err(|_| storage())?)?)
        }
        Ok(out)
    }
    async fn one(&self, t: &str, q: Document) -> Result<Option<Value>> {
        self.rows(t)
            .find_one(q)
            .await
            .map_err(mongo)?
            .map(read)
            .transpose()
    }
    async fn versioned(
        &self,
        t: &str,
        class: &str,
        v: &Value,
        mut q: Document,
        tx: &mut ClientSession,
    ) -> Result<()> {
        let mut d = write(v, class)?;
        if t == PRIVATE {
            d.insert("endDate", local_midnight(s(&v["end_date"]))?);
        }
        let version = v["version"].as_i64().ok_or_else(storage)?;
        if version == 0 {
            self.rows(t)
                .insert_one(d)
                .session(tx)
                .await
                .map_err(mongo)?;
        } else {
            q.insert("_id", s(&v["id"]));
            q.insert("version", version - 1);
            if self
                .rows(t)
                .replace_one(q, d)
                .session(tx)
                .await
                .map_err(mongo)?
                .matched_count
                != 1
            {
                return Err(err(409, "conflict", "版本冲突"));
            }
        }
        Ok(())
    }
    async fn in_tx(&self, t: &str, q: Document, tx: &mut ClientSession) -> Result<Option<Value>> {
        self.rows(t)
            .find_one(q)
            .session(tx)
            .await
            .map_err(mongo)?
            .map(read)
            .transpose()
    }
    async fn begin(&self) -> Result<ClientSession> {
        let mut tx = self.db.client().start_session().await.map_err(mongo)?;
        tx.start_transaction().await.map_err(mongo)?;
        Ok(tx)
    }
    async fn account(
        &self,
        user: &str,
        id: &str,
        tx: Option<&mut ClientSession>,
    ) -> Result<String> {
        let accounts = self.rows("sub_accounts");
        let find = accounts.find_one(owner_filter(user, id)).projection(doc! {"_id":0,"game":1});
        let a = match tx {
            Some(t) => find.session(t).await,
            None => find.await,
        }
        .map_err(mongo)?
        .ok_or_else(|| err(404, "account_not_found", "Account not found"))?;
        match a.get("game") {
            None | Some(Bson::Null) => Ok("代号鸢".into()),
            Some(Bson::String(g)) => Ok(g.clone()),
            _ => Err(storage()),
        }
    }
    async fn fence(&self, owner: &Document, game: &str, tx: &mut ClientSession) -> Result<()> {
        let mut q = owner.clone();
        q.insert(
            "game",
            if game == "代号鸢" {
                Bson::Document(doc! {"$in":[game,null]})
            } else {
                game.into()
            },
        );
        if self
            .rows("sub_accounts")
            .update_one(q, doc! {"$inc":{"recruitmentFence":1}})
            .session(tx)
            .await
            .map_err(mongo)?
            .matched_count
            != 1
        {
            return Err(err(409, "conflict", "账号正在修改"));
        }
        Ok(())
    }
    async fn save(&self, t: &str, class: &str, v: &Value, version: Option<i64>) -> Result<()> {
        let row = write(v, class)?;
        if let Some(ver) = version {
            if self
                .rows(t)
                .replace_one(doc! {"_id":s(&v["id"]),"version":ver}, row)
                .await
                .map_err(mongo)?
                .matched_count
                != 1
            {
                return Err(err(409, "conflict", "版本冲突"));
            }
        } else {
            self.rows(t).insert_one(row).await.map_err(mongo)?;
        }
        Ok(())
    }
}
#[async_trait::async_trait]
impl Store for Catalogs {
    async fn execute(&self, c: Command) -> Result<Value> {
        match c.op {
            Events | Rewards | EditRewards | CopyRewards | PreviewRewards | SaveRewards
            | Subscriptions | Summary | Subscription | Subscribe | Completion | Progress
            | Collect | PrivateItems | PrivateItem | NewPrivate | EditPrivate | DeletePrivate
            | AdminEvents | NewEvent | EditEvent | ExportEvents | ClassPreview | ClassCommit
            | EventPreview | EventCommit => self.calendar(c).await,
            SuggestEvent
            | MyEvents
            | EventSuggestion
            | EventQueue
            | AcceptEvent
            | RejectEvent
            | MyAchievements
            | SuggestAchievement
            | SuggestOptions
            | AchievementSuggestion
            | AchievementQueue
            | ReviewOptions
            | ReviewAchievement
            | AcceptAchievement
            | RejectAchievement => self.suggestions(c).await,
            BattleRecord | BattleBatch | BondCatalog | BondArchive | BondRecord | BondBatch
            | BondExport | BondPreview | BondConfirm | AchievementCatalog | AchievementArchive
            | AchievementRecord | AchievementBatch | AchievementExport | AchievementPreview
            | AchievementConfirm => self.archives(c).await,
            AdminBond
            | BondCatalogExport
            | BondAction
            | AdminAchievement
            | AchievementCatalogExport
            | AchievementAction => self.manage(c).await,
            Levels | Level | AdminLevels | CreateLevel | UpdateLevel | Archive | Restore
            | History | PreviewImport | CommitImport | Export => self.levels(c).await,
            Codes | AdminCodes | CreateCode | UpdateCode | Enable | PreviewCodes | BatchCodes => {
                self.codes(c).await
            }
            Mark | Unmark => self
                .mark(c)
                .await
                .map_err(|e| if e.0 == 409 { redeem::conflict() } else { e }),
            Plans | Plan | CreatePlan | UpdatePlan | DeletePlan => self.plans(c).await,
            Purchases | SetQuantity => self.purchases(c).await.map_err(|e| {
                if e.0 == 409 && e.1["code"] != "quota" {
                    err(409, "conflict", "账号或已购记录正在修改，请重试")
                } else {
                    e
                }
            }),
            Catalog => self.public_ledger.get("", self.catalog(c)).await,
            AdminCatalog | CreatePackage | UpdatePackage | CreateCampaign | PreviewCampaign
            | UpdateCampaign | Settings => self.catalog(c).await,
        }
    }
}
#[async_trait::async_trait]
impl OwnedRecords for crate::account::Hub {
    type Transaction = ClientSession;
    async fn delete_owned(
        &self,
        step: CascadeStep,
        user: &str,
        account: &str,
        tx: &mut ClientSession,
    ) -> yuanhub_application::account::Result<()> {
        let tables: &[&str] = match step {
            CascadeStep::Mailbox => inventory::MAIL_OWNED,
            CascadeStep::Inventory => inventory::OWNED,
            CascadeStep::OperatorCurrent => &[operator::CURRENT],
            CascadeStep::OperatorRecords => &[operator::RECORDS],
            CascadeStep::OperatorCorrections => &[operator::CORRECTIONS],
            CascadeStep::OperatorImports => &[operator::IMPORTS],
            CascadeStep::OperatorReviews => &[operator::REVIEWS],
            CascadeStep::OperatorAnnotations => &[operator::ANNOTATIONS],
            CascadeStep::OperatorGrowthTargets => &[operator::TARGETS],
            CascadeStep::OperatorHeartTargets => &[operator::HEARTS],
            CascadeStep::OperatorUpgrades => &[operator::UPGRADES],
            CascadeStep::OperatorResets => &[operator::RESETS],
            CascadeStep::OperatorTrainingWorkspace => &[operator::planning::WORKSPACE],
            CascadeStep::OperatorReserveWorkspace => &[operator::planning::RESERVE],
            CascadeStep::OperatorTrainingReceipts => &[operator::planning::RECEIPTS],
            CascadeStep::OperatorStaminaSchedule => &[operator::planning::SCHEDULE],
            CascadeStep::OperatorDailyTasks => &[operator::planning::TASKS],
            CascadeStep::OperatorPlannerImports => &[operator::planning::MIGRATIONS],
            CascadeStep::OperatorMilestones => &[operator::MILESTONES],
            CascadeStep::OperatorRelationships => &[operator::RELATIONSHIPS],
            CascadeStep::OperatorOrganization => &[operator::ORGANIZATION],
            CascadeStep::StarReceipts => &[star::COMPLETION, star::SYNCS, star::PENDING],
            CascadeStep::StarWorkspace => &[star::WEAR, star::STATE, star::POINTS],
            CascadeStep::Recruitment => &["recruitment_archives","recruitment_events","recruitment_batches","recruitment_requests"],
            CascadeStep::RecruitmentSync => return crate::account::clear_recruitment_sync(
                &self.db, tx, owner_filter(user, account)).await,
            CascadeStep::InventoryRevision => &[inventory::REV],
            CascadeStep::Stronghold => &[STRONGHOLD],
            CascadeStep::Ledger => &[PLAN, PURCHASE],
            CascadeStep::Redeem => &[RECORD],
            CascadeStep::Calendar => &[SUB, PRIVATE],
            CascadeStep::Achievement => &[ACH],
            CascadeStep::Bond => &[BOND],
            CascadeStep::Connections => &["open_api_token"],
        };
        for t in tables {
            self.rows(t)
                .delete_many(owner_filter(user, account))
                .session(&mut *tx)
                .await
                .map_err(crate::account::write)?;
            clear_previews(t, user, account);
        }
        Ok(())
    }
}
