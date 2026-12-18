mod center;
mod read;
mod record;
use crate::{
    auth::user_id,
    evidence::date,
    media::{Storage, rows},
    report::Reports,
    store::Stores,
};
use async_trait::async_trait;
use chrono::{Duration, Utc};
use mongodb::{
    ClientSession, Collection, IndexModel,
    bson::{Bson, Document, doc},
    options::IndexOptions,
};
use serde_json::{Value, json};
use std::sync::Arc;
use yuanhub_application::{
    admin::{Authorization, Permission},
    diagnostics::*,
    media::{Asset, Upload},
    openapi::{OpenTokens, Owner},
    report::{self, Time},
};

const EVENTS: &str = "maayuan_diagnostic_events";
const ISSUES: &str = "maayuan_diagnostic_issues";
const RECEIPTS: &str = "maayuan_diagnostic_receipts";
const STORAGE: &str = "maayuan_diagnostic_storage";
const MEDIA: &str = "hub_media";
const TOKENS: &str = "open_api_token";
const RAW: Duration = Duration::days(30);
const RETENTION: Duration = Duration::days(90);
pub struct Diagnostics {
    db: mongodb::Database,
    redis: redis::aio::ConnectionManager,
    media: Arc<Storage>,
    auth: Arc<Authorization>,
    reports: Arc<Reports>,
    media_limit: usize,
}
impl Diagnostics {
    fn rows(&self, name: &str) -> Collection<Document> {
        self.db.collection(name)
    }
    pub async fn new(
        stores: &Stores,
        auth: Arc<Authorization>,
        reports: Arc<Reports>,
        auto: bool,
        media_limit: usize,
    ) -> std::result::Result<Self, &'static str> {
        let s = Self {
            db: stores.hub.clone(),
            redis: stores.redis.clone(),
            media: reports.media.clone(),
            auth,
            reports,
            media_limit,
        };
        if auto {
            let mut indexes = crate::store::Indexes::default();
            for (table, name, keys, unique) in [
                (EVENTS, "createdAt", doc! {"createdAt":1}, false),
                (EVENTS, "signatures", doc! {"signatures":1}, false),
                (ISSUES, "reason", doc! {"reason":1}, false),
                (
                    ISSUES,
                    "idx_diagnostic_status_seen",
                    doc! {"status":1,"lastSeenAt":-1},
                    false,
                ),
                (TOKENS, "userId", doc! {"userId":1}, false),
                (TOKENS, "accountId", doc! {"accountId":1}, false),
                (TOKENS, "token", doc! {"token":1}, true),
            ] {
                let opts = IndexOptions::builder()
                    .name(name.to_owned())
                    .unique(unique.then_some(true))
                    .build();
                indexes.add(table, IndexModel::builder().keys(keys).options(opts).build());
            }
            indexes.create(&s.db).await.map_err(|_| "cannot initialize diagnostic indexes")?;
        }
        Ok(s)
    }
}
#[async_trait]
impl OpenTokens for Diagnostics {
    async fn lookup(&self, secret: &str) -> Result<Option<Owner>> {
        let hash = format!("sha256:{}", crate::integration::digest(secret));
        let tokens = self.rows(TOKENS);
        let fields = doc! {"userId":1,"accountId":1,"scope":1};
        let row = match tokens
            .find_one(doc! {"token":&hash,"$expr":{"$eq":[{"$type":"$token"},"string"]}})
            .projection(fields.clone())
            .await
            .map_err(unavailable)?
        {
            Some(row) => row,
            None => {
                let Some(row) = tokens
                    .find_one(doc! {"token":{"$in":[hash,secret]},"$expr":{"$eq":[{"$type":"$token"},"string"]}})
                    .projection(fields)
                    .await
                    .map_err(unavailable)?
                else {
                    return Ok(None);
                };
                row
            }
        };
        let text = |k: &str| {
            row.get_str(k)
                .ok()
                .filter(|s| !s.trim().is_empty())
                .map(String::from)
                .ok_or_else(|| reject(401, "Invalid credential"))
        };
        // Diagnostic use has no required permission code, but a malformed credential is not a grant.
        if !row
            .get_array("scope")
            .is_ok_and(|v| v.iter().all(|c| matches!(c, Bson::Int32(_))))
        {
            return Err(reject(401, "Invalid credential"));
        }
        let connection = match row.get("_id") {
            Some(Bson::ObjectId(v)) => v.to_hex(),
            _ => text("_id")?,
        };
        Ok(Some(Owner {
            user: text("userId")?,
            account: text("accountId")?,
            connection,
        }))
    }
    async fn bound(&self, p: &Owner) -> Result<bool> {
        let row = self
            .rows("sub_accounts")
            .find_one(doc! {"userId":&p.user,"accountId":&p.account})
            .projection(doc! {"userId":1,"accountId":1,"name":1})
            .await
            .map_err(unavailable)?;
        Ok(row.is_some_and(|r| {
            r.get_str("name").is_ok()
                && r.get_str("userId").ok() == Some(&p.user)
                && r.get_str("accountId").ok() == Some(&p.account)
        }))
    }
}
fn media_failure(e: yuanhub_application::media::Error) -> Reject {
    use yuanhub_application::media::Error::Status;
    match e {
        Status(c @ (400 | 413), msg) => Reject(c as u16, msg, None),
        Status(503, msg) => reject(
            503,
            match msg.as_str() {
                "COS 图片元数据读取失败" => "COS 图片元数据读取失败",
                "COS 图片上传失败" => "COS 图片上传失败",
                "COS 图片删除失败" => "COS 图片删除失败",
                "COS 私有图片存储未启用" => "COS 私有图片存储未启用",
                _ => "COS 图片读取失败",
            },
        ),
        Status(500, _) => reject(500, "文件写入失败"),
        _ => unavailable(()),
    }
}
fn missing() -> Reject {
    reject(404, "Diagnostic event not found")
}
fn expired() -> Reject {
    reject(404, "Diagnostic upload expired")
}
fn id(d: &Document) -> Result<&str> {
    d.get_str("assetId").map_err(unavailable)
}
fn references(e: &Document) -> Result<Vec<(&Document, bool)>> {
    let mut refs = Vec::new();
    for v in e.get_array("images").map_err(unavailable)? {
        refs.push((v.as_document().ok_or_else(|| unavailable(()))?, false));
    }
    if let Ok(log) = e.get_document("log") {
        refs.push((log, true));
    }
    Ok(refs)
}
fn completed(e: &Document) -> Result<Value> {
    let mut out = json!({"status":"completed","images":[]});
    for (i, (r, log)) in references(e)?.into_iter().enumerate() {
        let status = r.get_str("status").unwrap_or("ready");
        if log {
            out["log"] = json!({"status":status});
        } else {
            out["images"]
                .as_array_mut()
                .ok_or_else(|| unavailable(()))?
                .push(json!({"index":i,"status":status}));
        }
    }
    Ok(out)
}
#[async_trait]
impl Intake for Diagnostics {
    fn direct(&self) -> bool {
        self.media.put_ttl().is_some()
    }
    async fn charge(&self, q: Quota) -> Result<()> {
        let retry: i64 = redis::Script::new(crate::scripts::DIAGNOSTIC_QUOTA)
            .key(q.keys.as_slice())
            .arg(q.args.as_slice())
            .invoke_async(&mut self.redis.clone())
            .await
            .map_err(unavailable)?;
        if retry > 0 {
            return Err(Reject(429, "Diagnostic quota exceeded".into(), Some(retry)));
        }
        Ok(())
    }
    async fn recorded(&self, id: &str, digest: &str) -> Result<bool> {
        let Some(row) = self.rows(RECEIPTS).find_one(doc! {"_id":id}).await.map_err(unavailable)? else {
            return Ok(false);
        };
        // Kotlin receipts only recorded the event ID. Never bind a retry to an unknown original.
        if row.contains_key("requestHash") && row.get_str("requestHash").ok() != Some(digest) {
            return Err(reject(409, "Diagnostic event conflict"));
        }
        Ok(true)
    }
    async fn persist(&self, p: &Owner, m: &Manifest, files: Payload, digest: &str) -> Result<Value> {
        let direct = matches!(files, Payload::Direct(..));
        let mut response = json!({"status":"accepted","event_id":m.event_id});
        if direct {
            response["uploads"] = json!([]);
        }
        let mut assets = Vec::new();
        let result = self.write(p, m, files, digest, &mut assets, &mut response).await;
        let Err(err) = result else {
            return Ok(response);
        };
        // Read after an ambiguous commit. Never delete bytes when ownership cannot be established.
        let event = self
            .rows(EVENTS)
            .find_one(doc! {"_id":&m.event_id})
            .await
            .map_err(unavailable)?;
        let mut referenced = vec![];
        if let Some(e) = &event {
            referenced.push(e.get_str("manifestAssetId").map_err(unavailable)?);
            for (r, _) in references(e)? {
                referenced.push(id(r)?);
            }
        }
        let mut own = !assets.is_empty()
            && event.as_ref().is_some_and(|e| {
                e.get_str("userId").ok() == Some(&p.user)
                    && e.get_str("accountId").ok() == Some(&p.account)
            });
        for a in &assets {
            if !referenced.contains(&a.id.as_str()) {
                own = false;
                if a.status == "ready" {
                    self.media
                        .delete_diagnostic_file(a)
                        .await
                        .map_err(unavailable)?;
                }
            }
        }
        if own {
            return Ok(response);
        }
        for ms in [0, 10, 30, 60] {
            if ms > 0 { tokio::time::sleep(std::time::Duration::from_millis(ms)).await; }
            if self.recorded(&m.event_id, digest).await? {
                let mut dup = json!({"status":"duplicate","event_id":m.event_id});
                if direct {
                    dup["uploads"] = json!([]);
                }
                return Ok(dup);
            }
        }
        Err(err)
    }
    async fn complete(&self, p: &Owner, event: &str) -> Result<Value> {
        let e = self.owned_event(p, event).await?;
        let pending = references(&e)?
            .into_iter()
            .filter(|(r, _)| r.get_str("status").ok() == Some("pending"))
            .collect::<Vec<_>>();
        if pending.is_empty() {
            return completed(&e);
        }
        let manifest = self
            .asset(e.get_str("manifestAssetId").map_err(unavailable)?)
            .await?
            .ok_or_else(|| reject(404, "Diagnostic manifest expired"))?;
        if !manifest.diagnostic_path()
            || manifest.mime != "application/json"
            || manifest.owner != p.user
            || manifest.diagnostic.as_deref() != Some(event)
            || manifest.deleted.is_some()
            || manifest.diagnostic_expires.is_none_or(|t| t <= Utc::now())
        {
            return Err(reject(404, "Diagnostic manifest not found"));
        }
        for (r, log) in pending {
            let key = id(r)?;
            let a = self.asset(key).await?;
            let status = match &a {
                None => "missing",
                Some(a) => {
                    if !a.diagnostic_path()
                        || a.backend.as_deref() != Some("cos")
                        || a.diagnostic.as_deref() != Some(event)
                        || a.owner != p.user
                        || a.mime
                            != if log {
                                "application/gzip"
                            } else {
                                "image/jpeg"
                            }
                    {
                        return Err(reject(
                            404,
                            if log {
                                "Diagnostic log not found"
                            } else {
                                "Diagnostic image not found"
                            },
                        ));
                    }
                    if a.deleted.is_some() || a.diagnostic_expires.is_none_or(|t| t <= Utc::now()) {
                        return Err(expired());
                    }
                    if a.status == "pending" {
                        self.media
                            .confirm_diagnostic(a)
                            .await
                            .map_err(media_failure)?
                    } else {
                        &a.status
                    }
                }
            };
            self.transition(p, event, key, a.as_ref(), status, log)
                .await?;
        }
        completed(&self.owned_event(p, event).await?)
    }
}
impl Diagnostics {
    async fn owned_event(&self, p: &Owner, event: &str) -> Result<Document> {
        self.rows(EVENTS).find_one(doc!{"_id":event,"userId":&p.user,"accountId":&p.account,"createdAt":{"$gt":date(Utc::now()-RAW)}})
            .await.map_err(unavailable)?.filter(|e|e.get_str("userId").ok()==Some(&p.user)&&e.get_str("accountId").ok()==Some(&p.account)).ok_or_else(missing)
    }
    async fn asset(&self, key: &str) -> Result<Option<Asset>> {
        self.rows(MEDIA)
            .find_one(doc! {"_id":user_id(key)})
            .await
            .map_err(unavailable)?
            .map(rows::asset)
            .transpose()
            .map_err(unavailable)
    }
    async fn transaction(&self) -> Result<ClientSession> {
        let mut tx = self
            .db
            .client()
            .start_session()
            .await
            .map_err(unavailable)?;
        tx.start_transaction().await.map_err(unavailable)?;
        Ok(tx)
    }
    async fn transition(
        &self,
        p: &Owner,
        event: &str,
        key: &str,
        a: Option<&Asset>,
        status: &str,
        log: bool,
    ) -> Result<()> {
        let mut tx = self.transaction().await?;
        let mut final_status = status.to_string();
        if let Some(a) = a
            && a.status == "pending"
        {
            let valid = doc! {"_id":key,"ownerUserId":&p.user,"diagnosticEventId":event,"deletedAt":null,"diagnosticExpiresAt":{"$gt":date(Utc::now())},
            "privateStorage":true,"storageBackend":"cos","storagePath":&a.path,"size":a.size};
            let mut pending = valid.clone();
            pending.insert("status", "pending");
            let changed = self
                .rows(MEDIA)
                .update_one(pending, doc! {"$set":{"status":status}})
                .session(&mut tx)
                .await
                .map_err(unavailable)?;
            if changed.matched_count == 0 {
                let current = self
                    .rows(MEDIA)
                    .find_one(valid)
                    .session(&mut tx)
                    .await
                    .map_err(unavailable)?
                    .ok_or_else(expired)?;
                final_status = current.get_str("status").map_err(unavailable)?.into();
                if final_status == "pending" {
                    return Err(expired());
                }
            } else if matches!(status, "invalid" | "missing") {
                self.rows(STORAGE)
                    .update_one(doc! {"_id":"images"}, doc! {"$inc":{"bytes":-a.size}})
                    .session(&mut tx)
                    .await
                    .map_err(unavailable)?;
            }
        }
        let (field, path) = if log {
            ("log.assetId", "log.status")
        } else {
            ("images.assetId", "images.$.status")
        };
        let filter = doc! {"_id":event,"userId":&p.user,"accountId":&p.account,(field):key,"createdAt":{"$gt":date(Utc::now()-RAW)}};
        if self
            .rows(EVENTS)
            .update_one(filter, doc! {"$set":{(path):final_status}})
            .session(&mut tx)
            .await
            .map_err(unavailable)?
            .matched_count
            != 1
        {
            return Err(reject(404, "Diagnostic event expired"));
        }
        tx.commit_transaction().await.map_err(unavailable)
    }
    async fn write(
        &self,
        p: &Owner,
        m: &Manifest,
        files: Payload,
        digest: &str,
        assets: &mut Vec<Asset>,
        response: &mut Value,
    ) -> Result<()> {
        let now = Utc::now();
        let mut tx = self.transaction().await?;
        let total = files.size();
        let mut reserved = true;
        if total > 0 {
            let budget = self.rows(STORAGE);
            budget.update_one(doc!{"_id":"images"},doc!{"$setOnInsert":{"bytes":0_i64}})
                .upsert(true).session(&mut tx).await.map_err(unavailable)?;
            reserved = budget
                .update_one(
                    doc! {"_id":"images","bytes":{"$lte":10_i64*1024*1024*1024-total}},
                    doc! {"$inc":{"bytes":total}},
                )
                .session(&mut tx)
                .await
                .map_err(unavailable)?
                .matched_count
                == 1;
        }
        let event = &m.event_id;
        let bytes = m.bytes()?;
        assets.push(
            self.media
                .store_diagnostic(
                    &mut tx,
                    &p.user,
                    event,
                    now + RETENTION,
                    self.media_limit,
                    Upload {
                        name: "manifest.json",
                        mime: "application/json",
                        bytes: &bytes,
                    },
                )
                .await
                .map_err(media_failure)?,
        );
        if !reserved {
            response["status"] = json!("accepted_without_images");
        } else {
            match files {
                Payload::Legacy(v) => {
                    for (i, bytes) in v.iter().enumerate() {
                        assets.push(
                            self.media
                                .store_diagnostic(
                                    &mut tx,
                                    &p.user,
                                    event,
                                    now + RAW,
                                    self.media_limit,
                                    Upload {
                                        name: &format!("diagnostic-{i}.jpg"),
                                        mime: "image/jpeg",
                                        bytes,
                                    },
                                )
                                .await
                                .map_err(media_failure)?,
                        );
                    }
                }
                Payload::Direct(images, log) => {
                    let ttl = self.media.put_ttl().ok_or_else(|| unavailable(()))?;
                    for (i, d) in images.iter().chain(&log).enumerate() {
                        let is_log = i == images.len();
                        let a = self
                            .media
                            .pending(&mut tx, &p.user, event, d.size, is_log, now + RAW)
                            .await
                            .map_err(unavailable)?;
                        let url = self
                            .media
                            .sign_upload(
                                &a,
                                Some(&d.content_md5),
                                Utc::now()
                                    .checked_add_signed(
                                        Duration::try_seconds(ttl)
                                            .ok_or_else(|| unavailable(()))?,
                                    )
                                    .ok_or_else(|| unavailable(()))?,
                            )
                            .map_err(|_| reject(503, "COS 图片签名失败"))?;
                        let headers = json!({"Content-Type":a.mime,"Content-MD5":d.content_md5,"Content-Length":d.size.to_string()});
                        if is_log {
                            response["log_upload"] = json!({"method":"PUT","url":url,"headers":headers,"expires_in":ttl});
                        } else {
                            response["uploads"].as_array_mut().ok_or_else(|| unavailable(()))?.push(json!({"index":i,"method":"PUT","url":url,"headers":headers,"expires_in":ttl}));
                        }
                        assets.push(a);
                    }
                }
            }
        }
        self.record(&mut tx, p, m, assets, now).await?;
        self.rows(RECEIPTS).insert_one(doc!{"_id":event,"requestHash":digest,
            "_class":"com.lhs.share.openapi.diagnostics.DiagnosticEventReceipt"})
            .session(&mut tx).await.map_err(unavailable)?;
        tx.commit_transaction().await.map_err(unavailable)
    }
}
