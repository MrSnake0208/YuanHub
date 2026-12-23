use super::*;
use crate::beta_rows;
use yuanhub_application::{account::Cascade, beta::Status};

const LEASE: TimeDelta = TimeDelta::minutes(5);

pub(super) struct Claim {
    id: String,
    address: String,
    generation: Document,
}

impl Claim {
    fn filter(&self) -> Document {
        doc!{"_id":user_id(&self.id),"closure":&self.generation,
            "$expr":{"$and":[{"$lte":["$closure.deadline","$$NOW"]},{"$gt":["$closure.leaseUntil","$$NOW"]}]}}
    }
}

impl Lifecycle {
    pub async fn sweep(&self, paused: bool) {
        if self.scan(paused).await.is_err() { tracing::warn!(step="scan", "account closure will retry"); }
    }

    async fn scan(&self, paused: bool) -> Result<()> {
        let mut rows = self.identities().find(doc!{"closure.state":{"$in":["COOLING","CLOSING"]}})
            .projection(doc!{"password":0}).await.map_err(storage)?;
        while rows.advance().await.map_err(storage)? {
            let Ok(row) = rows.deserialize_current() else {
                tracing::warn!(step="decode", "account closure skipped");
                continue;
            };
            let Ok(user) = account(&row) else {
                tracing::warn!(step="identity", "account closure skipped");
                continue;
            };
            let mut step = "claim";
            if self.process(&row, &user.id, paused, &mut step).await.is_err() {
                tracing::warn!(user_id=%log_id(&user.id), step, "account closure will retry");
            }
        }
        Ok(())
    }

    async fn process(&self, row: &Document, id: &str, paused: bool, step: &mut &'static str) -> Result<()> {
        let s = state(row)?.ok_or(Error::Storage)?;
        let generation = row.get_document("closure").map_err(storage)?;
        if !s.closing && !s.revoked {
            *step = "revoke";
            self.revoke(id, generation).await?;
        }
        if paused || s.deadline > Utc::now() { return Ok(()); }
        *step = "claim";
        // A successful retry above changed the generation. Read it again before claiming.
        let Some(mut claim) = self.claim(id).await? else { return Ok(()); };
        *step = "profiles";
        for row in self.hub.work(false).await.map_err(storage)?.list(id).await.map_err(storage)? {
            self.renew(&mut claim).await?;
            self.hub.delete_all(id, &row.account).await.map_err(storage)?;
        }
        *step = "records";
        self.renew(&mut claim).await?;
        self.hub.clear_orphans(id).await.map_err(storage)?;
        self.detach_beta(id).await?;
        self.clear_user(id).await?;
        *step = "media";
        self.renew(&mut claim).await?;
        self.media.erase_owned(id).await.map_err(storage)?;
        *step = "contributions";
        self.renew(&mut claim).await?;
        self.anonymize(id).await?;
        *step = "receipt";
        self.renew(&mut claim).await?;
        let key = user_id(id);
        let requested = instant(&claim.generation, "requestedAt")?;
        self.hub.rows("account_closures").update_one(doc!{"_id":&key,"requestedAt":date(requested)},
            doc!{"$setOnInsert":{"completedAt":date(Utc::now())}}).upsert(true).await.map_err(storage)?;
        *step = "identity";
        if self.identities().delete_one(claim.filter()).await.map_err(storage)?.deleted_count != 1 {
            return Err(Error::Storage);
        }
        self.users.notify(claim.address, crate::mail::ClosureNotice::Completed);
        Ok(())
    }

    pub(super) async fn claim(&self, id: &str) -> Result<Option<Claim>> {
        if id.trim().is_empty() { return Err(Error::Storage); }
        let Some(row) = self.identities().find_one(doc!{"_id":user_id(id)}).await.map_err(storage)?
            else { return Ok(None); };
        if account(&row).map_err(storage)?.id != id { return Err(Error::Storage); }
        let Some(s) = state(&row)? else { return Ok(None); };
        if s.deadline > Utc::now() || !s.revoked { return Ok(None); }
        let prior = row.get_document("closure").map_err(storage)?;
        let mut due = vec![doc!{"$lte":["$closure.deadline","$$NOW"]}];
        if s.closing {
            if instant(prior, "leaseUntil")? > Utc::now() { return Ok(None); }
            due.push(doc!{"$lte":["$closure.leaseUntil","$$NOW"]});
        }
        if self.blocked(id).await? { return Err(Error::Storage); }
        let address = email(&row)?.into();
        let mut generation = prior.clone();
        generation.extend(doc!{"state":"CLOSING","leaseUntil":date(Utc::now()+LEASE),"lease":uuid::Uuid::new_v4().to_string()});
        let q = doc!{"_id":user_id(id),"closure":prior,"$expr":{"$and":due}};
        let result = self.identities().update_one(q, doc!{"$set":{"closure":&generation}}).await.map_err(storage)?;
        Ok((result.matched_count == 1).then(|| Claim { id:id.into(), address, generation }))
    }

    async fn renew(&self, claim: &mut Claim) -> Result<()> {
        let until = date(Utc::now()+LEASE);
        let update = doc!{"$set":{"closure.leaseUntil":until}};
        if self.identities().update_one(claim.filter(), update).await.map_err(storage)?.matched_count != 1 {
            return Err(Error::Storage);
        }
        claim.generation.insert("leaseUntil", until);
        Ok(())
    }

    async fn clear_user(&self, id: &str) -> Result<()> {
        for table in ["battle_drafts","battle_panel_drafts","battle_presets","star_loadout_preset_current",
            "hub_user_nav_preferences","hub_user_today_preferences","hub_beta_snapshot_entries","share_revocations",
            "notifications","feedback_supports","maayuan_diagnostic_receipts","open_api_upload_receipts",
            "operator_match_connection"] {
            self.hub.rows(table).delete_many(owned("userId",id)?).await.map_err(storage)?;
        }
        self.hub.rows("login_session").delete_many(owned("user",id)?).await.map_err(storage)?;
        self.hub.rows("integration_tokens").delete_many(owned("ownerUserId",id)?).await.map_err(storage)?;
        for table in ["operator_custom_spend_templates","recruitment_access_grants","account_closure_guards"] {
            self.hub.rows(table).delete_one(doc!{"_id":user_id(id)}).await.map_err(storage)?;
        }
        self.users.db.collection::<Document>("yuanhub_choices").delete_one(doc!{"_id":self.service.policy.owner(id)})
            .await.map_err(storage)?;
        Ok(())
    }

    async fn detach_beta(&self, id: &str) -> Result<()> {
        let entries = self.hub.rows("hub_beta_enrollments");
        let campaigns = self.hub.rows("hub_beta_campaign");
        let mut tx = self.hub.db.client().start_session().await.map_err(storage)?;
        tx.start_transaction().await.map_err(storage)?;
        let mut rows = entries.find(owned("userId",id)?).session(&mut tx).await.map_err(storage)?;
        while let Some(row) = rows.next(&mut tx).await {
            let mut e = beta_rows::enrollment(row.map_err(storage)?).map_err(storage)?;
            if e.user_id != id || e.campaign_id.trim().is_empty() { return Err(Error::Storage); }
            if e.status != Status::Active { continue; }
            let q = doc!{"_id":user_id(&e.campaign_id)};
            let row = campaigns.find_one(q.clone()).session(&mut tx).await.map_err(storage)?.ok_or(Error::Storage)?;
            let mut c = beta_rows::campaign(row).map_err(storage)?;
            if c.id != e.campaign_id { return Err(Error::Storage); }
            let now = Utc::now();
            c.release(now);
            c.detach(&mut e, now);
            c.check().map_err(storage)?;
            c.allocation_revision = c.allocation_revision.checked_add(1).ok_or(Error::Storage)?;
            c.updated_at = now;
            let counters: Document = beta_rows::campaign_row(&c).map_err(storage)?.into_iter()
                .filter(|(k, _)| matches!(k.as_str(), "allocationRevision" | "grantedCount" |
                    "reservedGrantedCount" | "reservedRemaining" | "releasedCount" | "releasedAt" | "updatedAt"))
                .collect();
            if campaigns.update_one(q, doc!{"$set":counters}).session(&mut tx).await.map_err(storage)?.matched_count != 1 {
                return Err(Error::Storage);
            }
        }
        entries.delete_many(owned("userId",id)?).session(&mut tx).await.map_err(storage)?;
        tx.commit_transaction().await.map_err(storage)
    }

    async fn anonymize(&self, id: &str) -> Result<()> {
        self.hub.rows("maayuan_diagnostic_events").delete_many(owned("userId",id)?).await.map_err(storage)?;
        // Accepted suggestions already have an independent catalog or event entry.
        for table in ["achievement_suggestions","activity_calendar_suggestions"] {
            self.hub.rows(table).delete_many(owned("submitterId",id)?).await.map_err(storage)?;
        }
        let submissions = self.hub.rows("operator_panel_contribution_submission");
        let mut adopted = owned("ownerUserId", id)?;
        adopted.insert("status","accepted");
        submissions.update_many(adopted, vec![doc!{"$project":{"_id":1,"entry":1,"targetId":1,
            "status":1,"adoptedIds":1,"reviewedCultivation":1,"version":1}}]).await.map_err(storage)?;
        submissions.delete_many(owned("ownerUserId",id)?).await.map_err(storage)?;

        let campaigns = self.hub.rows("operator_panel_contribution");
        let Some(row) = campaigns.find_one(doc!{"_id":"campaign"}).await.map_err(storage)? else { return Ok(()); };
        if !row.contains_key("confirmations") { return Ok(()); }
        let mut unset = Document::new();
        let version = match row.get("version") {
            Some(Bson::Int32(n)) => i64::from(*n),
            Some(Bson::Int64(n)) => *n,
            _ => return Err(Error::Storage),
        };
        let mut q = doc!{"_id":"campaign","version":version};
        for (key, value) in row.get_document("confirmations").map_err(storage)? {
            let item = value.as_document().ok_or(Error::Storage)?;
            if item.get_str("ownerUserId").ok() != Some(id) { continue; }
            if key.is_empty() || key.contains(['.','\0']) || key.starts_with('$') { return Err(Error::Storage); }
            let path = format!("confirmations.{key}");
            q.insert(format!("{path}.ownerUserId"),id);
            unset.insert(format!("{path}.ownerUserId"),"");
        }
        if !unset.is_empty() && campaigns.update_one(q,doc!{"$unset":unset,"$inc":{"version":1_i64}})
            .await.map_err(storage)?.matched_count != 1 { return Err(Error::Storage); }
        Ok(())
    }
}
