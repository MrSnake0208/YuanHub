use super::diagnostic::contribution as cos_image;
use super::*;
use mongodb::bson::{DateTime, Document};

impl Storage {
    pub(crate) fn direct_contributions(&self) -> bool {
        self.config.cos.as_ref().is_some_and(|c| c.contributions)
    }
    pub(crate) async fn contribution_exists(&self, a: &Asset) -> Result<bool> {
        if !a.private
            || a.feedback
            || a.ticket.is_some()
            || a.diagnostic.is_some()
            || a.diagnostic_expires.is_some()
            || a.deleted.is_some()
            || a.kind() != "IMAGE"
            || a.status != "ready"
        {
            return Ok(false);
        }
        if a.backend.is_none() {
            return self.contribution_bytes(a).await.map(|_| true);
        }
        if !cos_image(a) {
            return Ok(false);
        }
        self.cos_size(a).await
    }
    async fn cos_size(&self, a: &Asset) -> Result<bool> {
        Ok(self
            .config
            .cos
            .as_ref()
            .ok_or_else(unavailable)?
            .head(&a.path)
            .await?
            == Some(a.size as u64))
    }
    pub(crate) async fn validate_contribution(&self, a: &Asset, user: &str) -> Result<bool> {
        if !cos_image(a)
            || a.owner != user
            || a.status != "pending"
            || !(1..=8 * 1024 * 1024).contains(&a.size)
        {
            return Err(missing());
        }
        if !self.cos_size(a).await? {
            return Ok(false);
        }
        match self.contribution_prefix(a, user).await {
            Ok(bytes) => Ok(signature(&bytes, &a.mime)),
            Err(Error::Status(404, _)) => Ok(false),
            Err(e) => Err(e),
        }
    }
    pub(crate) async fn discard_contribution(&self, a: &Asset) -> Result<()> {
        if !a.private
            || a.feedback
            || a.ticket.is_some()
            || a.diagnostic.is_some()
            || a.deleted.is_some()
            || a.kind() != "IMAGE"
        {
            return Err(missing());
        }
        if cos_image(a) {
            self.config
                .cos
                .as_ref()
                .ok_or_else(unavailable)?
                .delete(&a.path)
                .await?;
        } else {
            if a.backend.is_some()
                || !generated(&a.id)
                || !leaf(&a.path)
                || !a.path.starts_with(&format!("{}.", a.id))
            {
                return Err(missing());
            }
            if fs::canonicalize(&self.config.private).await.map_err(io)? != self.config.private {
                return Err(missing());
            }
            fs::remove_file(self.config.private.join(&a.path))
                .await
                .map_err(io)?;
            self.collection(MEDIA).delete_one(doc!{"_id":&a.id,"ownerUserId":&a.owner,"privateStorage":true,"storagePath":&a.path,"feedbackUpload":false,"diagnosticEventId":null}).await.map_err(storage)?;
        }
        Ok(())
    }
    /// Explicit maintenance entry only. No recurring worker runs during migration.
    pub async fn cleanup_contribution_uploads(&self) -> Result<()> {
        if self.config.cos.is_none() {
            return Ok(());
        }
        let filter = doc! {"storageBackend":"cos","privateStorage":true,"storagePath":{"$regex":"^contributions/images/"},
        "diagnosticEventId":null,"contributionExpiresAt":{"$lte":DateTime::now()},"status":{"$in":["pending","invalid"]}};
        let assets = self.collection(MEDIA);
        let mut cursor = assets.find(filter.clone()).await.map_err(storage)?;
        while cursor.advance().await.map_err(storage)? {
            let row: Document = cursor.deserialize_current().map_err(storage)?;
            let a = rows::asset(row)?;
            if !cos_image(&a) {
                continue;
            }
            let mut query = filter.clone();
            query.insert("_id", &a.id);
            query.insert("storagePath", &a.path);
            if assets
                .find_one_and_update(query.clone(), doc! {"$set":{"status":"invalid"}})
                .await
                .map_err(storage)?
                .is_some()
                && self.discard_contribution(&a).await.is_ok()
            {
                query.insert("status", "invalid");
                assets.delete_one(query).await.map_err(storage)?;
            }
        }
        Ok(())
    }
}
