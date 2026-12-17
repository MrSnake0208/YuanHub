mod rows;
use crate::{admin::{LOGS,MongoAdmin,audit},evidence::code};
use async_trait::async_trait;
use chrono::Utc;
use mongodb::{ClientSession,IndexModel,bson::{Document,doc},error::Error as MongoError,options::IndexOptions};
use rows::Catalog;
use std::sync::Arc;
use uuid::Uuid;
use yuanhub_application::help::*;

const ARTICLES: &str = "help_articles";
const REVISIONS: &str = "help_article_revisions";
const CATALOG: &str = "help_category_catalog";
const ID: &str = "categories";
fn db(e: MongoError) -> Error {
    if code(&e)==Some(112) || e.contains_label("TransientTransactionError") { conflict() } else { Error::Storage }
}
fn revision_missing() -> Error { api(404,"help_revision_not_found","找不到该历史版本") }
pub struct Help(Arc<MongoAdmin>);
impl Help {
    pub async fn new(admin: Arc<MongoAdmin>,auto: bool) -> std::result::Result<Self,&'static str> {
        if auto {
            admin.collection(REVISIONS).create_index(IndexModel::builder()
                .keys(doc!{"articleId":1,"version":-1}).options(IndexOptions::builder().unique(true).build()).build())
                .await.map_err(|_|"cannot initialize help history index")?;
        }
        Ok(Self(admin))
    }
    async fn catalog(&self, tx: &mut ClientSession) -> Result<Catalog> {
        Catalog::decode(self.0.collection(CATALOG).find_one(doc!{"_id":ID}).session(tx).await.map_err(db)?)
    }
    async fn save_catalog(&self, tx: &mut ClientSession, catalog: &Catalog) -> Result<()> {
        let rows = self.0.collection(CATALOG);
        if let Some(version) = catalog.version {
            let changed = rows.replace_one(doc!{"_id":ID,"version":version},catalog.encode()).session(tx).await.map_err(db)?;
            if changed.matched_count!=1 { return Err(conflict()); }
        } else {
            rows.insert_one(catalog.encode()).session(tx).await.map_err(db)?;
        }
        Ok(())
    }
    async fn assign(&self, tx: &mut ClientSession, content: &mut Content, history: bool) -> Result<()> {
        if content.category_id==DEFAULT { return Ok(()); }
        let catalog = self.catalog(tx).await?;
        if let Err(e) = category_index(&catalog.entries,&content.category_id) {
            if !history { return Err(e); }
            content.category_id = DEFAULT.into();
            return Ok(());
        }
        // Compete with concurrent category deletion even when the entries are unchanged.
        self.save_catalog(tx,&catalog).await
    }
    async fn persist(&self, tx: &mut ClientSession, before: Option<&Article>, a: &Article,
        action: &str, source: Option<i64>) -> Result<()> {
        let articles = self.0.collection(ARTICLES);
        let history = self.0.collection(REVISIONS);
        let context = |v: &Article|doc!{"helpArticleId":&v.id,"helpVersion":v.version};
        if let Some(old) = before {
            let changed = articles.replace_one(doc!{"_id":&a.id,"version":old.version},rows::row(a))
                .session(&mut *tx).await.map_err(db)?;
            if changed.matched_count!=1 { return Err(conflict()); }
            if history.find_one(doc!{"articleId":&a.id}).projection(doc!{"_id":1}).session(&mut *tx).await.map_err(db)?.is_none() {
                history.insert_one(rows::snapshot(old,"BASELINE")).session(&mut *tx).await.map_err(db)?;
            }
        } else {
            articles.insert_one(rows::row(a)).session(&mut *tx).await.map_err(|e|match code(&e) {
                Some(11000|11001|12582) => api(409,"help_article_id_conflict","这个文章 ID 已被使用"),
                _ => db(e),
            })?;
        }
        history.insert_one(rows::snapshot(a,action)).session(&mut *tx).await.map_err(db)?;
        let mut after = context(a);
        if let Some(v) = source { after.insert("helpSourceVersion",v); }
        let actor = a.updated_by.as_deref().ok_or(Error::Storage)?;
        let mut log = audit(actor,&format!("HELP_ARTICLE_{action}"),&a.id,before.map(context).unwrap_or_default(),after,Utc::now());
        if before.is_none() { log.remove("before"); }
        self.0.collection(LOGS).insert_one(log).session(tx).await.map_err(db)?;
        Ok(())
    }
    async fn remove_category(&self, tx: &mut ClientSession, actor: &str, id: &str) -> Result<()> {
        let filter = doc!{"$or":[{"working.categoryId":id},{"published.content.categoryId":id}]};
        let mut cursor = self.0.collection(ARTICLES).find(filter).session(&mut *tx).await.map_err(db)?;
        let mut articles = vec![];
        while let Some(row) = cursor.next(&mut *tx).await {
            articles.push(rows::article(row.map_err(db)?)?);
        }
        for old in articles {
            let mut a = old.clone();
            if a.working.category_id==id { a.working.category_id = DEFAULT.into(); }
            if let Some(p) = &mut a.published && p.content.category_id==id { p.content.category_id = DEFAULT.into(); }
            a.touch(actor,Utc::now());
            self.persist(tx,Some(&old),&a,"CATEGORY_REMOVED",None).await?;
        }
        Ok(())
    }
    async fn category(&self, tx: &mut ClientSession, actor: &str, action: CategoryChange) -> Result<Saved> {
        let mut catalog = self.catalog(tx).await?;
        let entries = &mut catalog.entries;
        let snapshot = |c: &Category|doc!{"helpCategoryId":&c.id,"helpCategoryName":&c.name};
        let order = |list: &[Category]|doc!{"helpCategoryOrder":list.iter().map(|c|c.id.clone()).collect::<Vec<_>>()};
        let (action,id,before,after) = match action {
            CategoryChange::Create(name) => {
                if entries.len()>=100 { return Err(invalid("最多可创建 100 个分类")); }
                let c = Category { id:Uuid::new_v4().to_string(), name:category_name(entries,&name,None)? };
                entries.push(c.clone());
                ("CREATED",c.id.clone(),None,Some(snapshot(&c)))
            }
            CategoryChange::Rename(id,name) => {
                let i = category_index(entries,&id)?;
                let previous = snapshot(&entries[i]);
                entries[i].name = category_name(entries,&name,Some(&id))?;
                ("RENAMED",id,Some(previous),Some(snapshot(&entries[i])))
            }
            CategoryChange::Move(id,delta) => {
                let i = category_index(entries,&id)?;
                if !matches!(delta,-1|1) || !(0..entries.len() as i32).contains(&(i as i32+delta)) {
                    return Err(invalid("无法移到指定位置"));
                }
                let previous = order(entries);
                entries.swap(i,(i as i32+delta) as usize);
                ("REORDERED",id,Some(previous),Some(order(entries)))
            }
            CategoryChange::Delete(id) => {
                let i = category_index(entries,&id)?;
                ("DELETED",id,Some(snapshot(&entries.remove(i))),None)
            }
        };
        self.save_catalog(tx,&catalog).await?;
        if action=="DELETED" { self.remove_category(tx,actor,&id).await?; }
        let mut log = audit(actor,&format!("HELP_CATEGORY_{action}"),&id,doc!{},doc!{},Utc::now());
        log.remove("before");
        log.remove("after");
        if let Some(d) = before { log.insert("before",d); }
        if let Some(d) = after { log.insert("after",d); }
        self.0.collection(LOGS).insert_one(log).session(tx).await.map_err(db)?;
        catalog.entries.push(uncategorized());
        Ok(Saved::Categories(catalog.entries))
    }
    async fn mutate(&self, tx: &mut ClientSession, actor: &str, cmd: Command) -> Result<Saved> {
        let article = match cmd {
            Command::Category(c) => return self.category(tx,actor,c).await,
            Command::Create(id,draft) => {
                let mut a = Article::new(id,draft,actor,Utc::now())?;
                self.assign(tx,&mut a.working,false).await?;
                self.persist(tx,None,&a,"CREATED",None).await?;
                a
            }
            Command::Edit(id,expected,change) => {
                let version = expected.filter(|v|*v>=0).ok_or_else(||invalid("请提供有效的文章版本"))?;
                let old = rows::article(self.0.collection(ARTICLES).find_one(doc!{"_id":&id})
                    .session(&mut *tx).await.map_err(db)?.ok_or_else(missing)?)?;
                old.check(version,&change)?;
                let mut a = old.clone();
                let (source,history) = if let Change::History(v) = change {
                    let row = self.0.collection(REVISIONS).find_one(doc!{"_id":format!("{id}:{v}")})
                        .session(&mut *tx).await.map_err(db)?.ok_or_else(revision_missing)?;
                    (Some(v),Some(rows::revision(row)?.content))
                } else { (None,None) };
                let action = a.edit(actor,Utc::now(),change,history)?;
                if matches!(action,"SAVED"|"HISTORY_RESTORED") { self.assign(tx,&mut a.working,source.is_some()).await?; }
                self.persist(tx,Some(&old),&a,action,source).await?;
                a
            }
        };
        Ok(Saved::Article(Box::new(article)))
    }
}
#[async_trait]
impl Store for Help {
    async fn categories(&self) -> Result<Vec<Category>> {
        Ok(Catalog::decode(self.0.collection(CATALOG).find_one(doc!{"_id":ID}).await.map_err(db)?)?.entries)
    }
    async fn articles(&self, public: Option<Query>) -> Result<Vec<Article>> {
        let mut filter = doc!{"published":{"$ne":null},"deletedAt":null};
        let mut limit = 0;
        let sort = if public.is_some() {doc!{"published.content.sortOrder":1,"_id":1}} else {doc!{"working.sortOrder":1,"_id":1}};
        match public {
            None => filter.clear(),
            Some(Query::All) => (),
            Some(Query::Detail(id)) => { filter.insert("_id",id); }
            Some(Query::Page(key)) => { filter.insert("published.content.pageKeys",key); }
            Some(Query::Search(pattern)) => {
                let re = doc!{"$regex":pattern,"$options":"i"};
                filter.insert("$or",vec![doc!{"published.content.title":re.clone()},doc!{"published.content.aliases":re}]);
                limit = 20;
            }
        }
        let mut cursor = self.0.collection(ARTICLES).find(filter).sort(sort).limit(limit).await.map_err(db)?;
        let mut values = vec![];
        while cursor.advance().await.map_err(db)? {
            values.push(rows::article(cursor.deserialize_current().map_err(|_|Error::Storage)?)?);
        }
        Ok(values)
    }
    async fn find(&self,id: &str) -> Result<Article> {
        rows::article(self.0.collection(ARTICLES).find_one(doc!{"_id":id}).await.map_err(db)?.ok_or_else(missing)?)
    }
    async fn history(&self,id: &str,offset: u64,size: i32) -> Result<(u64,Vec<Revision>)> {
        let collection = self.0.collection(REVISIONS);
        let filter = doc!{"articleId":id};
        let mut cursor = collection.find(filter.clone()).sort(doc!{"version":-1}).skip(offset).limit(i64::from(size)).await.map_err(db)?;
        let mut values = vec![];
        while cursor.advance().await.map_err(db)? {
            values.push(rows::revision(cursor.deserialize_current().map_err(|_|Error::Storage)?)?);
        }
        let total = if values.len()<size as usize && (offset==0 || !values.is_empty()) {
            offset+values.len() as u64
        } else { collection.count_documents(filter).await.map_err(db)? };
        Ok((total,values))
    }
    async fn revision(&self,id: &str,version: i64) -> Result<Revision> {
        rows::revision(self.0.collection(REVISIONS).find_one(doc!{"_id":format!("{id}:{version}")})
            .await.map_err(db)?.ok_or_else(revision_missing)?)
    }
    async fn write(&self,actor: &str,cmd: Command) -> Result<Saved> {
        let mut tx = self.0.db.client().start_session().await.map_err(db)?;
        tx.start_transaction().await.map_err(db)?;
        match self.mutate(&mut tx,actor,cmd).await {
            Ok(saved) => { tx.commit_transaction().await.map_err(db)?; Ok(saved) }
            Err(e) => { let _ = tx.abort_transaction().await; Err(e) }
        }
    }
}
