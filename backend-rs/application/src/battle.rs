use chrono::{DateTime, Utc};
use serde_json::{Value, json};
pub use yuanhub_domain::battle::{Content, Kind, panel};
use yuanhub_domain::{
    account::instant,
    inventory::{Error, Result, err, storage},
};

#[derive(Clone, Copy)]
pub struct Scope<'a> {
    pub user: &'a str,
    pub account: &'a str,
    pub kind: Kind,
}
pub struct Record {
    pub id: String,
    pub slot: i32,
    pub content: Content,
    pub revision: i64,
    pub updated: DateTime<Utc>,
}
impl Record {
    fn response(self, kind: Kind, detail: bool) -> Result<Value> {
        let (key, data) = match kind {
            Kind::Draft | Kind::Panel => ("title", "draft"),
            Kind::Preset => ("name", "members"),
        };
        let mut out = json!({"id":self.id,(key):self.content.name,"game":self.content.game,"revision":self.revision,"updated_at":instant(self.updated)});
        if detail || kind == Kind::Preset {
            out[data] = serde_json::from_str(&self.content.payload).map_err(|_| storage())?;
        }
        Ok(out)
    }
}
pub fn name_conflict() -> Error {
    err(409, "battle_preset_name_conflict", "已存在同名练度方案")
}
#[async_trait::async_trait]
pub trait Store: Send + Sync {
    async fn game(&self, s: Scope<'_>) -> Result<String>;
    async fn list(&self, s: Scope<'_>) -> Result<Vec<Record>>;
    async fn find(&self, s: Scope<'_>, id: &str) -> Result<Option<Record>>;
    async fn ensure_panel_index(&self) -> Result<()>;
    async fn insert(&self, s: Scope<'_>, record: &Record) -> Result<bool>;
    async fn replace(
        &self,
        s: Scope<'_>,
        id: &str,
        revision: i64,
        content: Content,
    ) -> Result<Option<Record>>;
    async fn delete(&self, s: Scope<'_>, id: &str) -> Result<bool>;
}

pub enum Action {
    List,
    Get(String),
    Create(Value),
    Update(String, Value),
    Delete(String),
}
pub async fn execute(store: &dyn Store, s: Scope<'_>, action: Action) -> Result<Value> {
    use Kind::*;
    let kind = s.kind;
    let game = store.game(s).await?;
    let missing = || match kind {
        Draft | Panel => err(404, "battle_draft_not_found", "云草稿不存在或已被删除"),
        Preset => err(404, "battle_preset_not_found", "练度方案不存在或已被删除"),
    };
    match action {
        Action::List => {
            let items = store
                .list(s)
                .await?
                .into_iter()
                .map(|r| r.response(kind, false))
                .collect::<Result<Vec<_>>>()?;
            let key = match kind {
                Draft | Panel => "drafts",
                Preset => "presets",
            };
            Ok(json!({"limit":kind.limit(),(key):items}))
        }
        Action::Get(id) => store
            .find(s, &id)
            .await?
            .ok_or_else(missing)?
            .response(kind, true),
        Action::Delete(id) => {
            if !store.delete(s, &id).await? {
                return Err(missing());
            }
            Ok(json!({"deleted":true}))
        }
        Action::Create(body) => {
            let content = kind.validate(&body, &game)?;
            let now = Utc::now();
            let updated = match kind {
                Draft | Panel => now,
                Preset => {
                    DateTime::from_timestamp_millis(now.timestamp_millis()).ok_or_else(storage)?
                }
            };
            if kind == Panel {
                store.ensure_panel_index().await?;
            }
            let existing = store.list(s).await?;
            if kind == Preset
                && existing
                    .iter()
                    .any(|r| r.content.game == game && r.content.name == content.name)
            {
                return Err(name_conflict());
            }
            let mut record = Record {
                id: uuid::Uuid::new_v4().to_string(),
                slot: 0,
                content,
                revision: 1,
                updated,
            };
            for slot in 0..kind.limit() {
                if existing.iter().any(|r| r.slot == slot) {
                    continue;
                }
                record.slot = slot;
                if store.insert(s, &record).await? {
                    return record.response(kind, true);
                }
                if kind != Preset {
                    record.id = uuid::Uuid::new_v4().to_string();
                }
            }
            Err(match kind {
                Draft | Panel => err(
                    409,
                    "battle_draft_limit",
                    "每个账号最多保存 100 份云草稿，请先删除不需要的草稿",
                ),
                Preset => err(
                    409,
                    "battle_preset_limit",
                    "每个账号最多保存 50 个练度方案，请先删除不需要的方案",
                ),
            })
        }
        Action::Update(id, body) => {
            let revision = kind.revision(&body)?;
            let game = match kind {
                Draft | Panel => game,
                Preset => store.find(s, &id).await?.ok_or_else(missing)?.content.game,
            };
            let content = kind.validate(&body, &game)?;
            if let Some(r) = store.replace(s, &id, revision, content).await? {
                return r.response(kind, true);
            }
            if store.find(s, &id).await?.is_none() {
                return Err(missing());
            }
            Err(match kind {
                Draft | Panel => err(
                    409,
                    "battle_draft_revision_conflict",
                    "云草稿已在其他设备更新，请载入最新版本后再编辑",
                ),
                Preset => err(
                    409,
                    "battle_preset_revision_conflict",
                    "方案已在其他设备更新，请查看最新版本后重试",
                ),
            })
        }
    }
}
