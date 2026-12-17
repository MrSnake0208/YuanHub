use chrono::Utc;
use mongodb::{
    Database,
    bson::{Bson, DateTime, Document, doc, oid::ObjectId},
};
use yuanhub_application::demo::*;
pub struct Demos(pub Database);
fn decode(row: Document) -> Result<Demo, Storage> {
    let id = match row.get("_id") {
        Some(Bson::ObjectId(id)) => id.to_hex(),
        Some(Bson::String(id)) => id.clone(),
        _ => return Err(Storage),
    };
    let description = match row.get("description") {
        None | Some(Bson::Null) => None,
        Some(Bson::String(s)) => Some(s.clone()),
        _ => return Err(Storage),
    };
    Ok(Demo {
        id,
        name: row.get_str("name").map_err(|_| Storage)?.into(),
        description,
        created_at: chrono::DateTime::from_timestamp_millis(
            row.get_datetime("createdAt")
                .map_err(|_| Storage)?
                .timestamp_millis(),
        )
        .ok_or(Storage)?,
    })
}
#[async_trait::async_trait]
impl Store for Demos {
    async fn insert(&self, request: Create) -> Result<Demo, Storage> {
        let id = ObjectId::new();
        let created_at = Utc::now();
        let mut row = doc! {"_id":id,"name":&request.name,"createdAt":DateTime::from_millis(created_at.timestamp_millis()),"_class":"com.lhs.share.repository.entity.DemoEntity"};
        if let Some(desc) = &request.description {
            row.insert("description", desc);
        }
        self.0
            .collection::<Document>("demo")
            .insert_one(row)
            .await
            .map_err(|_| Storage)?;
        Ok(Demo {
            id: id.to_hex(),
            name: request.name,
            description: request.description,
            created_at,
        })
    }
    async fn get(&self, id: &str) -> Result<Option<Demo>, Storage> {
        let key = ObjectId::parse_str(id)
            .map(Bson::ObjectId)
            .unwrap_or_else(|_| Bson::String(id.into()));
        self.0
            .collection::<Document>("demo")
            .find_one(doc! {"_id":key})
            .await
            .map_err(|_| Storage)?
            .map(decode)
            .transpose()
    }
    async fn list(&self) -> Result<Vec<Demo>, Storage> {
        let mut rows = self
            .0
            .collection::<Document>("demo")
            .find(doc! {})
            .batch_size(128)
            .await
            .map_err(|_| Storage)?;
        let mut result = vec![];
        while rows.advance().await.map_err(|_| Storage)? {
            result.push(decode(rows.deserialize_current().map_err(|_| Storage)?)?);
        }
        Ok(result)
    }
}
