use super::read::{summary, time};
use super::*;
use report::{Download, Error, bad, err, storage};
use std::collections::HashSet;
type R<T> = report::Result<T>;

fn key(d: &Document) -> R<String> {
    match d.get("_id") {
        Some(Bson::ObjectId(v)) => Ok(v.to_hex()),
        Some(Bson::String(v)) => Ok(v.clone()),
        _ => Err(Error::Storage),
    }
}
fn version(v: Option<&str>) -> R<()> {
    if v.is_some_and(|s| s.trim().is_empty() || s.encode_utf16().count() > 100) {
        return Err(bad("无效的诊断资源版本"));
    }
    Ok(())
}
fn optional_time(d: &Document, k: &str) -> R<Option<Time>> {
    if matches!(d.get(k), None | Some(Bson::Null)) {
        Ok(None)
    } else {
        time(d, k).map(Some)
    }
}
fn array(d: &Document, k: &str) -> Value {
    d.get_array(k).map_or_else(|_| json!([]), |v| json!(v))
}
fn analysis_view(a: &Document) -> R<Value> {
    Ok(
        json!({"summary":a.get("summary"),"suggested_action":a.get("suggestedAction"),"model":a.get("model"),
        "source":a.get("source"),"updated_at":time(a,"updatedAt")?}),
    )
}
fn issue(d: &Document, admin: bool) -> R<Value> {
    let mut v = json!({"id":key(d)?,"key":d.get("key"),"reason":d.get("reason"),"code":d.get("code"),
        "subject_kind":d.get("subjectKind"),"subject":d.get("subject"),"stages":array(d,"stages"),
        "candidate_operator_ids":array(d,"candidateOperatorIds"),"ocr_samples":array(d,"ocrSamples"),"status":d.get_str("status").unwrap_or("NEW"),
        "regressed_at":optional_time(d,"regressedAt")?,"event_count":d.get("eventCount").unwrap_or(&Bson::Int64(0)),
        "first_seen_at":time(d,"firstSeenAt")?,"last_seen_at":time(d,"lastSeenAt")?,"latest_event_id":d.get("latestEventId"),
        "client_versions":array(d,"clientVersions"),"resource_versions":array(d,"resourceVersions"),"catalog_versions":array(d,"catalogVersions"),
        "resource_counts":d.get_document("resourceCounts").cloned().unwrap_or_default(),"ui_script_counts":d.get_document("uiScriptCounts").cloned().unwrap_or_default(),
        "note":d.get_str("note").unwrap_or_default(),"status_updated_by":d.get("statusUpdatedBy"),"status_updated_at":optional_time(d,"statusUpdatedAt")?,
        "agent_analysis":d.get_document("agentAnalysis").ok().map(analysis_view).transpose()?,"reasons":array(d,"reasons"),"operator_ids":array(d,"operatorIds")});
    if admin && d.get_array("nodes").is_ok_and(|v| !v.is_empty()) {
        v["nodes"] = array(d, "nodes");
    }
    Ok(v)
}
fn and(filters: Vec<Document>) -> Document {
    if filters.is_empty() {
        doc! {}
    } else {
        doc! {"$and":filters}
    }
}
fn no_issue() -> Error {
    err(404, "诊断问题不存在")
}
struct Operator {
    id: String,
    name: String,
    alias: String,
}
impl Diagnostics {
    async fn catalog(&self) -> R<Vec<Operator>> {
        let mut rows = self
            .rows("operator_catalog")
            .find(doc! {})
            .projection(doc! {"operatorId":1,"name":1,"alias":1})
            .sort(doc! {"operatorId":1})
            .await
            .map_err(storage)?;
        let mut out = vec![];
        while rows.advance().await.map_err(storage)? {
            let row = rows.deserialize_current().map_err(storage)?;
            out.push(Operator {
                id: row.get_str("operatorId").map_err(storage)?.into(),
                name: row.get_str("name").map_err(storage)?.into(),
                alias: row.get_str("alias").unwrap_or_default().into(),
            });
        }
        Ok(out)
    }
    async fn counts(&self, filter: Document, field: &str) -> R<Value> {
        let mut pipeline = vec![doc! {"$match":filter}];
        if field == "resourceVersions" {
            pipeline.push(doc! {"$unwind":"$resourceVersions"});
        }
        pipeline.push(doc! {"$group":{"_id":format!("${field}"),"count":{"$sum":1}}});
        let mut c = self
            .rows(ISSUES)
            .aggregate(pipeline)
            .await
            .map_err(storage)?;
        let mut out = json!({});
        while c.advance().await.map_err(storage)? {
            let row = c.deserialize_current().map_err(storage)?;
            out[row.get_str("_id").map_err(storage)?] = json!(row.get("count"));
        }
        Ok(out)
    }
}
#[async_trait]
impl Center for Diagnostics {
    async fn require_access(&self, user: &str) -> R<()> {
        self.reports.require_diagnostics(user).await
    }
    async fn list(&self, f: Filter, admin: bool) -> R<Value> {
        version(f.version.as_deref())?;
        if !matches!(f.status.as_str(), "NEW" | "FIXED" | "IGNORED" | "ALL")
            || f.page < 1
            || !(1..=100).contains(&f.size)
        {
            return Err(bad("无效的诊断状态或分页参数"));
        }
        if f.feature.as_deref().is_some_and(|v| {
            !matches!(
                v,
                "operator_info_collection" | "inventory_bag_scan" | "star_backpack_scan"
            )
        }) {
            return Err(bad("无效的诊断功能"));
        }
        if let Some(s) = &f.reason {
            let star = admin && matches!(f.feature.as_deref(), None | Some("star_backpack_scan"));
            if !(1..=64).contains(&s.len())
                || !s
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
                || !star && !s.as_bytes()[0].is_ascii_lowercase()
            {
                return Err(bad("无效的诊断原因"));
            }
        }
        if f.q.as_ref().is_some_and(|q| q.encode_utf16().count() > 100) {
            return Err(bad("搜索内容最多 100 个字符"));
        }
        let sort = match f.sort.as_str() {
            "lastSeen" => "lastSeenAt",
            "count" => "eventCount",
            "firstSeen" => "firstSeenAt",
            _ => return Err(bad("无效的诊断排序")),
        };
        let catalog = self.catalog().await?;
        let mut scope = match f.feature.as_deref() {
            None => vec![],
            Some("operator_info_collection") => vec![
                doc! {"key":{"$not":{"$regex":r"^(inventory_bag_scan|star_backpack_scan)\|[^|]+\|"}}},
            ],
            Some(s) => vec![doc! {"key":{"$regex":format!(r"^{s}\|[^|]+\|")}}],
        };
        let feature_filter = and(scope.clone());
        let mut recent = doc! {"createdAt":{"$gte":date(Utc::now()-Duration::days(7))}};
        if let Some(s) = &f.feature {
            recent.insert("summary.feature", s);
        }
        if let Some(v) = &f.version {
            scope.push(doc! {"resourceVersions":v});
            recent.insert("summary.resourceVersion", v);
        }
        let mut base = scope.clone();
        if let Some(q) = report::clean(f.q.as_deref()) {
            let pattern = doc! {"$regex":regex::escape(q),"$options":"i"};
            let q = q.to_ascii_lowercase();
            let ids = catalog
                .iter()
                .filter(|o| {
                    o.name.to_ascii_lowercase().contains(&q)
                        || o.alias.to_ascii_lowercase().contains(&q)
                })
                .map(|o| o.id.clone())
                .collect::<Vec<_>>();
            base.push(doc!{"$or":[{"subject":&pattern},{"ocrSamples":pattern},{"subject":{"$in":&ids}},{"candidateOperatorIds":{"$in":ids}}]});
        }
        let mut by_reason = base.clone();
        if let Some(r) = f.reason {
            by_reason.push(doc! {"$or":[{"reason":&r},{"reasons":r}]});
        }
        let mut all = by_reason.clone();
        if f.status != "ALL" {
            let s = doc! {"status":f.status};
            base.push(s.clone());
            all.push(s);
        }
        let filter = and(all);
        let issues = self.rows(ISSUES);
        let mut c = issues
            .find(filter.clone())
            .sort(doc! {(sort):-1,"_id":-1})
            .skip((f.page - 1) as u64 * f.size as u64)
            .limit(i64::from(f.size))
            .await
            .map_err(storage)?;
        let mut items = vec![];
        while c.advance().await.map_err(storage)? {
            let d = c.deserialize_current().map_err(storage)?;
            let name = catalog
                .iter()
                .find(|o| {
                    d.get_str("subjectKind").ok() == Some("operator")
                        && d.get_str("subject").ok() == Some(&o.id)
                })
                .map(|o| &o.name);
            items.push(json!({"issue":issue(&d,admin)?,"subject_name":name}));
        }
        scope.push(doc! {"status":"NEW"});
        let pending = issues
            .count_documents(and(scope.clone()))
            .await
            .map_err(storage)?;
        scope.push(doc! {"regressedAt":{"$ne":null}});
        let regressed = issues.count_documents(and(scope)).await.map_err(storage)?;
        let total = issues.count_documents(filter).await.map_err(storage)?;
        let recent = self
            .rows(EVENTS)
            .count_documents(recent)
            .await
            .map_err(storage)?;
        let statuses = self.counts(and(by_reason), "status").await?;
        let reasons = self.counts(and(base), "reason").await?;
        let mut out = json!({"items":items,"total":total,"page":f.page,"page_size":f.size,"status_counts":statuses,"reason_counts":reasons,
            "pending_count":pending,"recent_event_count":recent,"regressed_count":regressed});
        if admin {
            out["resource_version_counts"] =
                self.counts(feature_filter, "resourceVersions").await?;
        }
        Ok(out)
    }
    async fn detail(&self, id: &str, v: Option<&str>, admin: bool) -> R<Value> {
        version(v)?;
        let d = self
            .rows(ISSUES)
            .find_one(doc! {"_id":user_id(id)})
            .await
            .map_err(storage)?
            .ok_or_else(no_issue)?;
        let mut query = doc! {"signatures":id,"createdAt":{"$gt":date(Utc::now()-RETENTION)}};
        if let Some(v) = v {
            query.insert("summary.resourceVersion", v);
        }
        let events = self.rows(EVENTS);
        let users = events
            .distinct("userId", query.clone())
            .await
            .map_err(storage)?
            .len();
        let mut cursor = events
            .find(query)
            .sort(doc! {"createdAt":-1,"_id":-1})
            .limit(20)
            .await
            .map_err(storage)?;
        let mut recent = vec![];
        let mut ids = HashSet::new();
        let subject = d.get_str("subject").map_err(storage)?;
        ids.insert(subject.to_string());
        for k in ["operatorIds", "candidateOperatorIds"] {
            if let Ok(a) = d.get_array(k) {
                ids.extend(a.iter().filter_map(Bson::as_str).map(String::from));
            }
        }
        while cursor.advance().await.map_err(storage)? {
            let e = cursor.deserialize_current().map_err(storage)?;
            let s = summary(&e, admin)?;
            ids.extend(
                s["operator_ids"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(String::from),
            );
            recent.push(json!({"id":key(&e)?,"created_at":time(&e,"createdAt")?,"summary":s}));
        }
        let ops = self.catalog().await?;
        let mut names = json!({});
        for op in &ops {
            if ids.contains(&op.id) {
                names[&op.id] = json!(op.name);
            }
        }
        let in_catalog = (d.get_str("subjectKind").ok() == Some("ocr_name")).then(|| {
            ops.iter().any(|o| {
                o.name == subject
                    || o.alias
                        .split(|c: char| c.is_whitespace() || ",，;；、".contains(c))
                        .any(|s| s == subject)
            })
        });
        Ok(
            json!({"issue":issue(&d,admin)?,"user_count":users,"events":recent,"subject_in_catalog":in_catalog,"operator_names":names}),
        )
    }
    async fn update(&self, id: &str, user: &str, r: Update, v: Option<&str>) -> R<Value> {
        version(v)?;
        let mut set =
            doc! {"status":r.status,"statusUpdatedBy":user,"statusUpdatedAt":date(Utc::now())};
        if let Some(s) = r.note {
            set.insert("note", s);
        }
        if self
            .rows(ISSUES)
            .update_one(doc! {"_id":user_id(id)}, doc! {"$set":set})
            .await
            .map_err(storage)?
            .matched_count
            != 1
        {
            return Err(no_issue());
        }
        self.detail(id, v, true).await
    }
    async fn analysis(&self, id: &str, r: Analysis) -> R<Value> {
        let mut a = doc! {"summary":r.summary,"suggestedAction":r.suggested_action,"source":r.source,"updatedAt":date(Utc::now())};
        if let Some(m) = r.model {
            a.insert("model", m);
        }
        if self
            .rows(ISSUES)
            .update_one(doc! {"_id":user_id(id)}, doc! {"$set":{"agentAnalysis":&a}})
            .await
            .map_err(storage)?
            .matched_count
            != 1
        {
            return Err(no_issue());
        }
        analysis_view(&a)
    }
    async fn event(&self, id: &str, admin: bool) -> R<Value> {
        self.event_view(id, admin).await
    }
    async fn media(&self, event: &str, id: &str, actor: Option<&str>) -> R<Download> {
        self.download(event, id, actor).await
    }
    async fn log(&self, event: &str) -> R<String> {
        self.read_log(event).await
    }
    async fn contribution(
        &self,
        user: &str,
        id: &str,
        index: usize,
        url_only: bool,
    ) -> R<Contribution> {
        self.screenshot(user, id, index, url_only).await
    }
}
