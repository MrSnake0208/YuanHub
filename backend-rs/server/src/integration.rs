use crate::{admin::MongoAdmin, evidence::date};
use async_trait::async_trait;
use chrono::Utc;
use mongodb::{
    Collection, IndexModel,
    bson::{Bson, Document, deserialize_from_bson, doc},
    options::{IndexOptions, ReturnDocument},
};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use yuanhub_application::{
    admin::{Names, Store},
    integration::{Credentials, Token, external},
    report::{Error, Result, Time, storage},
};

pub struct Tokens(Arc<MongoAdmin>);
impl Tokens {
    fn collection(&self) -> Collection<Document> {
        self.0.collection("integration_tokens")
    }
    pub async fn new(
        admin: Arc<MongoAdmin>,
        auto: bool,
    ) -> std::result::Result<Self, &'static str> {
        let s = Self(admin);
        if auto {
            for (name, unique) in [("ownerUserId", false), ("tokenHash", true)] {
                let opts = IndexOptions::builder()
                    .name(name.to_owned())
                    .unique(unique.then_some(true))
                    .build();
                s.collection()
                    .create_index(
                        IndexModel::builder()
                            .keys(doc! {(name):1})
                            .options(opts)
                            .build(),
                    )
                    .await
                    .map_err(|_| "cannot initialize integration indexes")?;
            }
        }
        Ok(s)
    }
}
pub(crate) fn digest(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}
fn row(t: &Token, secret: &str) -> Document {
    let mut d = doc! {"_id":&t.id,"ownerUserId":&t.user,"name":&t.name,"tokenHash":digest(secret),
    "scopes":t.scopes.iter().cloned().collect::<Vec<_>>(),"enabled":t.enabled,"createdAt":date(t.created),
    "_class":"com.lhs.share.hub.repository.entity.IntegrationToken"};
    if let Some(v) = &t.areas {
        d.insert("feedbackAreas", v.iter().cloned().collect::<Vec<_>>());
    }
    if let Some(v) = t.expires {
        d.insert("expiresAt", date(v));
    }
    d
}
fn token(d: Document) -> Result<Token> {
    let time = |k: &str| match d.get(k) {
        Some(Bson::DateTime(v)) => Time::from_timestamp_millis(v.timestamp_millis())
            .ok_or(Error::Storage)
            .map(Some),
        None | Some(Bson::Null) => Ok(None),
        _ => Err(Error::Storage),
    };
    let text = |k: &str| d.get_str(k).map(String::from).map_err(storage);
    let names = |k: &str| {
        deserialize_from_bson::<Names>(d.get(k).cloned().ok_or(Error::Storage)?).map_err(storage)
    };
    Ok(Token {
        id: text("_id")?,
        user: text("ownerUserId")?,
        name: text("name")?,
        scopes: names("scopes")?,
        areas: match d.get("feedbackAreas") {
            None | Some(Bson::Null) => None,
            _ => Some(names("feedbackAreas")?),
        },
        enabled: d.get_bool("enabled").map_err(storage)?,
        created: time("createdAt")?.ok_or(Error::Storage)?,
        expires: time("expiresAt")?,
        used: time("lastUsedAt")?,
        revoked: time("revokedAt")?,
    })
}
#[async_trait]
impl Credentials for Tokens {
    async fn keys(&self) -> Result<Names> {
        self.0.categories().await.map_err(storage)
    }
    async fn insert(&self, t: &Token, secret: &str) -> Result<()> {
        self.collection()
            .insert_one(row(t, secret))
            .await
            .map_err(storage)?;
        Ok(())
    }
    async fn find(&self, secret: &str) -> Result<Option<Token>> {
        self.collection()
            .find_one(
                doc! {"tokenHash":digest(secret),"$expr":{"$eq":[{"$type":"$tokenHash"},"string"]}},
            )
            .await
            .map_err(storage)?
            .map(token)
            .transpose()
    }
    async fn touch(&self, id: &str, now: Time) -> Result<()> {
        self.collection()
            .update_one(doc! {"_id":id}, doc! {"$set":{"lastUsedAt":date(now)}})
            .await
            .map_err(storage)?;
        Ok(())
    }
    async fn list(&self, user: &str) -> Result<Vec<Token>> {
        let mut rows = self
            .collection()
            .find(doc! {"ownerUserId":user})
            .sort(doc! {"createdAt":-1})
            .await
            .map_err(storage)?;
        let mut out = Vec::new();
        while rows.advance().await.map_err(storage)? {
            out.push(token(rows.deserialize_current().map_err(storage)?)?);
        }
        Ok(out)
    }
    async fn revoke(&self, user: &str, id: &str) -> Result<Token> {
        let key =
            doc! {"_id":id,"ownerUserId":user,"$expr":{"$eq":[{"$type":"$ownerUserId"},"string"]}};
        let mut active = key.clone();
        active.extend(doc! {"enabled":true,"revokedAt":null});
        let d = self
            .collection()
            .find_one_and_update(
                active,
                doc! {"$set":{"enabled":false,"revokedAt":date(Utc::now())}},
            )
            .return_document(ReturnDocument::After)
            .await
            .map_err(storage)?;
        let d = match d {
            Some(d) => d,
            None => self
                .collection()
                .find_one(key)
                .await
                .map_err(storage)?
                .ok_or_else(|| {
                    external(
                        404,
                        "integration_token_not_found",
                        "integration token 不存在",
                    )
                })?,
        };
        let t = token(d)?;
        if t.enabled && t.revoked.is_none() {
            return Err(Error::Storage);
        }
        Ok(t)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_digest_is_stored_and_bad_expiry_fails_closed() {
        let t = Token {
            id: "int_test".into(),
            user: "owner".into(),
            name: "name".into(),
            scopes: ["feedback:read".into()].into(),
            areas: Some(["OTHER".into()].into()),
            enabled: true,
            created: Utc::now(),
            expires: None,
            revoked: None,
            used: None,
        };
        let mut d = row(&t, "sample");
        assert_eq!(d.get_str("tokenHash").unwrap().len(), 64);
        assert!(!d.contains_key("token"));
        assert_eq!(token(d.clone()).unwrap().areas, t.areas);
        d.insert("expiresAt", "bad");
        assert!(token(d).is_err());
    }
}
