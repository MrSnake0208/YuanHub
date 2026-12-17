pub use yuanhub_domain::media::*;
use crate::{admin::Permission,help};
use async_trait::async_trait;
use chrono::Utc;
use std::{sync::Arc,fs::File};

pub enum Purpose { Public, Feedback, Help(Option<String>) }
pub struct HelpAudit(pub Option<(String,i64)>);
pub enum Root { Media, Avatar, Xinzhi, Portraits }
#[async_trait]
pub trait Store: Send+Sync {
    async fn save(&self, asset: &Asset, bytes: &[u8], audit: Option<HelpAudit>) -> Result<()>;
    async fn open(&self, root: Root, path: &str) -> Result<File>;
}
pub struct Service {
    pub help: Arc<help::Service>,
    pub store: Arc<dyn Store>,
    pub public_upload: bool,
    pub max: usize,
    pub base: String,
}
pub fn new_asset(actor: &str, name: &str, mime: &str, size: i64, extension: &str, feedback: bool) -> Asset {
    let id = format!("med_{:016x}",rand::random::<u64>());
    let prefix = if image(mime) && !feedback {"/media/"} else {""};
    Asset {path:format!("{prefix}{id}.{extension}"),id,owner:actor.into(),name:name.into(),mime:mime.into(),
        size,created:Utc::now(),deleted:None,kind:Some(if image(mime) {"IMAGE"} else {"FILE"}.into()),
        private:feedback,diagnostic:None,diagnostic_expires:None,backend:None,status:"ready".into(),
        contribution_key:None,contribution_kind:None,contribution_expires:None,feedback,ticket:None}
}
impl Service {
    pub async fn upload(&self, actor: &str, file: Upload<'_>, purpose: Purpose) -> Result<Asset> {
        let audit = match &purpose {
            Purpose::Help(id) => Some(HelpAudit(self.help.image_context(actor,id.as_deref()).await.map_err(Error::Help)?)),
            Purpose::Public if !self.public_upload &&
                !self.help.auth.has_permission(actor,Permission::ChangelogWrite).await.map_err(|_|Error::Storage)? =>
                return Err(Error::Disabled),
            _ => None,
        };
        let (mime,extension) = file.validate(self.max,audit.is_some())?;
        let asset = new_asset(actor,file.name,mime,file.bytes.len() as i64,extension,matches!(purpose,Purpose::Feedback));
        self.store.save(&asset,file.bytes,audit).await?;
        Ok(asset)
    }
}

/// Only for the diagnostic use case. Public multipart files are never decoded.
pub trait DiagnosticImage: Send + Sync {
    fn jpeg(&self, bytes: &[u8], roi: (usize,usize), reencode: bool) -> Result<Vec<u8>>;
}
