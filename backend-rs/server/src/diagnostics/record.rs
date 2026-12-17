use super::*;
use indexmap::{IndexMap, IndexSet};
use sha1::{Digest, Sha1};

#[derive(Hash, PartialEq, Eq)]
struct Signature<'a> {
    key: String,
    kind: &'static str,
    subject: &'a str,
    reason: &'a str,
}
impl Signature<'_> {
    fn id(&self) -> String {
        hex::encode(Sha1::digest(self.key.as_bytes()))[..24].into()
    }
}
fn groups(m: &Manifest) -> IndexMap<Signature<'_>, Vec<&Issue>> {
    let specific = m
        .issues
        .iter()
        .filter(|i| i.code != "collector_exception")
        .filter_map(|i| i.reason.as_deref())
        .collect::<IndexSet<_>>();
    let mut groups = IndexMap::new();
    for i in &m.issues {
        if i.code == "collector_exception"
            && i.reason.as_deref().is_some_and(|s| specific.contains(s))
        {
            continue;
        }
        let subjects = if matches!(i.code.as_str(), "identity_unresolved" | "data_review")
            && !i.operator_ids.is_empty()
        {
            i.operator_ids
                .iter()
                .collect::<IndexSet<_>>()
                .into_iter()
                .map(|s| ("operator", "op", s))
                .collect::<Vec<_>>()
        } else if i.code == "identity_unresolved" && !i.ocr_samples.is_empty() {
            vec![("ocr_name", "ocr", &i.ocr_samples[0])]
        } else if let Some(node) = i.node.as_ref().filter(|s| *s != "(direct)") {
            vec![("node", "node", node)]
        } else {
            vec![("stage", "stage", &i.stage)]
        };
        for (kind, prefix, subject) in subjects {
            let reason =
                if i.code == "identity_unresolved" && matches!(kind, "operator" | "ocr_name") {
                    &i.code
                } else {
                    i.reason.as_ref().unwrap_or(&i.code)
                };
            let ns = if m.feature == "operator_info_collection" {
                String::new()
            } else {
                format!("{}|{}|", m.feature, i.code)
            };
            let key = format!("{ns}{reason}|{prefix}:{subject}");
            groups
                .entry(Signature {
                    key,
                    kind,
                    subject,
                    reason,
                })
                .or_insert_with(Vec::new)
                .push(i);
        }
    }
    groups
}
fn distinct<'a>(items: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    items
        .into_iter()
        .cloned()
        .collect::<IndexSet<_>>()
        .into_iter()
        .collect()
}
fn merge<'a>(
    old: &Document,
    k: &str,
    items: impl IntoIterator<Item = &'a String>,
    limit: usize,
) -> Result<Vec<String>> {
    let mut all = IndexSet::new();
    if let Some(v) = old.get(k) {
        for s in v.as_array().ok_or_else(|| unavailable(()))? {
            let s = s.as_str().ok_or_else(|| unavailable(()))?;
            if k != "nodes" || s != "(direct)" {
                all.insert(s.to_string());
            }
        }
    }
    for s in items {
        if k == "nodes" && s == "(direct)" {
            continue;
        }
        if limit > 0 {
            all.shift_remove(s);
        }
        all.insert(s.clone());
    }
    let skip = if limit == 0 {
        0
    } else {
        all.len().saturating_sub(limit)
    };
    Ok(all.into_iter().skip(skip).collect())
}
fn omit_null(d: Document) -> Document {
    d.into_iter()
        .filter(|(_, v)| !matches!(v, Bson::Null))
        .collect()
}
fn event(
    p: &Owner,
    m: &Manifest,
    assets: &[Asset],
    now: Time,
    signatures: Vec<String>,
) -> Document {
    let issues=m.issues.iter().map(|i|omit_null(doc!{"code":&i.code,"stage":&i.stage,"reason":&i.reason,"errorType":&i.error_type,
        "count":i.count,"operatorIds":&i.operator_ids,"candidateOperatorIds":&i.candidate_operator_ids,"ocrSamples":&i.ocr_samples,"node":&i.node})).collect::<Vec<_>>();
    let summary = omit_null(
        doc! {"feature":&m.feature,"outcome":&m.outcome,"issueCodes":distinct(m.issues.iter().map(|i|&i.code)),
        "operatorIds":distinct(m.issues.iter().flat_map(|i|&i.operator_ids).chain(m.images.iter().filter_map(|i|i.operator_id.as_ref()))),
        "resourceVersion":&m.client.resource_version,"issues":issues,"resource":&m.client.resource,"uiScript":&m.client.ui_script},
    );
    let images = assets
        .iter()
        .skip(1)
        .zip(&m.images)
        .map(|(a, i)| {
            omit_null(doc! {"assetId":&a.id,"role":&i.role,"status":&a.status,
            "operatorId":&i.operator_id,"traceIndex":i.trace_index,"nodeRoi":&i.node_roi})
        })
        .collect::<Vec<_>>();
    let trace=m.trace.iter().map(|s|omit_null(doc!{"kind":&s.kind,"node":&s.node,"stage":&s.stage,"hit":s.hit,"n":s.n,"t":s.t,"dt":s.dt,
        "algo":&s.algo,"score":s.score.as_ref().map(Score::raw),"box":&s.r#box,"text":&s.text})).collect::<Vec<_>>();
    let cells=m.bag_cells.iter().flatten().map(|c|{
        let readings=c.readings.iter().map(|r|omit_null(doc!{"imageIndex":r.image_index,"countBox":&r.count_box,"count":r.count,"raw":&r.raw,
            "score":r.score.raw(),"source":&r.source,"threshold":r.threshold})).collect::<Vec<_>>();
        omit_null(doc!{"entityType":&c.entity_type,"entityId":&c.entity_id,"chosen":c.chosen,"reasons":&c.reasons,"readings":readings})
    }).collect::<Vec<_>>();
    let mut d = doc! {"_id":&m.event_id,"userId":&p.user,"accountId":&p.account,"createdAt":date(now),"summary":summary,
    "manifestAssetId":&assets[0].id,"images":images,"signatures":signatures,"trace":trace,"bagCells":cells,
    "_class":"com.lhs.share.hub.repository.entity.MaayuanDiagnosticEvent"};
    if let Some(a) = assets.iter().find(|a| a.mime == "application/gzip") {
        d.insert(
            "log",
            doc! {"assetId":&a.id,"size":a.size,"status":&a.status},
        );
    }
    d
}
impl Diagnostics {
    pub(super) async fn record(
        &self,
        tx: &mut ClientSession,
        p: &Owner,
        m: &Manifest,
        assets: &[Asset],
        now: Time,
    ) -> Result<()> {
        let rows = self.rows(ISSUES);
        let mut signatures = vec![];
        for (s, items) in groups(m) {
            let id = s.id();
            let filter = doc! {"_id":user_id(&id)};
            let old = rows
                .find_one(filter.clone())
                .session(&mut *tx)
                .await
                .map_err(unavailable)?
                .unwrap_or_default();
            let previous = old.get_str("status").unwrap_or("NEW");
            let operators = if s.kind == "operator" {
                vec![s.subject.to_string()]
            } else {
                merge(
                    &old,
                    "operatorIds",
                    items.iter().flat_map(|i| &i.operator_ids),
                    10,
                )?
            };
            let candidates = items
                .iter()
                .rev()
                .find(|i| !i.candidate_operator_ids.is_empty())
                .map(|i| i.candidate_operator_ids.clone())
                .unwrap_or_default();
            let mut set = doc! {"code":&items.last().unwrap().code,
            "reasons":merge(&old,"reasons",items.iter().map(|i|i.reason.as_ref().unwrap_or(&i.code)),0)?,
            "stages":merge(&old,"stages",items.iter().map(|i|&i.stage),0)?,
            "nodes":merge(&old,"nodes",items.iter().filter_map(|i|i.node.as_ref()),10)?,
            "operatorIds":operators,"candidateOperatorIds":candidates,
            "ocrSamples":merge(&old,"ocrSamples",items.iter().flat_map(|i|&i.ocr_samples),8)?,
            "status":if previous=="IGNORED"{"IGNORED"}else{"NEW"},"lastSeenAt":date(now),"latestEventId":&m.event_id,
            "clientVersions":merge(&old,"clientVersions",[&m.client.maafw_version],10)?,
            "resourceVersions":merge(&old,"resourceVersions",[&m.client.resource_version],10)?,
            "catalogVersions":merge(&old,"catalogVersions",[&m.catalog.version],10)?};
            if previous == "FIXED" {
                set.insert("regressedAt", date(now));
            }
            let mut inc =
                doc! {"eventCount":1_i64,(format!("resourceCounts.{}",m.client.resource)):1_i64};
            if let Some(script) = &m.client.ui_script {
                inc.insert(format!("uiScriptCounts.{script}"), 1_i64);
            }
            let update = doc! {"$setOnInsert":{"key":s.key,"reason":s.reason,"subjectKind":s.kind,"subject":s.subject,"firstSeenAt":date(now),
            "_class":"com.lhs.share.hub.repository.entity.MaayuanDiagnosticIssue"},"$set":set,"$inc":inc};
            rows.update_one(filter, update)
                .upsert(true)
                .session(&mut *tx)
                .await
                .map_err(unavailable)?;
            signatures.push(id);
        }
        self.rows(EVENTS)
            .insert_one(event(p, m, assets, now, signatures))
            .session(tx)
            .await
            .map_err(unavailable)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signature_grouping_and_event_projection() {
        let raw = json!({"schema_version":1,"event_id":"00000000-0000-0000-0000-000000000002","run_id":"00000000-0000-0000-0000-000000000001",
            "feature":"operator_info_collection","client":{"resource_version":"2","maafw_version":"1","resource":"base","resolution":"100x100"},
            "catalog":{"version":"3","source":"cache"},"occurred_at":"2026-01-01T00:00:00Z","outcome":"failed",
            "issues":[{"code":"collector_exception","stage":"read","reason":"unknown"},
                {"code":"identity_unresolved","stage":"read","node":"read","reason":"unknown","operator_ids":["char_a","char_a"]}]});
        let m = Manifest::parse(raw.to_string().as_bytes()).unwrap();
        let g = groups(&m);
        assert_eq!(g.len(), 1);
        let (s, issues) = g.first().unwrap();
        assert_eq!(s.key, "identity_unresolved|op:char_a");
        assert_eq!(issues.len(), 1);
        assert!(matches!(user_id(&s.id()), Bson::ObjectId(_)));
        let a = yuanhub_application::media::new_asset(
            "u",
            "manifest.json",
            "application/json",
            1,
            "json",
            false,
        );
        let owner = Owner {
            user: "u".into(),
            account: "a".into(),
            connection: "c".into(),
        };
        let row = event(&owner, &m, &[a], Utc::now(), vec![s.id()]);
        assert_eq!(row.get_str("accountId").unwrap(), "a");
        let public = super::super::read::summary(&row, false).unwrap();
        assert!(public["issues"][1].get("node").is_none());
        assert_eq!(public["operator_ids"], json!(["char_a"]));
        assert_eq!(
            super::super::read::summary(&row, true).unwrap()["issues"][1]["node"],
            "read"
        );
    }
}
