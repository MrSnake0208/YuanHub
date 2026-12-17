pub use yuanhub_domain::preferences::*;
use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};

pub struct Owner<'a> {
    pub user: &'a str,
    pub layout: &'a str,
    pub kind: Kind,
}

impl Owner<'_> {
    pub fn id(&self) -> String { format!("{}:{}", URL_SAFE_NO_PAD.encode(self.user), self.layout) }
}

#[derive(Default)]
pub struct Record {
    pub hidden: Vec<String>,
    pub version: i64,
    pub schema: i32,
    pub updated: Option<DateTime<Utc>>,
    pub shown: Vec<String>,
    pub columns: Vec<Vec<String>>,
}

pub enum Error { Invalid(&'static str), Conflict(&'static str), Storage }

#[async_trait]
pub trait Store: Send + Sync {
    async fn find(&self, owner: &Owner<'_>) -> Result<Option<Record>, Error>;
    async fn replace(&self, owner: &Owner<'_>, change: Change) -> Result<Option<Record>, Error>;
}

pub async fn preferences(store: &dyn Store, owner: Owner<'_>, body: Option<Value>) -> Result<Value, Error> {
    mode(owner.layout).map_err(Error::Invalid)?;
    let nav = owner.kind == Kind::Nav;
    let row = match body {
        None => store.find(&owner).await?.unwrap_or(Record { schema: 1, ..Record::default() }),
        Some(v) => store.replace(&owner, validate(owner.kind, owner.layout, &v).map_err(Error::Invalid)?).await?
            .ok_or(Error::Conflict(if nav { "这套导航设置已更新，请读取最新设置后重试" }
                else { "该端设置已在另一设备更新，请读取最新设置后核对并重试" }))?,
    };
    let mut out = json!({"layout_mode":owner.layout});
    out[if nav {"hidden_items"} else {"hidden_modules"}] = json!(row.hidden);
    out["schema_version"] = json!(row.schema);
    out["version"] = json!(row.version);
    out["updated_at"] = json!(row.updated);
    if !nav {
        out["shown_modules"] = json!(row.shown);
        out["module_columns"] = json!(row.columns);
    }
    Ok(out)
}
