use super::*;
use crate::media::rows::{asset, row};
use chrono::Duration;
use yuanhub_application::media::{self, Asset, Store as MediaStore};
const MEDIA: &str = "hub_media";
fn media_error(e: media::Error) -> Error {
    match e {
        media::Error::Status(n, m) => err(n as u16, "media", m),
        _ => storage(),
    }
}
fn expired() -> Error {
    bad(DIRECT_ERROR)
}
fn unavailable() -> Error {
    bad("沿用的截图已不可用，请重新上传")
}
fn pending(a: &Asset) -> Document {
    doc! {"_id":&a.id,"ownerUserId":&a.owner,"contributionRequestKey":&a.contribution_key,
    "contributionKind":&a.contribution_kind,"status":"pending","deletedAt":null,"contributionExpiresAt":{"$gt":DateTime::now()},
    "privateStorage":true,"storageBackend":"cos","storagePath":&a.path,"diagnosticEventId":null}
}
impl Catalogs {
    async fn open_entry(&self, v: &Value) -> Result<(Value, Value)> {
        let campaign = self.campaign(None).await?;
        if campaign.is_null() {
            return Err(rules::conflict("当前没有开放的征集"));
        }
        if !open(&campaign, Utc::now())? {
            return Err(rules::conflict("征集暂未开放或已结束"));
        }
        let e = entry(&campaign, v)?;
        if !array(&e["target_ids"]).contains(&v["target_id"]) {
            return Err(rules::conflict("这一项已从征集名单移除，请刷新"));
        }
        let id = s(&e["operator_id"]);
        let op = self
            .contrib_catalog(vec![id.into()])
            .await?
            .remove(id)
            .ok_or_else(|| missing("密探已从图鉴移除"))?;
        Ok((e.clone(), op["name"].clone()))
    }
    pub(super) async fn request_images(&self, c: &Contribution) -> Result<Value> {
        let v = &c.body;
        let id = submission_id(&c.user, v)?;
        let media = &self.contributions.media;
        if !media.direct_contributions() {
            return Err(rules::conflict(MODE_ERROR));
        }
        self.open_entry(v).await?;
        let files = array(&v["files"]);
        let mut seen = HashSet::new();
        if !(1..=4).contains(&files.len())
            || files
                .iter()
                .any(|x| !KINDS.contains(&s(&x["kind"])) || !seen.insert(s(&x["kind"])))
        {
            return Err(bad("请选择 1 至 4 张类别不同的截图"));
        }
        let expiry = Utc::now() + Duration::seconds(media.put_ttl().ok_or_else(storage)?);
        let key = upload_key(&id, v);
        let mut urls = vec![];
        let mut docs = vec![];
        for file in files {
            let mime = s(&file["mime"]);
            let size = file["size"].as_i64().unwrap_or(0);
            if !media::image(mime) || !(1..=MAX).contains(&size) {
                return Err(bad(IMAGE_ERROR));
            }
            let ext = if mime == "image/jpeg" {
                "jpg"
            } else {
                &mime[6..]
            };
            let id = Uuid::new_v4().to_string();
            let name = format!("{id}.{ext}");
            let mut a = media::new_asset(&c.user, &name, mime, size, ext, false);
            a.id = id;
            a.path = format!("contributions/images/{name}");
            a.private = true;
            a.backend = Some("cos".into());
            a.status = "pending".into();
            a.contribution_key = Some(key.clone());
            a.contribution_kind = Some(s(&file["kind"]).into());
            a.contribution_expires = Some(expiry + Duration::seconds(120));
            let url = media.sign_upload(&a, None, expiry).map_err(media_error)?;
            urls.push(json!({"asset_id":a.id,"kind":a.contribution_kind,"put_url":url,"headers":{"Content-Type":mime,"Content-Length":size.to_string(),"x-cos-forbid-overwrite":"true"}}));
            docs.push(row(&a));
        }
        self.rows(MEDIA).insert_many(docs).await.map_err(mongo)?;
        Ok(Value::Array(urls))
    }
    async fn owned_asset(&self, user: &str, id: &str) -> Result<Option<Asset>> {
        let mut q = owned(user);
        q.insert("_id", user_id(id));
        self.rows(MEDIA)
            .find_one(q)
            .await
            .map_err(mongo)?
            .map(asset)
            .transpose()
            .map_err(media_error)
    }
    async fn reused(&self, c: &Contribution) -> Result<Vec<String>> {
        let mut ids = vec![];
        for reuse in array(&c.body["reused_images"]) {
            let source = self
                .submission(s(&reuse["submission_id"]), Some(&c.user), None)
                .await?
                .ok_or_else(|| bad("只能沿用本人投稿里的截图"))?;
            if !retained(&source) {
                return Err(bad("截图已过保留期，请重新上传"));
            }
            if source["status"] == "withdrawn" {
                return Err(bad("撤回的投稿不能沿用截图"));
            }
            if source["entry"]["game"] != c.body["game"]
                || source["entry"]["operator_id"] != c.body["operator_id"]
            {
                return Err(bad("只能沿用同一游戏、同一密探的截图"));
            }
            let position = || bad("沿用截图的位置无效");
            let i = reuse["index"].as_u64().ok_or_else(position)? as usize;
            let id = source["media_ids"][i].as_str().ok_or_else(position)?;
            if reuse["kind"] != image_kind(&source, i) {
                return Err(bad("沿用截图的类别不匹配"));
            }
            if !self.retained_origin(&c.user, id).await? {
                return Err(unavailable());
            }
            let a = self
                .owned_asset(&c.user, id)
                .await?
                .ok_or_else(unavailable)?;
            if !self
                .contributions
                .media
                .contribution_exists(&a)
                .await
                .map_err(|e| {
                    if a.backend.is_none() {
                        unavailable()
                    } else {
                        media_error(e)
                    }
                })?
            {
                return Err(unavailable());
            }
            ids.push(id.into());
        }
        Ok(ids)
    }
    async fn direct_assets(&self, c: &Contribution, key: &str) -> Result<Vec<Asset>> {
        let mut uploaded = vec![];
        let mut seen = HashSet::new();
        for input in array(&c.body["uploaded_assets"]) {
            let id = s(&input["asset_id"]);
            if !seen.insert(id) {
                return Err(expired());
            }
            let a = self.owned_asset(&c.user, id).await?.ok_or_else(expired)?;
            if a.id != id
                || !a.private
                || a.kind() != "IMAGE"
                || a.deleted.is_some()
                || a.status != "pending"
                || a.backend.as_deref() != Some("cos")
                || a.diagnostic.is_some()
                || a.feedback
                || a.ticket.is_some()
                || !a.path.starts_with("contributions/images/")
                || !media::image(&a.mime)
                || a.contribution_key.as_deref() != Some(key)
                || a.contribution_kind.as_deref() != input["kind"].as_str()
                || a.contribution_expires.is_none_or(|t| t <= Utc::now())
            {
                return Err(expired());
            }
            uploaded.push(a)
        }
        let media = &self.contributions.media;
        for a in &uploaded {
            if !media
                .validate_contribution(a, &c.user)
                .await
                .map_err(media_error)?
            {
                if self
                    .rows(MEDIA)
                    .find_one_and_update(pending(a), doc! {"$set":{"status":"invalid"}})
                    .await
                    .map_err(mongo)?
                    .is_some()
                {
                    let _ = media.discard_contribution(a).await;
                }
                return Err(expired());
            }
        }
        Ok(uploaded)
    }
    pub(super) async fn submit_images(&self, c: &Contribution) -> Result<Value> {
        let v = &c.body;
        let user = &c.user;
        let direct = c.action == Action::Direct;
        let id = submission_id(user, v)?;
        let image_kinds = kinds(v, (!direct).then_some(c.files.len()))?;
        if let Some(saved) = self.submission(&id, Some(user), None).await? {
            return replay(&saved, v, &image_kinds);
        }
        validate_kinds(&image_kinds, array(&v["reused_images"]).len())?;
        let media = &self.contributions.media;
        if direct != media.direct_contributions() {
            return Err(rules::conflict(MODE_ERROR));
        }
        if c.files.iter().any(|f| {
            !media::image(&f.mime)
                || !(1..=MAX).contains(&(f.bytes.len() as i64))
                || !matches!(
                    f.name
                        .rsplit('.')
                        .next()
                        .unwrap_or_default()
                        .to_ascii_lowercase()
                        .as_str(),
                    "jpg" | "jpeg" | "png" | "webp"
                )
        }) {
            return Err(bad(IMAGE_ERROR));
        }
        validate(&v["cultivation"])?;
        let (e, name) = self.open_entry(v).await?;
        let mut ids = self.reused(c).await?;
        let mut uploaded = vec![];
        let mut started = false;
        let result:Result<Value>=async{
            let mut tx=if direct{
                uploaded=self.direct_assets(c,&upload_key(&id,v)).await?;
                Some(self.begin().await?)
            }else{
                for f in &c.files{
                    let file=media::Upload{name:&f.name,mime:&f.mime,bytes:&f.bytes};
                    let (mime,ext)=file.validate(self.contributions.max_size,false).map_err(media_error)?;
                    let mut a=media::new_asset(user,&f.name,mime,f.bytes.len() as i64,ext,false);
                    a.private=true;a.path=format!("{}.{ext}",a.id);
                    media.save(&a,&f.bytes,None).await.map_err(media_error)?;
                    uploaded.push(a);
                }
                None
            };
            let latest=self.campaign(tx.as_mut()).await?;
            if latest.is_null(){return Err(rules::conflict("征集名单已变更，请刷新"))}
            let now=Utc::now();
            if !open(&latest,now)?{return Err(rules::conflict("征集已结束"))}
            if !array(&latest["entries"]).contains(&e){return Err(rules::conflict("征集名单已变更，请刷新"))}
            if let Some(t)=tx.as_mut(){
                for a in &uploaded{
                    if self.rows(MEDIA).update_one(pending(a),doc!{"$set":{"status":"ready"}}).session(&mut *t).await.map_err(protect)?.matched_count!=1{return Err(expired())}
                }
            }
            ids.extend(uploaded.iter().map(|a|a.id.clone()));
            let submission=json!({"id":id,"owner_user_id":user,"entry":e,"operator_name":name,"target_id":v["target_id"],"suggested_ids":covered(v,&e),
                "cultivation":v["cultivation"],"media_ids":ids,"created_at":now,"image_kinds":image_kinds,"reused_images":v["reused_images"],
                "status":"pending","adopted_ids":[],"repeated_ids":[],"staff_repeated_ids":[],"version":0});
            let submissions=self.rows(SUBMISSIONS);
            let insert=submissions.insert_one(encode(&submission)?);
            started=true;
            if let Some(mut t)=tx{
                insert.session(&mut t).await.map_err(protect)?;
                t.commit_transaction().await.map_err(protect)?;
            }else{insert.await.map_err(mongo)?;}
            Ok(receipt(&submission))
        }.await;
        if let Err(e) = &result {
            let duplicate = e.1["code"] == "duplicate";
            if !direct && (!started || duplicate) {
                for a in &uploaded {
                    let _ = media.discard_contribution(a).await;
                }
            }
            if (direct || duplicate)
                && let Some(saved) = self.submission(&id, Some(user), None).await?
            {
                return replay(&saved, v, &image_kinds);
            }
        }
        result
    }
}
