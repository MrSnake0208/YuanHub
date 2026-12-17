use crate::{admin::{LOGS,MongoAdmin,audit}, evidence::{code,date}};
use std::sync::Arc;
use async_trait::async_trait;
use chrono::{Local,NaiveDate,Utc};
use mongodb::{ClientSession,Collection,IndexModel,
    bson::{Bson,Document,doc,deserialize_from_document,serialize_to_document}};
use yuanhub_application::changelog::*;

pub struct PendingMedia;
impl Media for PendingMedia {
    fn resolve(&self,_:&str,_:&str,_:bool,field:&str) -> Result<String> { Err(invalid(field,"图片不可用")) }
    fn publish(&self,_:&Revision) -> Result<()> { Err(invalid("body","图片不可用")) }
}

fn storage<E>(_: E) -> Error { Error::Storage }
fn string(d: &Document,k: &str) -> Result<String> { d.get_str(k).map(String::from).map_err(storage) }
fn number(d: &Document,k: &str) -> Result<i64> {
    match d.get(k) {
        Some(Bson::Int64(v)) => Ok(*v),
        Some(Bson::Int32(v)) => Ok((*v).into()),
        _ => Err(Error::Storage),
    }
}
fn time(d: &Document,k: &str) -> Result<Time> {
    Time::from_timestamp_millis(d.get_datetime(k).map_err(storage)?.timestamp_millis()).ok_or(Error::Storage)
}
fn optional<T>(d: &Document,k: &str, read: impl FnOnce(&Document,&str)->Result<T>) -> Result<Option<T>> {
    match d.get(k) { None|Some(Bson::Null) => Ok(None), _ => read(d,k).map(Some) }
}

// Spring DateToLocalDateConverter uses the JVM default zone. Publication fallback uses Shanghai.
fn calendar(d: &Document,k: &str) -> Result<NaiveDate> {
    match d.get(k) {
        Some(Bson::DateTime(_)) => Ok(time(d,k)?.with_timezone(&Local).date_naive()),
        Some(Bson::String(v)) => v.parse().map_err(storage),
        _ => Err(Error::Storage),
    }
}

fn revision(d: &Document) -> Result<Revision> {
    Ok(Revision {
        number:number(d,"revision")?, title:string(d,"title")?, label:string(d,"versionLabel")?,
        body:deserialize_from_document(d.get_document("body").map_err(storage)?.clone()).map_err(storage)?,
        media:d.get_array("mediaIds").map_err(storage)?.iter()
            .map(|b|b.as_str().map(String::from).ok_or(Error::Storage)).collect::<Result<_>>()?,
        author:string(d,"authoredBy")?, date:optional(d,"releaseDate",calendar)?,
        notify:optional(d,"notify",|d,k|d.get_bool(k).map_err(storage))?.unwrap_or(true),
    })
}

fn decode(d: Document) -> Result<Entry> {
    let working = optional(&d,"workingRevision",|d,k| {
        let w = d.get_document(k).map_err(storage)?;
        Ok(Working {
            revision:revision(w)?,review:match w.get_str("state").map_err(storage)? {
                "DRAFT"=>false,"IN_REVIEW"=>true,_=>return Err(Error::Storage),
            },
            updated_by:string(w,"updatedBy")?,updated_at:time(w,"updatedAt")?,
            submitted_by:optional(w,"submittedBy",string)?,submitted_at:optional(w,"submittedAt",time)?,
            rejected_by:optional(w,"rejectedBy",string)?,rejected_at:optional(w,"rejectedAt",time)?,
            reason:optional(w,"rejectionReason",string)?,
        })
    })?;
    let published = optional(&d,"publishedRevision",|d,k| {
        let p = d.get_document(k).map_err(storage)?;
        Ok(Published {
            revision:revision(p)?,submitted_by:string(p,"submittedBy")?,submitted_at:time(p,"submittedAt")?,
            approved_by:string(p,"approvedBy")?,published_at:time(p,"publishedAt")?,
        })
    })?;
    Ok(Entry {
        id:string(&d,"_id")?,version:optional(&d,"version",number)?.unwrap_or(0),
        created_by:string(&d,"createdBy")?,created_at:time(&d,"createdAt")?,
        updated_by:string(&d,"updatedBy")?,updated_at:time(&d,"updatedAt")?,
        withdrawn_by:optional(&d,"withdrawnBy",string)?,withdrawn_at:optional(&d,"withdrawnAt",time)?,
        working,published,
    })
}

fn encode_revision(r: &Revision) -> Result<Document> {
    let mut body = serialize_to_document(&r.body).map_err(storage)?;
    // Jackson materializes small integral map values as Integer.
    fn integers(v: &mut Bson) {
        match v {
            Bson::Int64(n) => if let Ok(i) = i32::try_from(*n) { *v = Bson::Int32(i); },
            Bson::Array(a) => a.iter_mut().for_each(integers),
            Bson::Document(d) => d.iter_mut().for_each(|(_,v)|integers(v)),
            _ => {}
        }
    }
    body.iter_mut().for_each(|(_,v)|integers(v));
    let mut d = doc!{"revision":r.number,"title":&r.title,"versionLabel":&r.label,"body":body,
        "mediaIds":r.media.clone(),"authoredBy":&r.author,"notify":r.notify};
    if let Some(day) = r.date { d.insert("releaseDate",day.to_string()); }
    Ok(d)
}

fn encode(e: &Entry) -> Result<Document> {
    let mut row = doc!{"_id":&e.id,"createdBy":&e.created_by,"createdAt":date(e.created_at),
        "updatedBy":&e.updated_by,"updatedAt":date(e.updated_at),"version":e.version,
        "_class":"com.lhs.share.hub.repository.entity.ChangelogEntry"};
    if let Some(w) = &e.working {
        let mut d = encode_revision(&w.revision)?;
        d.insert("state",if w.review {"IN_REVIEW"} else {"DRAFT"});
        d.insert("updatedBy",&w.updated_by);
        d.insert("updatedAt",date(w.updated_at));
        if let Some(v) = &w.submitted_by { d.insert("submittedBy",v); }
        if let Some(v) = w.submitted_at { d.insert("submittedAt",date(v)); }
        if let Some(v) = &w.reason { d.insert("rejectionReason",v); }
        if let Some(v) = &w.rejected_by { d.insert("rejectedBy",v); }
        if let Some(v) = w.rejected_at { d.insert("rejectedAt",date(v)); }
        row.insert("workingRevision",d);
    }
    if let Some(p) = &e.published {
        let mut d = encode_revision(&p.revision)?;
        d.insert("submittedBy",&p.submitted_by);
        d.insert("submittedAt",date(p.submitted_at));
        d.insert("approvedBy",&p.approved_by);
        d.insert("publishedAt",date(p.published_at));
        row.insert("publishedRevision",d);
    }
    if let Some(v) = e.withdrawn_at { row.insert("withdrawnAt",date(v)); }
    if let Some(v) = &e.withdrawn_by { row.insert("withdrawnBy",v); }
    Ok(row)
}

fn public_filter(notify: bool) -> Document {
    let exclude = if notify { vec![false] } else { vec![] };
    doc!{"publishedRevision":{"$ne":null},"withdrawnAt":null,"publishedRevision.notify":{"$nin":exclude}}
}

pub struct Changelog {
    admin: Arc<MongoAdmin>,
    rows: Collection<Document>,
}

impl Changelog {
    pub async fn new(admin: Arc<MongoAdmin>, auto: bool) -> std::result::Result<Self,&'static str> {
        let rows = admin.collection("changelog_entries");
        if auto {
            rows.create_index(IndexModel::builder().keys(doc!{"publishedRevision.publishedAt":1}).build())
                .await.map_err(|_|"cannot initialize changelog index")?;
        }
        Ok(Self { admin,rows })
    }

    async fn edit(&self, tx: &mut ClientSession, id: &str, edit: Edit<'_>) -> Result<Entry> {
        let roles = self.admin.active_transaction_roles(tx,edit.actor()).await.map_err(storage)?;
        edit.authorize(&roles)?;
        let previous = if edit.create() { None } else {
            self.rows.find_one(doc!{"_id":id}).session(&mut *tx).await.map_err(storage)?.map(decode).transpose()?
        };
        let version = previous.as_ref().map(|e|e.version);
        let (entry,action) = edit.apply(id,previous,&roles)?;
        let row = encode(&entry)?;
        if let Some(expected) = version {
            let updated = self.rows.replace_one(doc!{"_id":id,"version":expected},row).session(&mut *tx).await
                .map_err(|e|if code(&e)==Some(112) {conflict()} else {Error::Storage})?;
            if updated.matched_count != 1 { return Err(conflict()); }
        } else {
            self.rows.insert_one(row).session(&mut *tx).await.map_err(storage)?;
        }
        if let Some(action) = action {
            let mut log = audit(&entry.updated_by,action,id,doc!{},doc!{},Utc::now());
            log.remove("before");
            log.remove("after");
            self.admin.collection(LOGS).insert_one(log).session(tx).await.map_err(storage)?;
        }
        Ok(entry)
    }
}

#[async_trait]
impl Store for Changelog {
    async fn write(&self, id: &str, edit: Edit<'_>) -> Result<Entry> {
        let mut tx = self.admin.db.client().start_session().await.map_err(storage)?;
        tx.start_transaction().await.map_err(storage)?;
        match self.edit(&mut tx,id,edit).await {
            Ok(entry) => { tx.commit_transaction().await.map_err(storage)?; Ok(entry) }
            Err(e) => { let _ = tx.abort_transaction().await; Err(e) }
        }
    }

    async fn release(&self, entry: &Entry, label: &str) -> Result<bool> {
        let labels = [label,label.trim_start_matches('v')];
        let query = doc!{"$or":[{"workingRevision.versionLabel":{"$in":labels.to_vec()}},
            {"publishedRevision.versionLabel":{"$in":labels.to_vec()}}]};
        if self.rows.find_one(query).projection(doc!{"_id":1}).await.map_err(storage)?.is_some() { return Ok(false); }
        match self.rows.insert_one(encode(entry)?).await {
            Ok(_) => Ok(true),
            Err(e) if matches!(code(&e),Some(11000 | 11001 | 12582)) => Ok(false),
            Err(_) => Err(Error::Storage),
        }
    }

    async fn page(&self, offset: u64, size: i32, public: Option<bool>) -> Result<Page> {
        let filter = public.map(public_filter).unwrap_or_default();
        let mut rows = if public.is_some() {
            self.rows.aggregate([
                doc!{"$match":filter.clone()},
                doc!{"$addFields":{"sortReleaseDate":{"$ifNull":["$publishedRevision.releaseDate",
                    {"$dateToString":{"date":"$publishedRevision.publishedAt","format":"%Y-%m-%d","timezone":"Asia/Shanghai"}}]}}},
                doc!{"$sort":{"sortReleaseDate":-1,"publishedRevision.publishedAt":-1,"_id":-1}},
                doc!{"$skip":offset as i64},doc!{"$limit":size},
            ]).await.map_err(storage)?
        } else {
            self.rows.find(doc!{}).sort(doc!{"updatedAt":-1}).skip(offset).limit(i64::from(size)).await.map_err(storage)?
        };
        let mut entries = vec![];
        while rows.advance().await.map_err(storage)? {
            entries.push(decode(rows.deserialize_current().map_err(storage)?)?);
        }
        let total = if public.is_none() && entries.len()<size as usize && (offset==0 || !entries.is_empty()) {
            offset + entries.len() as u64
        } else { self.rows.count_documents(filter).await.map_err(storage)? };
        Ok(Page { entries,total })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bson_dates_and_default_notify() {
        let now = "2026-02-01T16:00:00Z".parse().unwrap();
        let mut d = doc!{"_id":"chg_test","createdBy":"a","createdAt":date(now),"updatedBy":"a","updatedAt":date(now),
            "publishedRevision":{"revision":1_i64,"title":"t","versionLabel":"v","body":{"type":"doc"},"mediaIds":[],
                "authoredBy":"a","submittedBy":"a","submittedAt":date(now),"approvedBy":"b","publishedAt":date(now)}};
        let entry = decode(d.clone()).unwrap();
        assert_eq!(entry.draft_day().to_string(),"2026-02-02");
        assert!(entry.published.unwrap().revision.notify);
        d.get_document_mut("publishedRevision").unwrap().insert("releaseDate",date(now));
        let row = encode(&decode(d).unwrap()).unwrap();
        let iso = row.get_document("publishedRevision").unwrap().get_str("releaseDate").unwrap();
        assert_eq!(iso,now.with_timezone(&Local).date_naive().to_string());
        assert_eq!(decode(row).unwrap().draft_day(),now.with_timezone(&Local).date_naive());
    }
}

#[cfg(test)]
mod contract {
    use super::*;
    use serde_json::json;

    #[test]
    fn release_body_round_trip_and_unavailable_media() {
        let request: Release = serde_json::from_value(json!({"versionLabel":"1.2.3",
            "sections":[{"label":"更新","items":[{"module":"示例","text":"说明"}]}]})).unwrap();
        let entry = request.draft(Time::UNIX_EPOCH,&PendingMedia).unwrap();
        let row = encode(&entry).unwrap();
        assert_eq!(row.get_i64("version").unwrap(),0);
        let decoded = decode(row).unwrap();
        assert_eq!(decoded.working.unwrap().revision.body,entry.working.unwrap().revision.body);
        let draft = Draft { title:"t".into(),label:"v".into(),date:None,notify:None,
            body:json!({"type":"doc","content":[{"type":"image","attrs":{"src":"unused","media_id":"m"}}]}) };
        assert!(matches!(Entry::create("id".into(),"a",Time::UNIX_EPOCH,draft,&PendingMedia),
            Err(Error::Api(422,"schema_validation_failed",_,Some(path))) if path=="body.content[0].attrs.media_id"));
    }
}
