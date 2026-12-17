use super::*;
use crate::evidence::date;
use chrono::Duration;
use mongodb::bson::Document;

fn unbound() -> Document {
    doc!{"feedbackUpload":true,"feedbackTicketId":null,"privateStorage":true,"storageBackend":null,
        "deletedAt":null,"status":"ready","diagnosticEventId":null,"diagnosticExpiresAt":null,
        "contributionRequestKey":null,"contributionKind":null,"contributionExpiresAt":null}
}
fn staged(id: &str) -> Document {
    doc!{"_id":id,"feedbackUpload":true,"status":"retiring","deletedAt":{"$ne":null}}
}
impl Storage {
    /// Requires the caller's active ticket transaction. A partial claim must abort that transaction.
    pub async fn bind_feedback(&self,tx: &mut ClientSession,actor: &str,ticket: &str,assets: &[Asset]) -> Result<()> {
        if assets.is_empty() { return Ok(()); }
        let now = Utc::now();
        let mut filter = unbound();
        filter.insert("_id",doc!{"$in":assets.iter().map(|a|a.id.clone()).collect::<Vec<_>>()});
        filter.insert("ownerUserId",actor);
        filter.insert("createdAt",doc!{"$gt":date(now-Duration::hours(24)),"$lte":date(now)});
        let changed = self.collection(MEDIA).update_many(filter,doc!{"$set":{"feedbackTicketId":ticket}})
            .session(tx).await.map_err(storage)?;
        if changed.modified_count!=assets.len() as u64 { return Err(status(400,"附件已失效或已使用，请重新上传")); }
        Ok(())
    }

    /// Ticket authorization and the message's attachment reference must be established by report.
    pub async fn feedback_bytes(&self,a: &Asset,author: &str,ticket: &str) -> Result<Vec<u8>> {
        if a.deleted.is_some() || a.status!="ready" || !a.feedback_path() || a.owner!=author
            || a.ticket.as_deref()!=Some(ticket) { return Err(missing()); }
        self.private_bytes(a).await
    }

    async fn exclusive(&self,tx: &mut ClientSession,a: &Asset,allow_missing: bool) -> Result<()> {
        if !a.feedback_path() || a.diagnostic_expires.is_some() || a.contribution_kind.is_some() ||
            a.contribution_expires.is_some() { return Err(Error::Storage); }
        let refs = doc!{"$or":[{"messages.images.id":&a.id},{"messages.files.id":&a.id},
            {"messages.images._id":&a.id},{"messages.files._id":&a.id}]};
        for (collection,filter) in [("feedback_tickets",refs),("operator_panel_contribution_submission",doc!{"mediaIds":&a.id})] {
            if self.collection(collection).find_one(filter).projection(doc!{"_id":1}).session(&mut *tx)
                .await.map_err(storage)?.is_some() { return Err(Error::Storage); }
        }
        if self.collection(MEDIA).count_documents(doc!{"storagePath":&a.path}).session(tx)
            .await.map_err(storage)?!=1 { return Err(Error::Storage); }
        let root = &self.config.private;
        if fs::canonicalize(root).await.map_err(io)?!=*root { return Err(Error::Storage); }
        match fs::symlink_metadata(root.join(&a.path)).await {
            Ok(m) if m.is_file() && m.len() as i64==a.size => Ok(()),
            Err(e) if allow_missing && e.kind()==std::io::ErrorKind::NotFound => Ok(()),
            _ => Err(Error::Storage),
        }
    }

    async fn stage_feedback(&self,tx: &mut ClientSession,a: &Asset,now: Time) -> Result<()> {
        self.exclusive(tx,a,false).await?;
        let filter = doc!{"_id":&a.id,"status":"ready","deletedAt":null,"storagePath":&a.path};
        let update = doc!{"$set":{"deletedAt":date(now),"status":"retiring"}};
        let result = self.collection(MEDIA).update_one(filter,update).session(tx).await.map_err(storage)?;
        if result.modified_count!=1 { return Err(Error::Storage); }
        Ok(())
    }
    /// Manual one-item operation, with no scheduler or startup hook.
    async fn retire_upload(&self,id: &str,now: Time,retry: bool) -> Result<()> {
        if id.trim().is_empty() || now>Utc::now() { return Err(Error::Storage); }
        let media = self.collection(MEDIA);
        let mut tx = self.db.client().start_session().await.map_err(storage)?;
        if !retry {
            tx.start_transaction().await.map_err(storage)?;
            let mut filter = unbound();
            filter.insert("_id",id);
            filter.insert("createdAt",doc!{"$lte":date(now-Duration::hours(24))});
            let a = rows::asset(media.find_one(filter).session(&mut tx).await.map_err(storage)?.ok_or_else(missing)?)?;
            self.stage_feedback(&mut tx,&a,now).await?;
            tx.commit_transaction().await.map_err(storage)?;
        }
        self.finish_upload(id,retry).await
    }
    async fn finish_upload(&self,id: &str,retry: bool) -> Result<()> {
        let media = self.collection(MEDIA);
        let mut tx = self.db.client().start_session().await.map_err(storage)?;
        let mut filter = staged(id);
        let a = rows::asset(media.find_one(filter.clone()).await.map_err(storage)?.ok_or_else(missing)?)?;
        filter.insert("storagePath",&a.path);
        self.exclusive(&mut tx,&a,retry).await?;
        self.remove_private(&a.path).await?;
        if media.delete_one(filter).await.map_err(storage)?.deleted_count!=1 { return Err(Error::Storage); }
        Ok(())
    }
}

const TICKETS: &str = "feedback_tickets";
const NOTICES: &str = "notifications";

fn eligible(action: &str,now: Time) -> Result<(&'static str,Document)> {
    let threshold = date(now-Duration::days(180));
    Ok(match action {
        "device" => (TICKETS,doc!{"source":null,"createdAt":{"$lte":date(now-Duration::days(30))},
            "$or":[{"clientInfo":{"$ne":null}},{"diagnostics":{"$ne":null}}]}),
        "ticket" => (TICKETS,doc!{"source":null,"status":{"$in":["RESOLVED","DISMISSED"]},"closedAt":{"$type":9},
            "$expr":{"$lte":[{"$dateAdd":{"startDate":"$closedAt","unit":"year","amount":1}},date(now)]}}),
        "upload" => {
            let mut filter = unbound();
            filter.insert("createdAt",doc!{"$lte":date(now-Duration::hours(24))});
            (MEDIA,filter)
        }
        "retry" => (MEDIA,doc!{"feedbackUpload":true,"status":"retiring","deletedAt":{"$ne":null}}),
        "notification" => (NOTICES,doc!{"$or":[{"createdAt":{"$lte":threshold}},{"events.createdAt":{"$lte":threshold}}]}),
        "unknownClosure" => (TICKETS,doc!{"source":null,"status":{"$in":["RESOLVED","DISMISSED"]},"closedAt":null}),
        "reviewedContribution" => ("operator_panel_contribution_submission",doc!{"$or":[
            {"status":{"$in":["accepted","reshoot","duplicate"]},"reviewedAt":{"$lte":threshold}},
            {"status":"withdrawn","withdrawnAt":{"$lte":threshold}}]}),
        "pendingDiagnostic" => (MEDIA,doc!{"diagnosticEventId":{"$ne":null},"status":"pending"}),
        _ => return Err(Error::Storage),
    })
}
fn documents<'a>(d: &'a Document,key: &str) -> Result<Vec<&'a Document>> {
    if !d.contains_key(key) { return Ok(vec![]); }
    d.get_array(key).map_err(storage)?.iter().map(|v|v.as_document().ok_or(Error::Storage)).collect()
}
impl Storage {
    async fn retire_notice(&self,tx: &mut ClientSession,filter: Document,now: Time) -> Result<()> {
        let notices = self.collection(NOTICES);
        let row = notices.find_one(filter.clone()).session(&mut *tx).await.map_err(storage)?.ok_or_else(missing)?;
        let cutoff = date(now-Duration::days(180));
        let mut kept = vec![];
        for e in documents(&row,"events")? {
            if *e.get_datetime("createdAt").map_err(storage)?>cutoff { kept.push(e.clone()); }
        }
        if *row.get_datetime("createdAt").map_err(storage)?<=cutoff {
            if !kept.is_empty() || notices.delete_one(filter).session(tx).await.map_err(storage)?.deleted_count!=1 {
                return Err(Error::Storage);
            }
        } else {
            if kept.is_empty() { return Err(Error::Storage); }
            let update = doc!{"$set":{"eventCount":kept.len() as i32,"events":kept}};
            if notices.update_one(filter,update).session(tx).await.map_err(storage)?.matched_count!=1 { return Err(Error::Storage); }
        }
        Ok(())
    }
    async fn retire_ticket(&self,tx: &mut ClientSession,id: &str,mut filter: Document,now: Time) -> Result<Vec<String>> {
        filter.extend(doc!{"visibility":{"$in":[null,"PRIVATE"]},"mergedIntoId":null,"mergedCount":{"$in":[null,0]}});
        let tickets = self.collection(TICKETS);
        let row = tickets.find_one(filter.clone()).session(&mut *tx).await.map_err(storage)?.ok_or_else(missing)?;
        let closed = *row.get_datetime("closedAt").map_err(storage)?;
        let end = Time::from_timestamp_millis(closed.timestamp_millis()).ok_or(Error::Storage)?;
        if closed<*row.get_datetime("createdAt").map_err(storage)? ||
            end.checked_add_months(chrono::Months::new(12)).is_none_or(|t|t>now) ||
            tickets.find_one(doc!{"mergedIntoId":id}).session(&mut *tx).await.map_err(storage)?.is_some() {
            return Err(Error::Storage);
        }
        let mut authors = vec![];
        for m in documents(&row,"messages")? {
            for k in ["images","files"] {
                for attachment in documents(m,k)? {
                    let key = attachment.get_str("_id").or_else(|_|attachment.get_str("id")).map_err(storage)?;
                    authors.push((key,m.get_str("authorUserId").map_err(storage)?));
                }
            }
        }
        let mut files = vec![];
        let mut cursor = self.collection(MEDIA).find(doc!{"feedbackTicketId":id}).session(&mut *tx).await.map_err(storage)?;
        while let Some(file) = cursor.next(&mut *tx).await {
            let a = rows::asset(file.map_err(storage)?)?;
            if !authors.contains(&(a.id.as_str(),a.owner.as_str())) { return Err(Error::Storage); }
            files.push(a);
        }
        if authors.len()!=files.len() || tickets.delete_one(filter).session(&mut *tx).await.map_err(storage)?.deleted_count!=1 {
            return Err(Error::Storage);
        }
        for a in &files { self.stage_feedback(tx,a,now).await?; }
        for (name,linked) in [("feedback_agent_reviews",doc!{"ticketId":id}),("feedback_workflow_events",doc!{"ticketId":id}),
            ("feedback_supports",doc!{"feedbackId":id}),(NOTICES,doc!{"refType":"FEEDBACK","refId":id})] {
            self.collection(name).delete_many(linked).session(&mut *tx).await.map_err(storage)?;
        }
        Ok(files.into_iter().map(|a|a.id).collect())
    }
    async fn retire(&self,action: &str,id: &str,now: Time) -> Result<()> {
        if id.trim().is_empty() || now>Utc::now() { return Err(Error::Storage); }
        if matches!(action,"upload"|"retry") { return self.retire_upload(id,now,action=="retry").await; }
        let (name,mut filter) = eligible(action,now)?;
        filter.insert("_id",user_id(id));
        let mut tx = self.db.client().start_session().await.map_err(storage)?;
        tx.start_transaction().await.map_err(storage)?;
        let mut files = vec![];
        match action {
            "device" => {
                let result = self.collection(name).update_one(filter,doc!{"$unset":{"clientInfo":"","diagnostics":""}})
                    .session(&mut tx).await.map_err(storage)?;
                if result.modified_count!=1 { return Err(Error::Storage); }
            }
            "notification" => self.retire_notice(&mut tx,filter,now).await?,
            "ticket" => files = self.retire_ticket(&mut tx,id,filter,now).await?,
            _ => return Err(Error::Storage),
        }
        tx.commit_transaction().await.map_err(storage)?;
        for file in files { self.finish_upload(&file,false).await?; }
        Ok(())
    }
}

/// Standalone manual command. Never use the HTTP server's configured database as a fallback.
pub async fn feedback_retention(args: &[String]) -> Result<String> {
    let required = |k|std::env::var(k).ok().filter(|s|!s.trim().is_empty()).ok_or(Error::Storage);
    let inspect = args.is_empty() || matches!(args,[mode] if mode=="inspect");
    if !inspect && !matches!(args,[mode,action] if mode=="apply" && matches!(action.as_str(),
        "device"|"notification"|"ticket"|"upload"|"retry")) { return Err(Error::Storage); }
    let database = required("RETENTION_EXPECTED_DATABASE")?;
    if matches!(database.as_str(),"local"|"admin"|"config") { return Err(Error::Storage); }
    let public = required("SHARE_MEDIA_DIR")?;
    let private = required("SHARE_PRIVATE_MEDIA_DIR")?;
    if !Path::new(&public).is_absolute() || !Path::new(&private).is_absolute() { return Err(Error::Storage); }
    let public = resolve(&public).map_err(storage)?;
    let root = resolve(&private).map_err(storage)?;
    if public.starts_with(&root) || root.starts_with(&public) ||
        (!inspect && (!root.is_dir() || root!=Path::new(&private))) { return Err(Error::Storage); }
    let id = if inspect { String::new() } else {
        let id = required("RETENTION_OBJECT_ID")?;
        if required("RETENTION_CONFIRM")?!=format!("reviewed:{database}:{}:{id}",args[1]) { return Err(Error::Storage); }
        id
    };
    let uri = required("RETENTION_HUB_MONGO_URI")?;
    let options = mongodb::options::ClientOptions::parse(uri.as_str()).await.map_err(storage)?;
    if options.default_database.as_deref()!=Some(&database) { return Err(Error::Storage); }
    let db = mongodb::Client::with_options(options).map_err(storage)?.database(&database);
    let now = Utc::now();
    if inspect {
        let mut counts = vec![];
        for op in ["device","ticket","upload","retry","notification","unknownClosure","reviewedContribution","pendingDiagnostic"] {
            let (collection,filter) = eligible(op,now)?;
            let n = db.collection::<Document>(collection).count_documents(filter).await.map_err(storage)?;
            counts.push(format!("{op}={n}"));
        }
        return Ok(format!("{{{}}}",counts.join(", ")));
    }
    let config = Config { private:root,avatar:public.clone(),xinzhi:public.clone(),portraits:public.clone(),public,cos:None };
    Storage {db,config}.retire(&args[1],&id,now).await?;
    Ok("Requested retention action completed.".into())
}
