// Dormant until exclusive scheduler ownership. No startup hook or HTTP route.
use super::*;
use crate::evidence::date;
use chrono::Duration;
use mongodb::bson::{Document,Bson};

const EVENTS: &str = "maayuan_diagnostic_events";
const TICKETS: &str = "feedback_tickets";
const SOURCE: &str = "maayuan_diagnostic";

impl Storage {
    async fn cleanup_asset(&self,a: Asset,now: Time) -> Result<()> {
        if !a.diagnostic_path() || a.diagnostic_expires.is_none_or(|t|t>now) { return Err(missing()); }
        let id = a.diagnostic.as_deref().ok_or_else(missing)?;
        let event = self.collection(EVENTS).find_one(doc!{"_id":id}).await.map_err(storage)?;
        let ticket = self.collection(TICKETS).find_one(doc!{"_id":format!("rpt_diag_{id}")}).await.map_err(storage)?;
        if event.is_none() && ticket.is_none() { return Err(missing()); }
        if let Some(e) = event {
            let referenced = e.get_str("manifestAssetId").ok()==Some(&a.id)
                || e.get_document("log").ok().and_then(|v|v.get_str("assetId").ok())==Some(&a.id)
                || e.get_array("images").is_ok_and(|images|images.iter().filter_map(Bson::as_document)
                    .any(|v|v.get_str("assetId").ok()==Some(&a.id)));
            if !referenced || e.get_str("userId").ok()!=Some(&a.owner) { return Err(missing()); }
        }
        if let Some(t) = ticket && (t.get_str("source").ok()!=Some(SOURCE) || t.get_str("reporterUserId").ok()!=Some(&a.owner)) {
            return Err(missing());
        }
        self.delete_diagnostic_file(&a).await?;
        let mut tx = self.db.client().start_session().await.map_err(storage)?;
        tx.start_transaction().await.map_err(storage)?;
        let filter = doc!{"_id":&a.id,"diagnosticEventId":id,"ownerUserId":&a.owner,"storagePath":&a.path,
            "diagnosticExpiresAt":{"$lte":date(now)}};
        if let Some(row) = self.collection(MEDIA).find_one_and_delete(filter).session(&mut tx).await.map_err(storage)? {
            let removed = rows::asset(row)?;
            if (removed.kind.as_deref()==Some("IMAGE") || removed.mime=="application/gzip")
                && !matches!(removed.status.as_str(),"missing"|"invalid") {
                self.collection("maayuan_diagnostic_storage").update_one(doc!{"_id":"images"},
                    doc!{"$inc":{"bytes":-removed.size}}).session(&mut tx).await.map_err(storage)?;
            }
            let reference = doc!{"$or":[{"id":&a.id},{"_id":&a.id}]};
            self.collection(TICKETS).update_many(doc!{"source":SOURCE},
                doc!{"$pull":{"messages.$[].images":reference.clone(),"messages.$[].files":reference}})
                .session(&mut tx).await.map_err(storage)?;
        }
        tx.commit_transaction().await.map_err(storage)
    }
    async fn expired_attachments(&self,event: &str,now: Time) -> Result<bool> {
        let mut rows = self.collection(MEDIA).find(doc!{"diagnosticEventId":event}).await.map_err(storage)?;
        while rows.advance().await.map_err(storage)? {
            let a = rows::asset(rows.deserialize_current().map_err(storage)?)?;
            if self.cleanup_asset(a,now).await.is_err() { return Ok(false); }
        }
        Ok(true)
    }
    pub async fn cleanup_diagnostics(&self,now: Time) -> Result<()> {
        if now>Utc::now() { return Err(Error::Storage); }
        let expired = doc!{"diagnosticEventId":{"$ne":null},"diagnosticExpiresAt":{"$lte":date(now)}};
        let mut assets = self.collection(MEDIA).find(expired).await.map_err(storage)?;
        while assets.advance().await.map_err(storage)? {
            let a = rows::asset(assets.deserialize_current().map_err(storage)?)?;
            if self.cleanup_asset(a,now).await.is_err() { tracing::warn!("diagnostic media cleanup will retry"); }
        }
        let cutoff = date(now-Duration::days(90));
        for name in [EVENTS,TICKETS] {
            let mut filter = doc!{"createdAt":{"$lte":cutoff}};
            if name==TICKETS { filter.insert("source",SOURCE); }
            let rows = self.collection(name);
            let mut cursor = rows.find(filter.clone()).projection(doc!{"_id":1}).await.map_err(storage)?;
            while cursor.advance().await.map_err(storage)? {
                let row: Document = cursor.deserialize_current().map_err(storage)?;
                let id = row.get_str("_id").map_err(storage)?;
                let event = if name==EVENTS {id} else {id.strip_prefix("rpt_diag_").unwrap_or(id)};
                if !self.expired_attachments(event,now).await? { continue; }
                filter.insert("_id",id);
                if name==EVENTS {
                    rows.delete_one(filter.clone()).await.map_err(storage)?;
                } else {
                    let mut tx = self.db.client().start_session().await.map_err(storage)?;
                    tx.start_transaction().await.map_err(storage)?;
                    for related in ["feedback_agent_reviews","feedback_workflow_events"] {
                        self.collection(related).delete_many(doc!{"ticketId":id}).session(&mut tx).await.map_err(storage)?;
                    }
                    if rows.delete_one(filter.clone()).session(&mut tx).await.map_err(storage)?.deleted_count!=1 { return Err(Error::Storage); }
                    tx.commit_transaction().await.map_err(storage)?;
                }
            }
        }
        if self.delete_diagnostic_orphans(now-Duration::hours(1)).await.is_err() {
            tracing::warn!("diagnostic orphan cleanup will retry");
        }
        Ok(())
    }
}
