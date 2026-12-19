use crate::{auth::user_id, cache::Cache, evidence::date, store::Stores};
use async_trait::async_trait;
use chrono::{DateTime,Utc};
use mongodb::{Collection,bson::{Bson,Document,doc,oid::ObjectId}};
use std::collections::HashMap;
use yuanhub_application::post::*;

pub struct Posts {
    posts: Collection<Document>,
    users: Collection<Document>,
    cache: Cache<Option<String>>,
}

impl Posts {
    pub async fn new(stores: &Stores, auto: bool) -> std::result::Result<Self,&'static str> {
        let posts = stores.hub.collection("hub_post");
        if auto {
            let index = crate::indexes::single("posts", posts.name()).map_err(|_| "invalid post index")?;
            posts.create_index(index).await
                .map_err(|_| "cannot initialize post index")?;
        }
        Ok(Self { posts, users:stores.maa.collection("maa_user"), cache:Cache::new(300,500) })
    }
}

fn storage<E>(_: E) -> Error { Error::Storage }
fn id(row: &Document) -> Result<String> {
    match row.get("_id") {
        Some(Bson::String(s)) => Ok(s.clone()),
        Some(Bson::ObjectId(oid)) => Ok(oid.to_hex()),
        _ => Err(Error::Storage),
    }
}
fn decode(row: Document) -> Result<Post> {
    Ok(Post {
        id:id(&row)?, user_id:row.get_str("userId").map_err(storage)?.into(), user_name:None,
        title:row.get_str("title").map_err(storage)?.into(), content:row.get_str("content").map_err(storage)?.into(),
        created_at:DateTime::from_timestamp_millis(row.get_datetime("createdAt").map_err(storage)?.timestamp_millis()).ok_or(Error::Storage)?,
    })
}

#[async_trait]
impl Store for Posts {
    async fn insert(&self, user: &str, title: String, content: String) -> Result<Post> {
        let oid = ObjectId::new();
        let now = Utc::now();
        self.posts.insert_one(doc!{"_id":oid,"userId":user,"title":&title,"content":&content,
            "createdAt":date(now),"_class":"com.lhs.share.hub.repository.entity.HubPost"}).await.map_err(storage)?;
        Ok(Post { id:oid.to_hex(),user_id:user.into(),user_name:None,title,content,created_at:now })
    }
    async fn find(&self, key: &str) -> Result<Option<Post>> {
        self.posts.find_one(doc!{"_id":user_id(key)}).await.map_err(storage)?.map(decode).transpose()
    }
    async fn list(&self, user: Option<&str>) -> Result<Vec<Post>> {
        let query = user.map(|u| doc!{"userId":u}).unwrap_or_default();
        let find = self.posts.find(query).sort(doc!{"createdAt":-1});
        let mut rows = if user.is_none() { find.limit(50) } else { find }.await.map_err(storage)?;
        let mut out = Vec::new();
        while rows.advance().await.map_err(storage)? { out.push(decode(rows.deserialize_current().map_err(storage)?)?); }
        Ok(out)
    }
    async fn names(&self, ids: &[&str]) -> Result<HashMap<String,String>> {
        let keys = ids.iter().map(|s|user_id(s)).collect::<Vec<_>>();
        let mut rows = self.users.find(doc!{"_id":{"$in":keys}}).projection(doc!{"userName":1}).await.map_err(storage)?;
        let mut out = HashMap::new();
        while rows.advance().await.map_err(storage)? {
            let row = rows.deserialize_current().map_err(storage)?;
            out.insert(id(&row)?,row.get_str("userName").map_err(storage)?.into());
        }
        Ok(out)
    }
    async fn name(&self, user: &str) -> Result<Option<String>> {
        self.cache.get(user,async { Ok(self.names(&[user]).await?.remove(user)) }).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn object_id_and_missing_author_projection() {
        let oid = ObjectId::new();
        let row = doc!{"_id":oid,"userId":"author","title":"标题","content":"正文","createdAt":date(DateTime::UNIX_EPOCH)};
        let post = decode(row).ok().unwrap();
        assert_eq!(post.id,oid.to_hex());
        assert_eq!(serde_json::to_value(post).unwrap(),serde_json::json!({
            "id":oid.to_hex(),"user_id":"author","user_name":null,"title":"标题","content":"正文","created_at":"1970-01-01T00:00:00Z"
        }));
    }
}
