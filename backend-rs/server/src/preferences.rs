use crate::evidence::{code, date};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use mongodb::{Database, Collection, bson::{Document, doc, deserialize_from_document}, options::ReturnDocument};
use serde::Deserialize;
use yuanhub_application::preferences::*;

pub struct Preferences(pub Database);

fn collection(db: &Database, kind: Kind) -> Collection<Document> {
    db.collection(match kind { Kind::Nav => "hub_user_nav_preferences", Kind::Today => "hub_user_today_preferences" })
}

fn filter(o: &Owner<'_>) -> Document {
    doc! {"_id":o.id(),"userId":o.user,"layoutMode":o.layout}
}

fn one() -> i32 { 1 }
fn initial() -> i64 { 1 }

#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
struct Stored {
    hidden_items: Option<Vec<String>>,
    hidden_modules: Option<Vec<String>>,
    #[serde(default="one")]
    schema_version: i32,
    #[serde(default="initial")]
    version: i64,
    updated_at: mongodb::bson::DateTime,
    #[serde(default)]
    shown_modules: Vec<String>,
    #[serde(default)]
    module_columns: Vec<Vec<String>>,
}

fn decode(row: Document, kind: Kind) -> Result<Record, Error> {
    let v: Stored = deserialize_from_document(row).map_err(|_| Error::Storage)?;
    Ok(Record {
        hidden: if kind == Kind::Nav { v.hidden_items } else { v.hidden_modules }.ok_or(Error::Storage)?,
        version: v.version, schema: v.schema_version,
        updated: Some(DateTime::from_timestamp_millis(v.updated_at.timestamp_millis()).ok_or(Error::Storage)?),
        shown: v.shown_modules, columns: v.module_columns,
    })
}

#[async_trait]
impl Store for Preferences {
    async fn find(&self, o: &Owner<'_>) -> Result<Option<Record>, Error> {
        collection(&self.0, o.kind).find_one(filter(o)).await.map_err(|_| Error::Storage)?
            .map(|d| decode(d, o.kind)).transpose()
    }

    async fn replace(&self, o: &Owner<'_>, c: Change) -> Result<Option<Record>, Error> {
        let rows = collection(&self.0, o.kind);
        let mut query = filter(o);
        let now = Utc::now();
        let mut fields = doc! {"updatedAt":date(now)};
        let class = match o.kind {
            Kind::Nav => {
                fields.insert("hiddenItems", c.hidden);
                "NavPreferences"
            }
            Kind::Today => {
                fields.insert("hiddenModules", c.hidden);
                fields.insert("schemaVersion", 1);
                if c.expected == 0 || c.shown.is_some() { fields.insert("shownModules", c.shown.unwrap_or_default()); }
                if c.expected == 0 || c.columns.is_some() { fields.insert("moduleColumns", c.columns.unwrap_or_default()); }
                "TodayPreferences"
            }
        };
        if c.expected == 0 {
            query.extend(fields);
            query.insert("schemaVersion", 1);
            query.insert("version", 1_i64);
            query.insert("_class", format!("com.lhs.share.hub.repository.entity.{class}"));
            match rows.insert_one(&query).await {
                Ok(_) => {
                    let mut record = decode(query, o.kind)?;
                    record.updated = Some(now);
                    Ok(Some(record))
                }
                Err(e) if matches!(code(&e), Some(11000 | 11001 | 12582)) => Ok(None),
                Err(_) => Err(Error::Storage),
            }
        } else {
            query.insert("version", c.expected);
            rows.find_one_and_update(query, doc! {"$set":fields,"$inc":{"version":1_i64}})
                .return_document(ReturnDocument::After).await.map_err(|_| Error::Storage)?
                .map(|d| decode(d, o.kind)).transpose()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_scope_and_legacy_today_fields() {
        let o = Owner { user:"abc",layout:"mobile",kind:Kind::Today };
        let mut d = filter(&o);
        assert_eq!(d,doc!{"_id":"YWJj:mobile","userId":"abc","layoutMode":"mobile"});
        d.extend(doc!{"hiddenModules":["training"],"updatedAt":date(Utc::now()),"version":4_i64});
        let row = decode(d.clone(),Kind::Today).ok().unwrap();
        assert_eq!(row.version,4);
        assert!(row.columns.is_empty() && row.shown.is_empty());
        assert!(decode(d,Kind::Nav).is_err());
    }
}
