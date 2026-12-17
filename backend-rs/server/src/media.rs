pub(crate) mod rows;
mod cos;
#[cfg(test)]
pub(crate) use cos::parity_cos;
mod contribution;
mod diagnostic;
mod feedback;
mod retention;
use crate::{admin::{MongoAdmin,LOGS,audit},config::Properties,auth::user_id};
use async_trait::async_trait;
use chrono::Utc;
use mongodb::{ClientSession,IndexModel,bson::doc,options::IndexOptions};
use rustix::fs::{Mode,OFlags,open,openat};
use std::{fs::File,path::{Path,PathBuf},sync::Arc};
use tokio::{fs,io::AsyncWriteExt};
use yuanhub_application::media::*;

const MEDIA: &str = "hub_media";
fn storage<E>(_: E) -> Error { Error::Storage }
fn io<E>(_: E) -> Error { status(500,"文件写入失败") }

pub(crate) async fn images(admin: &MongoAdmin,tx: &mut ClientSession,ids: Vec<String>) -> Result<Images> {
    let mut images = Images::default();
    if ids.is_empty() { return Ok(images); }
    let keys = ids.iter().map(|id|user_id(id)).collect::<Vec<_>>();
    let mut cursor = admin.collection(MEDIA).find(doc!{"_id":{"$in":keys}}).session(&mut *tx).await.map_err(storage)?;
    while let Some(row) = cursor.next(&mut *tx).await {
        let a = rows::asset(row.map_err(storage)?)?;
        images.0.insert(a.id.clone(),a);
    }
    Ok(images)
}

pub struct Config {
    public: PathBuf, private: PathBuf, avatar: PathBuf, xinzhi: PathBuf, portraits: PathBuf,
    cos: Option<cos::Cos>,
}
pub(crate) fn resolve(raw: &str) -> std::result::Result<PathBuf,&'static str> {
    if raw.trim().is_empty() { return Err("missing media root"); }
    let path = std::path::absolute(raw).map_err(|_|"invalid media root")?;
    for parent in path.ancestors() {
        match parent.symlink_metadata() {
            Ok(_) => {
                let canonical = parent.canonicalize().map_err(|_|"invalid media root")?;
                let suffix = path.strip_prefix(parent).map_err(|_|"invalid media root")?;
                if suffix.components().any(|c|!matches!(c,std::path::Component::Normal(_))) { break; }
                return Ok(if suffix.as_os_str().is_empty() { canonical } else { canonical.join(suffix) });
            }
            Err(e) if e.kind()==std::io::ErrorKind::NotFound => continue,
            _ => break,
        }
    }
    Err("invalid media root")
}
impl Config {
    pub fn load(p: &Properties) -> std::result::Result<Self,&'static str> {
        let public = resolve(p.get("share.media.dir"))?;
        let private = resolve(p.get("share.media.private-dir"))?;
        let avatar = resolve(p.get("share.avatar.dir"))?;
        let xinzhi = resolve(p.get("share.xinzhi.dir"))?;
        let portraits = resolve(p.get("share.portrait.dir"))?;
        for root in [&public,&avatar,&xinzhi,&portraits] {
            if private.starts_with(root) || root.starts_with(&private) { return Err("unsafe media roots"); }
        }
        Ok(Self {public,private,avatar,xinzhi,portraits,cos:cos::Cos::load(p)?})
    }
}
pub struct Storage { db: mongodb::Database, config: Config }
impl Storage {
    fn collection(&self,name: &str) -> mongodb::Collection<mongodb::bson::Document> { self.db.collection(name) }
    pub async fn new(admin: Arc<MongoAdmin>,config: Config,auto: bool) -> std::result::Result<Self,&'static str> {
        if auto {
            let mut indexes = vec![IndexModel::builder().keys(doc!{"ownerUserId":1,"createdAt":-1})
                .options(IndexOptions::builder().name("idx_owner_created".to_string()).build()).build()];
            for key in ["deletedAt","diagnosticEventId","diagnosticExpiresAt","contributionExpiresAt","feedbackTicketId"] {
                indexes.push(crate::store::ascending(key));
            }
            admin.collection(MEDIA).create_indexes(indexes).await.map_err(|_|"cannot initialize media indexes")?;
        }
        Ok(Self {db:admin.db.clone(),config})
    }
    async fn record(&self,a: &Asset,context: Option<HelpAudit>) -> Result<Commit> {
        let collection = self.collection(MEDIA);
        let Some(HelpAudit(article)) = context else {
            collection.insert_one(rows::row(a)).await.map_err(storage)?;
            return Ok(Commit::Saved);
        };
        let mut snapshot = doc!{"helpMediaId":&a.id};
        if let Some((id,version)) = article {
            snapshot.insert("helpArticleId",id);
            snapshot.insert("helpVersion",version);
        }
        let mut log = audit(&a.owner,"HELP_IMAGE_UPLOADED",&a.id,doc!{},snapshot,Utc::now());
        log.remove("before");
        let mut tx = self.db.client().start_session().await.map_err(storage)?;
        tx.start_transaction().await.map_err(storage)?;
        let result = async {
            collection.insert_one(rows::row(a)).session(&mut tx).await?;
            self.collection(LOGS).insert_one(log).session(&mut tx).await
        }.await;
        if result.is_err() {
            let _ = tx.abort_transaction().await;
            return Err(Error::Storage);
        }
        match tx.commit_transaction().await {
            Ok(()) => Ok(Commit::Saved),
            Err(e) if e.contains_label("UnknownTransactionCommitResult") => Ok(Commit::Unknown),
            Err(_) => Err(Error::Storage),
        }
    }
    async fn local(&self,a: &Asset,bytes: &[u8]) -> Result<PathBuf> {
        let (root,name) = if a.public_image() {
            (&self.config.public,a.path.strip_prefix("/media/").ok_or_else(missing)?)
        } else { (&self.config.private,a.path.as_str()) };
        if !generated(&a.id) || !leaf(name) || a.backend.is_some() || bytes.len() as i64!=a.size { return Err(Error::Storage); }
        fs::create_dir_all(root).await.map_err(|_|status(500,"无法创建存储目录"))?;
        if fs::canonicalize(root).await.map_err(io)?!=*root { return Err(Error::Storage); }
        let target = root.join(name);
        let prefix = name.split('.').next().ok_or(Error::Storage)?;
        let temp = root.join(format!("{prefix}-{}.upload",uuid::Uuid::new_v4()));
        let mut file = fs::OpenOptions::new().create_new(true).write(true).mode(0o600).open(&temp).await
            .map_err(|_|status(500,"无法创建临时文件"))?;
        let result = async {
            file.write_all(bytes).await.map_err(io)?;
            file.flush().await.map_err(io)?;
            if file.metadata().await.map_err(io)?.len()!=bytes.len() as u64 { return Err(Error::Storage); }
            // Atomic publication without replacing an existing target on an ID collision.
            fs::hard_link(&temp,&target).await.map_err(io)?;
            Ok(target)
        }.await;
        let _ = fs::remove_file(temp).await;
        result
    }
}
enum Commit { Saved, Unknown }
fn leaf(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('.') && !s.contains(['/','\\','\0']) && !s.ends_with(".upload")
}
fn regular(root: &Path,path: &str) -> Result<File> {
    let flags = OFlags::RDONLY|OFlags::NOFOLLOW|OFlags::CLOEXEC|OFlags::NONBLOCK;
    let mut fd = open("/",flags|OFlags::DIRECTORY,Mode::empty()).map_err(|_|missing())?;
    for part in root.components() {
        if let std::path::Component::Normal(name) = part {
            fd = openat(&fd,name,flags|OFlags::DIRECTORY,Mode::empty()).map_err(|_|missing())?;
        }
    }
    for part in path.split('/') {
        if !leaf(part) { return Err(missing()); }
        fd = openat(&fd,part,flags,Mode::empty()).map_err(|_|missing())?;
    }
    let file = File::from(fd);
    if !file.metadata().map_err(|_|missing())?.is_file() { return Err(missing()); }
    Ok(file)
}
#[async_trait]
impl Store for Storage {
    async fn save(&self,a: &Asset,bytes: &[u8],context: Option<HelpAudit>) -> Result<()> {
        let path = self.local(a,bytes).await?;
        match self.record(a,context).await {
            Ok(Commit::Saved) => Ok(()),
            // A committed asset may already reference this file.
            Ok(Commit::Unknown) => Err(Error::Storage),
            Err(e) => {
                let _ = fs::remove_file(path).await;
                Err(e)
            }
        }
    }
    async fn open(&self,root: Root,path: &str) -> Result<File> {
        let base = match root {
            Root::Media => &self.config.public,
            Root::Avatar => &self.config.avatar,
            Root::Xinzhi => &self.config.xinzhi,
            Root::Portraits => &self.config.portraits,
        }.clone();
        let path = path.to_owned();
        tokio::task::spawn_blocking(move ||regular(&base,&path)).await.map_err(storage)?
    }
}

pub use diagnostic::Jpeg;
pub use feedback::feedback_retention;
