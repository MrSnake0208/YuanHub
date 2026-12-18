use super::{Catalogs, mongo, owner_filter, read, write};
use mongodb::{
    ClientSession as Tx, IndexModel,
    bson::{Bson, DateTime, Document, doc},
    options::{IndexOptions, ReturnDocument},
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
use tokio::sync::{Mutex, OnceCell};
use uuid::Uuid;
use yuanhub_application::operator::{Op::*, *};
mod contribution;
mod directory;
mod files;
mod growth;
pub mod panels;
pub(super) mod planning;
mod targets;
pub(super) const HEARTS: &str = "operator_heart_target";
pub(super) const UPGRADES: &str = "operator_upgrade_transaction";
pub(super) const RESETS: &str = "operator_reset_transactions";
mod history;
#[path = "operator/exchange.rs"]
mod imports;
mod profiles;
mod records;
mod scan;
mod subjective;
pub(super) const RECORDS: &str = "operator_records";
pub(super) const IMPORTS: &str = "operator_v3_import_records";
pub(super) const REVIEWS: &str = "operator_scan_reviews";
pub(super) const TARGETS: &str = "operator_growth_target";
const CATALOG: &str = "operator_catalog";
pub(super) const CURRENT: &str = "operator_current";
pub(super) const CORRECTIONS: &str = "operator_correction_records";
pub(super) const ANNOTATIONS: &str = "operator_annotation";
pub(super) const MILESTONES: &str = "operator_milestones";
pub(super) const RELATIONSHIPS: &str = "operator_relationships";
pub(super) const ORGANIZATION: &str = "operator_organization";
fn discard<T>(_: T) -> Error {
    storage()
}
pub(super) struct State {
    exporters: HashSet<String>,
    model: Mutex<Option<(String, Arc<inference::Model>)>>,
    previews: growth::Previews,
    files: files::Files,
    seeded: OnceCell<()>,
    last_version: std::sync::RwLock<Option<String>>,
    edits: Mutex<()>,
    public: crate::cache::Cache<Arc<Value>>,
    rules: Value,
}
impl State {
    pub(super) fn new(
        config: &crate::config::Properties,
        ttl: i64,
    ) -> std::result::Result<Self, &'static str> {
        let rules = serde_json::from_str(include_str!(
            "../../../../backend/src/main/resources/operator/relationships.json"
        ))
        .map_err(|_| "invalid relationship rules")?;
        profile::validate_rules(&rules).map_err(|_| "invalid relationship rules")?;
        Ok(Self {
            exporters: config.get("share.growth.export-users").split(',').map(str::trim)
                .filter(|s| !s.is_empty()).map(str::to_owned).collect(),
            model: Mutex::new(None),
            previews: Default::default(),
            files: files::Files::new(config)?,
            seeded: OnceCell::new(),
            last_version: Default::default(),
            edits: Mutex::new(()),
            public: crate::cache::Cache::new(ttl, 1),
            rules,
        })
    }
}
impl Catalogs {
    pub(super) fn operators_ready(&self) -> bool {
        self.operators.seeded.initialized()
    }
    pub(super) async fn operator_indexes(&self) -> Result<()> {
        for (table, name, keys, unique) in [
            (
                contribution::SUBMISSIONS,
                "owner_created",
                doc! {"ownerUserId":1,"createdAt":-1,"_id":-1},
                false,
            ),
            (
                contribution::SUBMISSIONS,
                "status_created",
                doc! {"status":1,"createdAt":-1,"_id":-1},
                false,
            ),
            (
                planning::WORKSPACE,
                "training_workspace_owner",
                doc! {"userId":1,"accountId":1},
                true,
            ),
            (
                planning::RESERVE,
                "reserve_workspace_owner",
                doc! {"userId":1,"accountId":1},
                true,
            ),
            (
                planning::RECEIPTS,
                "training_receipt_owner",
                doc! {"userId":1,"accountId":1},
                false,
            ),
            (
                planning::SCHEDULE,
                "stamina_schedule_owner",
                doc! {"userId":1,"accountId":1,"planId":1},
                true,
            ),
            (
                planning::TASKS,
                "operator_daily_tasks_owner",
                doc! {"userId":1,"accountId":1,"planId":1,"date":1},
                true,
            ),
            (
                planning::MIGRATIONS,
                "planner_import_owner",
                doc! {"userId":1,"accountId":1,"migrationId":1},
                true,
            ),
            (
                RECORDS,
                "idx_op_user_account_record_unique",
                doc! {"userId":1,"accountId":1,"recordId":1},
                true,
            ),
            (
                RECORDS,
                "idx_op_user_account_effective",
                doc! {"userId":1,"accountId":1,"effectiveAt":1},
                false,
            ),
            (
                RECORDS,
                "idx_op_user_account_game_effective",
                doc! {"userId":1,"accountId":1,"game":1,"effectiveAt":1},
                false,
            ),
            (
                RECORDS,
                "idx_op_record_page",
                doc! {"userId":1,"accountId":1,"effectiveAt":-1,"recordId":-1},
                false,
            ),
            (
                RECORDS,
                "idx_op_game_record_page",
                doc! {"userId":1,"accountId":1,"game":1,"effectiveAt":-1,"recordId":-1},
                false,
            ),
            (
                IMPORTS,
                "idx_op_v3_import_user_account_record_unique",
                doc! {"userId":1,"accountId":1,"recordId":1},
                true,
            ),
            (
                REVIEWS,
                "idx_operator_scan_review_unique",
                doc! {"userId":1,"accountId":1,"recordId":1,"operatorId":1},
                true,
            ),
            (
                TARGETS,
                "idx_operator_growth_target_owner_unique",
                doc! {"userId":1,"accountId":1,"operatorId":1},
                true,
            ),
            (
                HEARTS,
                "idx_operator_heart_target_owner_unique",
                doc! {"userId":1,"accountId":1,"operatorId":1},
                true,
            ),
            (HEARTS, "userId", doc! {"userId":1}, false),
            (
                UPGRADES,
                "idx_operator_upgrade_idempotency_unique",
                doc! {"userId":1,"accountId":1,"idempotencyKey":1},
                true,
            ),
            (UPGRADES, "userId", doc! {"userId":1}, false),
            (
                RESETS,
                "operator_reset_retry",
                doc! {"userId":1,"accountId":1,"idempotencyKey":1},
                true,
            ),
            (
                RESETS,
                "operator_reset_history",
                doc! {"userId":1,"accountId":1,"game":1,"operatorId":1,"_id":-1},
                false,
            ),
            (RECORDS, "userId", doc! {"userId":1}, false),
            (IMPORTS, "userId", doc! {"userId":1}, false),
            (TARGETS, "userId", doc! {"userId":1}, false),
            (
                CATALOG,
                "idx_op_catalog_id_unique",
                doc! {"operatorId":1},
                true,
            ),
            (
                CURRENT,
                "idx_op_user_account_game",
                doc! {"userId":1,"accountId":1,"game":1},
                true,
            ),
            (
                CORRECTIONS,
                "idx_op_correction_user_account_game_created",
                doc! {"userId":1,"accountId":1,"game":1,"createdAt":1},
                false,
            ),
            (
                ANNOTATIONS,
                "idx_operator_annotation_owner_unique",
                doc! {"userId":1,"accountId":1,"operatorId":1},
                true,
            ),
            (
                ORGANIZATION,
                "operator_organization_owner",
                doc! {"userId":1,"accountId":1},
                true,
            ),
            (CURRENT, "userId", doc! {"userId":1}, false),
            (CORRECTIONS, "userId", doc! {"userId":1}, false),
            (ANNOTATIONS, "userId", doc! {"userId":1}, false),
        ] {
            self.rows(table)
                .create_index(
                    IndexModel::builder()
                        .keys(keys)
                        .options(
                            IndexOptions::builder()
                                .name(name.to_owned())
                                .unique(unique)
                                .build(),
                        )
                        .build(),
                )
                .await
                .map_err(mongo)?;
        }
        Ok(())
    }
    async fn operator_event(&self, c: &Command, kind: &str, mut payload: Value) {
        payload["account_id"] = json!(c.account);
        self.accounts
            .publish(
                &c.user,
                &c.account,
                kind,
                &Uuid::new_v4().to_string(),
                payload,
            )
            .await;
    }
}
#[async_trait::async_trait]
impl Store for Catalogs {
    fn can_export_growth(&self, user: &str) -> bool {
        self.operators.exporters.contains(user)
    }
    async fn audit_growth(&self, user: &str, action: &str, target: &str) -> Result<()> {
        let mut log = crate::admin::audit(user, action, target, doc! {}, doc! {}, chrono::Utc::now());
        log.remove("before");
        log.remove("after");
        self.rows(crate::admin::LOGS).insert_one(log).await.map_err(mongo)?;
        Ok(())
    }
    async fn growth_entry(&self, id: &str) -> Result<Value> {
        self.ensure_operators().await?;
        Ok(self.one(CATALOG, doc! {"operatorId":id}).await?.unwrap_or_default())
    }
    async fn active_growth(&self, expected: Option<&str>) -> Result<(String, Arc<inference::Model>)> {
        use inference::unavailable;
        let state = self.rows("operator_growth_model_states").find_one(doc! {"_id":"active"})
            .await.map_err(mongo)?.ok_or_else(unavailable)?;
        let version = state.get_str("version").map_err(|_| unavailable())?;
        if expected.is_some_and(|v| v != version) {
            return Err(err(409, "growth_changed", "模型已切换，请重新载入"));
        }
        let mut cache = self.operators.model.lock().await;
        if let Some(hit) = cache.as_ref().filter(|(v, _)| v == version) {
            return Ok(hit.clone());
        }
        let row = self.rows("operator_growth_models").find_one(doc! {"_id":version})
            .await.map_err(mongo)?.ok_or_else(unavailable)?;
        let payload = row.get_str("payload").map_err(|_| unavailable())?;
        if row.get_str("sha256").ok() != Some(files::digest(payload.as_bytes()).as_str()) {
            return Err(unavailable());
        }
        // Parser diagnostics may contain private data.
        let model = serde_json::from_str(payload).map_err(|_| unavailable())?;
        let loaded = (version.to_owned(), Arc::new(model));
        *cache = Some(loaded.clone());
        Ok(loaded)
    }
    async fn panel(&self, user: &str, r: panel::Request) -> Result<Value> {
        self.panel_request(user, r).await
    }
    async fn contribute(&self, c: Contribution) -> Result<Value> {
        self.contribution_request(c).await
    }
    async fn training(&self, c: Training) -> Result<Value> {
        self.training_request(&c).await
    }
    async fn execute(&self, c: Command) -> Result<Value> {
        match c.op {
            Public => Ok(self.public_operators().await?.as_ref().clone()),
            Admin | Create | Update | Delete | Image(_) => self.manage_operators(&c).await,
            Current | Patch | Orphan => self.operator_records(&c).await,
            Records => self.record_page(&c).await,
            DeleteRecord => self.delete_record(&c).await,
            Reviews | CloseReview => self.reviews(&c).await,
            Import | ImportPreview => self.import_operators(&c).await,
            Export => self.export_operators(&c).await,
            GrowthTargets | PutGrowth | DeleteGrowth | HeartTargets | PutHeart | DeleteHeart => {
                self.targets(&c).await
            }
            op if op.growth_body() || op.reset() => self.growth_command(&c).await,
            Preview => Err(storage()),
            _ => self.operator_profiles(&c).await,
        }
    }
    async fn preview(&self, file: Vec<u8>) -> Result<Vec<u8>> {
        self.operators.files.preview(file).await
    }
}
#[async_trait::async_trait]
impl LinkedWrites for Catalogs {
    type Tx = Tx;
    async fn first_recruitment(
        &self,
        user: &str,
        account: &str,
        game: &str,
        id: &str,
        tx: &mut Tx,
    ) -> Result<Value> {
        self.recruitment_projection(owner_filter(user, account), game, id, tx)
            .await
    }
    async fn prune_star(&self, user: &str, account: &str, tx: &mut Tx) -> Result<()> {
        self.prune_star_in_session(user, account, tx).await
    }
    async fn upgrade(&self, c: &Command, tx: &mut Tx) -> Result<GrowthResult> {
        self.upgrade_in_session(c, tx).await
    }
    async fn reset(&self, c: &Command, tx: &mut Tx) -> Result<GrowthResult> {
        self.reset_in_session(c, tx).await
    }
    async fn battle_panel(&self, _: &Command, _: &mut Tx) -> Result<Value> {
        Err(yuanhub_application::battle::panel::unavailable())
    }
}
