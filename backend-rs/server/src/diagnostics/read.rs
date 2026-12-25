use super::center::ReadTarget;
use super::*;
use report::{Download, Error, err, storage};
use std::io::Read;
use yuanhub_application::{integration::external, media};
type R<T> = report::Result<T>;
fn absent() -> Error {
    err(404, "诊断附件已过期")
}
fn file_error(e: media::Error) -> Error {
    match e {
        media::Error::Status(c, m) => external(
            c as u16,
            if c == 404 {
                "feedback_attachment_not_found"
            } else {
                "integration_request_failed"
            },
            m,
        ),
        _ => Error::Storage,
    }
}
pub(super) fn time(d: &Document, k: &str) -> R<Time> {
    Time::from_timestamp_millis(d.get_datetime(k).map_err(storage)?.timestamp_millis())
        .ok_or(Error::Storage)
}
pub(super) fn summary(d: &Document, admin: bool) -> R<Value> {
    let s: report::DiagnosticReport = mongodb::bson::deserialize_from_document(
        d.get_document("summary").map_err(storage)?.clone(),
    )
    .map_err(storage)?;
    let mut v = json!(s);
    if !admin {
        for i in v["issues"].as_array_mut().into_iter().flatten() {
            i.as_object_mut().ok_or(Error::Storage)?.shift_remove("node");
        }
    }
    Ok(v)
}
fn expired_asset(e: &Document, a: &Asset, manifest: bool) -> bool {
    let now = Utc::now();
    a.deleted.is_some()
        || a.diagnostic_expires.is_none_or(|t| t <= now)
        || !manifest && time(e, "createdAt").map_or(true, |t| t <= now - RAW)
}
fn readable(e: &Document, a: &Asset, manifest: bool) -> bool {
    a.diagnostic_path()
        && !a.owner.trim().is_empty()
        && e.get_str("userId").ok() == Some(&a.owner)
        && a.diagnostic.as_deref() == e.get_str("_id").ok()
        && !expired_asset(e, a, manifest)
        && a.status == "ready"
}
fn sanitize(v: &mut Value) -> R<()> {
    let obj = v.as_object_mut().ok_or(Error::Storage)?;
    obj.shift_remove("trace");
    obj.shift_remove("bag_cells");
    for (key, fields) in [
        ("issues", &["node"][..]),
        ("images", &["trace_index", "node_roi"][..]),
    ] {
        if let Some(items) = obj.get_mut(key) {
            for item in items.as_array_mut().ok_or(Error::Storage)? {
                let item = item.as_object_mut().ok_or(Error::Storage)?;
                for &field in fields {
                    item.shift_remove(field);
                }
            }
        }
    }
    Ok(())
}
fn decimal(b: Option<&Bson>) -> R<Value> {
    match b {
        None | Some(Bson::Null) => Ok(Value::Null),
        Some(Bson::String(s)) => serde_json::from_str::<Value>(s)
            .map_err(storage)
            .and_then(|n| {
                if n.is_number() {
                    Ok(n)
                } else {
                    Err(Error::Storage)
                }
            }),
        Some(Bson::Decimal128(v)) => serde_json::from_str(&v.to_string()).map_err(storage),
        Some(n @ (Bson::Double(_) | Bson::Int32(_) | Bson::Int64(_))) => Ok(json!(n)),
        _ => Err(Error::Storage),
    }
}
fn documents<'a>(d: &'a Document, k: &str) -> R<Vec<&'a Document>> {
    if !d.contains_key(k) {
        return Ok(vec![]);
    }
    d.get_array(k)
        .map_err(storage)?
        .iter()
        .map(|b| b.as_document().ok_or(Error::Storage))
        .collect()
}
fn evidence(e: &Document, v: &mut Value) -> R<()> {
    let mut trace = vec![];
    for t in documents(e, "trace")? {
        trace.push(json!({"kind":t.get("kind"),"node":t.get("node"),"stage":t.get("stage"),"hit":t.get("hit"),"n":t.get("n"),
            "t":t.get("t"),"dt":t.get("dt"),"algo":t.get("algo"),"score":decimal(t.get("score"))?,"box":t.get("box"),"text":t.get("text")}));
    }
    v["trace"] = Value::Array(trace);
    let mut cells = vec![];
    for c in documents(e, "bagCells")? {
        let mut readings = vec![];
        for r in documents(c, "readings")? {
            let mut reading = json!({"image_index":r.get("imageIndex"),"count_box":r.get("countBox"),"count":r.get("count"),"raw":r.get("raw"),
                "score":decimal(r.get("score"))?,"source":r.get("source")});
            if let Some(n) = r.get("threshold") {
                reading["threshold"] = json!(n);
            }
            readings.push(reading);
        }
        cells.push(json!({"entity_type":c.get("entityType"),"entity_id":c.get("entityId"),"chosen":c.get("chosen"),"reasons":c.get("reasons"),"readings":readings}));
    }
    if !cells.is_empty() {
        v["bag_cells"] = Value::Array(cells);
    }
    Ok(())
}
fn decode_log(bytes: &[u8]) -> R<String> {
    let invalid = || err(404, "诊断日志不存在或不可用");
    const MAX: usize = 16 * 1024 * 1024;
    if bytes.is_empty() || bytes.len() > LOG_LIMIT as usize {
        return Err(invalid());
    }
    let mut text = vec![];
    flate2::read::MultiGzDecoder::new(bytes)
        .take(MAX as u64 + 1)
        .read_to_end(&mut text)
        .map_err(|_| invalid())?;
    if text.len() > MAX {
        return Err(invalid());
    }
    String::from_utf8(text).map_err(|_| invalid())
}

#[test]
fn diagnostic_gzip_and_truncated_trailer() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let bytes = STANDARD.decode("H4sIAAAAAAAC/8tIzcnJBwCGphA2BQAAAA==").unwrap();
    assert_eq!(decode_log(&bytes).unwrap(), "hello");
    assert!(matches!(decode_log(&bytes[..bytes.len() - 4]), Err(Error::Business(404, _))));
}
impl Diagnostics {
    async fn retained(&self, id: &str, owner: Option<&str>, image: bool) -> R<Document> {
        let e = self
            .rows(EVENTS)
            .find_one(doc! {"_id":id})
            .await
            .map_err(storage)?
            .ok_or_else(|| err(404, "诊断事件不存在或已过期"))?;
        if owner.is_some() {
            let feature = e.get_document("summary").map_err(storage)?.get_str("feature").map_err(storage)?;
            let target = if image { ReadTarget::Image(feature) } else { ReadTarget::Event(feature) };
            target.check(owner, self.auth.super_admin_user_ids()).await?;
        }
        if time(&e, "createdAt")? <= Utc::now() - RETENTION {
            return Err(err(404, "诊断事件已过期"));
        }
        Ok(e)
    }
    async fn manifest(&self, e: &Document) -> R<(Asset, Vec<u8>)> {
        let a = self
            .asset(e.get_str("manifestAssetId").map_err(storage)?)
            .await
            .map_err(storage)?
            .ok_or_else(absent)?;
        if !readable(e, &a, true) || a.mime != "application/json" || a.backend.is_some() {
            return Err(absent());
        }
        let bytes = self
            .media
            .diagnostic_bytes(&a, &a.owner, e.get_str("_id").map_err(storage)?, None)
            .await
            .map_err(file_error)?;
        Ok((a, bytes))
    }
    pub(super) async fn event_view(&self, id: &str, owner: Option<&str>) -> R<Value> {
        let e = self.retained(id, owner, false).await?;
        let admin = owner.is_none();
        let mut manifest: Value =
            serde_json::from_slice(&self.manifest(&e).await?.1).map_err(storage)?;
        if !admin {
            sanitize(&mut manifest)?;
        }
        let mut images = vec![];
        let mut log = None;
        for (r, is_log) in references(&e).map_err(storage)? {
            if is_log && !admin {
                continue;
            }
            let asset = r.get_str("assetId").map_err(storage)?;
            let stored = self.asset(asset).await.map_err(storage)?;
            let expired = stored.as_ref().is_none_or(|a| {
                expired_asset(&e, a, false)
                    || a.owner != e.get_str("userId").unwrap_or_default()
                    || a.diagnostic.as_deref() != Some(id)
            });
            let status = stored
                .as_ref()
                .map(|a| a.status.as_str())
                .unwrap_or_else(|| r.get_str("status").unwrap_or("ready"));
            if is_log {
                log = Some(
                    json!({"asset_id":asset,"status":status,"size":r.get("size"),"expired":expired}),
                );
                continue;
            }
            let operator = r
                .get_str("operatorId")
                .ok()
                .or_else(|| manifest["images"][images.len()]["operator_id"].as_str());
            let mut item = json!({"asset_id":asset,"role":r.get("role"),"issue_index":r.get("issueIndex"),"expired":expired,
                "status":status,"operator_id":operator});
            if admin {
                if let Some(i) = r.get("traceIndex") {
                    item["trace_index"] = json!(i);
                }
                if let Some(roi) = r.get("nodeRoi") {
                    item["node_roi"] = json!(roi);
                }
            }
            images.push(item);
        }
        let mut out = json!({"id":id,"created_at":time(&e,"createdAt")?,"summary":summary(&e,admin)?,"manifest":manifest,"images":images});
        if admin {
            evidence(&e, &mut out)?;
            if let Some(log) = log {
                out["log"] = log;
            }
        }
        Ok(out)
    }
    pub(super) async fn download(
        &self,
        event: &str,
        key: &str,
        actor: Option<&str>,
    ) -> R<Download> {
        let e = self.retained(event, actor, true).await?;
        let manifest = e.get_str("manifestAssetId").map_err(storage)? == key;
        if let Some(user) = actor {
            if manifest {
                self.require_access(user).await?;
            }
            if !self.reports.external {
                return Err(Error::Disabled("externalAnalysis"));
            }
        }
        let (a, bytes) = if manifest {
            self.manifest(&e).await?
        } else {
            let i = documents(&e, "images")?
                .iter()
                .position(|d| d.get_str("assetId").ok() == Some(key))
                .ok_or_else(|| err(404, "诊断附件不存在"))?;
            let a = self.asset(key).await.map_err(storage)?.ok_or_else(absent)?;
            if !readable(&e, &a, false) || a.kind() != "IMAGE" {
                return Err(absent());
            }
            let bytes = if a.backend.is_some() {
                let m: Value =
                    serde_json::from_slice(&self.manifest(&e).await?.1).map_err(storage)?;
                let roi = &m["images"][i]["roi"];
                let invalid = || err(422, "诊断图片信息无效");
                if roi.as_array().is_none_or(|v| v.len() != 4) {
                    return Err(invalid());
                }
                let dimensions = (
                    roi[2].as_u64().ok_or_else(invalid)? as usize,
                    roi[3].as_u64().ok_or_else(invalid)? as usize,
                );
                self.media
                    .diagnostic_bytes(&a, &a.owner, event, Some(dimensions))
                    .await
            } else {
                self.media.report_diagnostic(&a, &a.owner, event).await
            }
            .map_err(file_error)?;
            (a, bytes)
        };
        Ok(Download {
            bytes,
            name: a.name,
            mime: a.mime,
        })
    }
    pub(super) async fn read_log(&self, event: &str) -> R<String> {
        let e = self.retained(event, None, false).await?;
        let r = e
            .get_document("log")
            .map_err(|_| err(404, "诊断日志不存在"))?;
        let a = self
            .asset(r.get_str("assetId").map_err(storage)?)
            .await
            .map_err(storage)?
            .ok_or_else(|| err(404, "诊断日志已过期"))?;
        if !readable(&e, &a, false)
            || a.mime != "application/gzip"
            || a.kind() != "FILE"
            || a.backend.as_deref() != Some("cos")
            || r.get_str("status").ok() != Some("ready")
            || r.get_i64("size").ok() != Some(a.size)
        {
            return Err(err(404, "诊断日志尚未就绪或不可用"));
        }
        let bytes = self
            .media
            .diagnostic_bytes(&a, &a.owner, event, None)
            .await
            .map_err(|e| match e {
                media::Error::Status(404 | 422, _) => err(404, "诊断日志不存在或不可用"),
                other => file_error(other),
            })?;
        decode_log(&bytes)
    }
    pub(super) async fn screenshot(
        &self,
        user: &str,
        id: &str,
        index: usize,
        url_only: bool,
    ) -> R<Contribution> {
        let missing = || err(404, "截图不存在");
        let rows = self.rows("operator_panel_contribution_submission");
        let row = rows
            .find_one(crate::catalogs::attributed_submission(id))
            .await
            .map_err(storage)?
            .ok_or_else(missing)?;
        let owner = row.get_str("ownerUserId").map_err(storage)?;
        if owner != user
            && !self
                .auth
                .has_permission(user, Permission::Contribution)
                .await
                .map_err(storage)?
        {
            return Err(missing());
        }
        deadline(&row)?;
        let key = row
            .get_array("mediaIds")
            .map_err(storage)?
            .get(index)
            .and_then(Bson::as_str)
            .ok_or_else(missing)?;
        let mut refs = rows
            .find(doc! {"ownerUserId":owner,"mediaIds":key})
            .await
            .map_err(storage)?;
        let mut origin = None;
        while refs.advance().await.map_err(storage)? {
            let d = refs.deserialize_current().map_err(storage)?;
            let pos = d
                .get_array("mediaIds")
                .map_err(storage)?
                .iter()
                .position(|v| v.as_str() == Some(key))
                .ok_or_else(missing)?;
            let reused = if d.contains_key("reusedImages") {
                d.get_array("reusedImages").map_err(storage)?.len()
            } else {
                0
            };
            if pos >= reused {
                if origin.is_some() || d.get_str("ownerUserId").ok() != Some(owner) {
                    return Err(missing());
                }
                origin = Some(deadline(&d)?);
            }
        }
        let until = origin.ok_or_else(missing)?;
        let mut a = self
            .asset(key)
            .await
            .map_err(storage)?
            .ok_or_else(missing)?;
        if a.owner != owner
            || a.feedback
            || a.ticket.is_some()
            || a.diagnostic.is_some()
            || a.diagnostic_expires.is_some()
            || !a.private
            || a.deleted.is_some()
            || a.kind() != "IMAGE"
            || a.status != "ready"
            || !media::image(&a.mime)
        {
            return Err(missing());
        }
        a.contribution_expires = until;
        if a.backend.is_some() {
            let (url, t) = self
                .media
                .sign_contribution(&a, owner, until.unwrap_or(Time::MAX_UTC))
                .map_err(|e| match e {
                    media::Error::Status(c, m) => err(c, m),
                    _ => Error::Storage,
                })?;
            return Ok(Contribution::Url(
                url,
                Time::from_timestamp(t, 0).ok_or(Error::Storage)?,
            ));
        }
        if url_only {
            return Ok(Contribution::Local(None));
        }
        let bytes = self
            .media
            .contribution_bytes(&a)
            .await
            .map_err(|_| err(404, "附件不存在"))?;
        Ok(Contribution::Local(Some(Download {
            bytes,
            mime: a.mime,
            name: a.name,
        })))
    }
}
fn deadline(d: &Document) -> R<Option<Time>> {
    let key = match d.get_str("status").unwrap_or("") {
        "pending" => return Ok(None),
        "withdrawn" => "withdrawnAt",
        "accepted" | "reshoot" | "duplicate" => "reviewedAt",
        _ => return Err(err(404, "截图不存在")),
    };
    let t = time(d, key)?
        .checked_add_signed(Duration::days(180))
        .ok_or(Error::Storage)?;
    if t <= Utc::now() {
        return Err(err(404, "截图不存在"));
    }
    Ok(Some(t))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integration_event_hides_evidence() {
        let mut v = json!({"issues":[{"node":"stage"}],"images":[{"node_roi":[],"trace_index":1,"operator_id":"char_a"}],"trace":[],"bag_cells":[]});
        sanitize(&mut v).unwrap();
        assert_eq!(
            v,
            json!({"issues":[{}],"images":[{"operator_id":"char_a"}]})
        );
        let mut reward = json!({"feature":REWARD,"reward":{"cells":[{"final_count":0}]},"trace":[]});
        sanitize(&mut reward).unwrap();
        assert_eq!(reward["reward"]["cells"][0]["final_count"], 0);
        assert!(reward.get("trace").is_none());
    }
    #[test]
    fn status_without_its_retention_date_is_denied() {
        assert!(deadline(&doc! {"status":"accepted"}).is_err());
        assert!(deadline(&doc! {"status":"pending"}).unwrap().is_none());
    }
}
