use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::{collections::HashMap, sync::Arc};
use crate::features::{Settings,Value};

#[derive(Serialize)]
pub struct Post {
    pub id: String,
    pub user_id: String,
    pub user_name: Option<String>,
    pub title: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

pub enum Error { Disabled, Invalid(&'static str), Missing(String), Storage }
pub type Result<T> = std::result::Result<T,Error>;

#[async_trait]
pub trait Store: Send + Sync {
    async fn insert(&self, user: &str, title: String, content: String) -> Result<Post>;
    async fn find(&self, id: &str) -> Result<Option<Post>>;
    async fn list(&self, user: Option<&str>) -> Result<Vec<Post>>;
    async fn names(&self, ids: &[&str]) -> Result<HashMap<String,String>>;
    async fn name(&self, user: &str) -> Result<Option<String>>;
}

pub struct Service {
    store: Arc<dyn Store>,
    enabled: bool,
}

impl Service {
    pub fn new(store: Arc<dyn Store>, features: &Settings) -> Self {
        let enabled = ["samplePosts","crossUserVisibility"].iter().all(|k|
            features.release.items.get(k).is_some_and(|v| v.value == Value::Flag(true)));
        Self { store, enabled }
    }
    fn require(&self) -> Result<()> { self.enabled.then_some(()).ok_or(Error::Disabled) }

    pub async fn create(&self, user: &str, title: String, content: String) -> Result<Post> {
        if title.trim().is_empty() { return Err(Error::Invalid("标题不能为空")); }
        if title.encode_utf16().count() > 100 { return Err(Error::Invalid("标题最长 100 个字符")); }
        if content.trim().is_empty() { return Err(Error::Invalid("内容不能为空")); }
        if content.encode_utf16().count() > 5000 { return Err(Error::Invalid("内容最长 5000 个字符")); }
        self.require()?;
        let mut post = self.store.insert(user,title,content).await?;
        post.user_name = self.store.name(user).await?;
        Ok(post)
    }

    pub async fn detail(&self, id: &str) -> Result<Post> {
        self.require()?;
        let mut post = self.store.find(id).await?.ok_or_else(|| Error::Missing(id.into()))?;
        post.user_name = self.store.name(&post.user_id).await?;
        Ok(post)
    }

    pub async fn list(&self, user: Option<&str>) -> Result<Vec<Post>> {
        self.require()?;
        let mut posts = self.store.list(user).await?;
        if !posts.is_empty() {
            let ids = posts.iter().map(|p| p.user_id.as_str()).collect::<Vec<_>>();
            let names = self.store.names(&ids).await?;
            for p in &mut posts { p.user_name = names.get(&p.user_id).cloned(); }
        }
        Ok(posts)
    }
}
