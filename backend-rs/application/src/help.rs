pub use yuanhub_domain::help::*;
use crate::admin::{Authorization,Permission,Error as AdminError};
use async_trait::async_trait;
use std::sync::Arc;

pub enum Query { All, Detail(String), Page(String), Search(String) }
pub enum Command {
    Create(String,Draft), Edit(String,Option<i64>,Change),
    Category(CategoryChange),
}
pub enum CategoryChange { Create(String), Rename(String,String), Move(String,i32), Delete(String) }
pub enum Saved { Article(Box<Article>), Categories(Vec<Category>) }

#[async_trait]
pub trait Store: Send + Sync {
    async fn categories(&self) -> Result<Vec<Category>>;
    async fn articles(&self, public: Option<Query>) -> Result<Vec<Article>>;
    async fn find(&self, id: &str) -> Result<Article>;
    async fn history(&self, id: &str, offset: u64, size: i32) -> Result<(u64,Vec<Revision>)>;
    async fn revision(&self, id: &str, version: i64) -> Result<Revision>;
    async fn write(&self, actor: &str, command: Command) -> Result<Saved>;
}
pub struct Service {
    pub auth: Arc<Authorization>,
    pub store: Arc<dyn Store>,
}

impl Service {
    pub async fn authorize(&self, actor: &str) -> Result<()> {
        self.auth.require_permission(actor,Permission::Help).await.map_err(|e|match e {
            AdminError::Business(code,msg) => Error::Permission(code,msg),
            AdminError::Storage => Error::Storage,
        })
    }
    pub async fn image_context(&self, actor: &str, id: Option<&str>) -> Result<Option<(String,i64)>> {
        self.authorize(actor).await?;
        let Some(id) = id else { return Ok(None); };
        let article = self.store.find(id).await?;
        if article.deleted_at.is_some() { return Err(api(409,"help_article_deleted_state","已删除的文章不能上传图片")); }
        Ok(Some((article.id,article.version)))
    }
    pub async fn public(&self, query: Query) -> Result<Vec<(Article,usize,Category)>> {
        let all = matches!(query,Query::All);
        let page_query = matches!(query,Query::Page(_));
        let detail = matches!(query,Query::Detail(_));
        let query = match query {
            Query::Page(ref key) if !page(key) => return Err(invalid("未知的关联页面")),
            Query::Search(q) => Query::Search(search(&q)?),
            other => other,
        };
        let mut categories = self.store.categories().await?;
        categories.push(uncategorized());
        let mut rows = vec![];
        for a in self.store.articles(Some(query)).await? {
            let p = a.published.as_ref().filter(|_|a.deleted_at.is_none()).ok_or_else(missing)?;
            let index = categories.iter().position(|c|c.id==p.content.category_id).unwrap_or(categories.len()-1);
            rows.push((a,index,categories[index].clone()));
        }
        if detail && rows.is_empty() { return Err(missing()); }
        if all || page_query {
            rows.sort_by_key(|(a,i,_)|(if all {*i} else {0},
                a.published.as_ref().map(|p|p.content.sort_order),a.id.clone()));
        }
        Ok(rows)
    }
    pub async fn write(&self, actor: &str, command: Command) -> Result<Saved> {
        self.authorize(actor).await?;
        self.store.write(actor,command).await
    }
}
