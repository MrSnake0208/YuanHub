pub use yuanhub_domain::changelog::*;
use crate::{admin::{Authorization, Names, Permission, SUPER},system::ReleaseToken};
use async_trait::async_trait;
use chrono::Utc;
use std::sync::Arc;
use uuid::Uuid;

pub struct Page {
    pub entries: Vec<Entry>,
    pub total: u64,
}

#[async_trait]
pub trait Store: Send + Sync {
    // None selects the administrative view. Some(false) still requires publication.
    async fn page(&self, offset: u64, size: i32, public: Option<bool>) -> Result<Page>;
    async fn release(&self, entry: &Entry, label: &str) -> Result<bool>;
    async fn write(&self, id: &str, edit: Edit<'_>) -> Result<Entry>;
}

pub enum Mutation { Create(Draft), Update(i64,Action) }
pub struct Edit<'a> {
    actor: &'a str,
    mutation: Mutation,
}

impl Edit<'_> {
    // Only draft mutations resolve references. Approval publishes the reviewed snapshot.
    pub fn image_ids(&self) -> Vec<String> {
        fn collect(v: &serde_json::Value, ids: &mut Vec<String>) {
            if v["type"]=="image" && let Some(id) = v["attrs"]["media_id"].as_str() {
                ids.push(id.into());
            }
            if let Some(children) = v["content"].as_array() {
                for child in children { collect(child,ids); }
            }
        }
        let mut ids = vec![];
        if let Mutation::Create(d) | Mutation::Update(_,Action::Save(d)) = &self.mutation {
            collect(&d.body,&mut ids);
        }
        ids
    }
    pub fn actor(&self) -> &str { self.actor }
    pub fn authorize(&self, roles: &Names) -> Result<()> {
        let permission = match self.mutation {
            Mutation::Create(_) | Mutation::Update(_,Action::Save(_) | Action::Submit) => Permission::ChangelogWrite,
            _ => Permission::ChangelogReview,
        };
        permission.allowed(roles).then_some(()).ok_or_else(forbidden)
    }
    pub fn create(&self) -> bool { matches!(self.mutation,Mutation::Create(_)) }
    pub fn apply(self, id: &str, existing: Option<Entry>, roles: &Names, media: &dyn Media) -> Result<(Entry,Option<&'static str>)> {
        self.authorize(roles)?;
        let now = Utc::now();
        match self.mutation {
            Mutation::Create(draft) => Ok((Entry::create(id.into(),self.actor,now,draft,media)?,None)),
            Mutation::Update(expected,action) => {
                let mut entry = existing.ok_or_else(||error(404,"changelog_not_found","更新日志不存在"))?;
                let audit = entry.change(self.actor,roles.contains(SUPER),expected,action,now,media)?;
                Ok((entry,audit))
            }
        }
    }
}

pub struct Service {
    pub store: Arc<dyn Store>,
    pub auth: Arc<Authorization>,
    pub token: Option<ReleaseToken>,
}

fn forbidden() -> Error { error(403,"forbidden","没有更新日志管理权限") }

impl Service {
    pub async fn list(&self, actor: Option<&str>, page: i32, size: i32, notify: bool) -> Result<Page> {
        if let Some(user) = actor {
            let roles = self.auth.roles(user).await.map_err(|_|Error::Storage)?;
            if !Permission::ChangelogWrite.allowed(&roles) && !Permission::ChangelogReview.allowed(&roles) {
                return Err(forbidden());
            }
        }
        if page < 1 { return Err(invalid("page","page 必须大于等于 1")); }
        if !(1..=100).contains(&size) { return Err(invalid("size","size 必须在 1..100 之间")); }
        self.store.page((page-1) as u64 * size as u64,size,actor.is_none().then_some(notify)).await
    }

    pub async fn write(&self, actor: &str, id: Option<String>, mutation: Mutation) -> Result<Entry> {
        let id = id.unwrap_or_else(||format!("chg_{}",Uuid::new_v4().simple()));
        self.store.write(&id,Edit { actor, mutation }).await
    }

    pub async fn release(&self, credential: Option<&[u8]>, request: Release) -> Result<(String,Option<String>)> {
        self.authorize(credential)?;
        let entry = request.draft(Utc::now(),&crate::media::Images::default())?;
        let label = entry.working.as_ref().ok_or(Error::Storage)?.revision.label.clone();
        let created = self.store.release(&entry,&label).await?;
        Ok((label,created.then_some(entry.id)))
    }

    pub fn authorize(&self, credential: Option<&[u8]>) -> Result<()> {
        let token = self.token.as_ref().ok_or_else(||error(404,"not_found","Not Found"))?;
        if !token.accepts(credential) { return Err(error(403,"forbidden","没有发布日志写入权限")); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_and_reviewer_are_separate() {
        let editors = Names::from(["CHANGELOG_EDITOR".into()]);
        let reviewers = Names::from(["CHANGELOG_REVIEWER".into()]);
        assert!(Permission::ChangelogWrite.allowed(&editors));
        assert!(!Permission::ChangelogReview.allowed(&editors));
        assert!(Permission::ChangelogReview.allowed(&reviewers));
        assert!(!Permission::ChangelogWrite.allowed(&reviewers));
        assert!(!Permission::ChangelogReview.allowed(&Names::from(["PLATFORM_ADMIN".into()])));
    }
}
