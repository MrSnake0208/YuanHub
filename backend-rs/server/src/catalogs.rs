use chrono::Utc;
use mongodb::{
    ClientSession, Collection, Database,
    bson::{Bson, DateTime, Document, doc},
    error::{Error as MongoError, ErrorKind, WriteFailure},
    options::ReturnDocument,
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
// Anonymous accepted facts have no submission detail or original images.
pub(crate) fn attributed_submission(id: &str) -> Document {
    doc! {"_id":crate::auth::user_id(id), "ownerUserId":{"$ne":""},
        "$expr":{"$eq":[{"$type":"$ownerUserId"},"string"]}}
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
        crate::indexes::grouped("catalogs", auto).map_err(|_| "invalid catalog indexes")?
            .create(&store.db).await.map_err(|_| "catalog index unavailable")?;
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
        if matches!(step, CascadeStep::RecruitmentSync) {
            return crate::account::clear_recruitment_sync(&self.db, tx, owner_filter(user, account)).await;
        }
        let tables = cascade_tables(step);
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

pub(crate) fn cascade_tables(step: CascadeStep) -> &'static [&'static str] {
    match step {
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
        CascadeStep::RecruitmentSync => &[],
        CascadeStep::InventoryRevision => &[inventory::REV],
        CascadeStep::Stronghold => &[STRONGHOLD],
        CascadeStep::Ledger => &[PLAN, PURCHASE],
        CascadeStep::Redeem => &[RECORD],
        CascadeStep::Calendar => &[SUB, PRIVATE],
        CascadeStep::Achievement => &[ACH],
        CascadeStep::Bond => &[BOND],
        CascadeStep::Connections => &["open_api_token"],
    }
}
