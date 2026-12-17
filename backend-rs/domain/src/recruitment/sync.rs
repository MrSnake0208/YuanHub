//! Canonical sync DTOs. Field order, nulls and the insertion order of groups are persisted protocol data.
use super::*;
use catalog::Catalog;
use chrono::{DateTime, Utc};
use digest::{Base, PROTOCOL, Pair, SyncInput, sync_id};
use exchange::{Backup, MAX_BYTES, SCHEMA};
use indexmap::{IndexMap, IndexSet};
use std::collections::{BTreeMap, BTreeSet};
mod fallback;
mod history;
mod merge;
mod planner;
mod receipts;
pub use fallback::Upload;
pub use history::*;
pub use merge::Merge;
use planner::{Fact, Facts, Row};
pub use planner::{Group, Plan};
pub use receipts::*;

pub fn uuid(id: &str) -> bool {
    uuid::Uuid::parse_str(id).is_ok_and(|u| u.to_string() == id)
}
pub fn size(n: usize, max: usize) -> Result<()> {
    if n > max {
        Err(err(413, "sync_too_large", "同步内容超限，不能截断处理"))
    } else {
        Ok(())
    }
}
pub fn tree(b: &[u8]) -> Result<Value> {
    if b.iter().all(u8::is_ascii_whitespace) {
        return Err(invalid("同步报文不能为空"));
    }
    serde_json::from_slice::<crate::strict::Unique>(b)
        .map(|x| x.0)
        .map_err(|_| invalid("同步报文必须为完整 JSON，字段不得重复"))
}
pub fn parse<T: serde::de::DeserializeOwned>(v: Value) -> Result<T> {
    if !v.is_object() {
        return Err(invalid("请求必须是JSON对象"));
    }
    tokens(&v)?;
    serde_json::from_value(v).map_err(|_| malformed())
}
pub fn mismatch() -> Error {
    err(409, "sync_target_mismatch", "同步目标、连接或配对不匹配")
}
pub fn request_conflict() -> Error {
    err(409, "sync_request_conflict", "请求标识已用于其他内容")
}
pub fn plan_mismatch() -> Error {
    err(
        409,
        "sync_plan_mismatch",
        "提交与可应用计划不符，请重新预览",
    )
}
pub fn busy() -> Error {
    err(409, "sync_busy", "配对或预览正在变化，请原样重试")
}
pub fn expired() -> Error {
    err(409, "sync_preview_expired", "预览已过期或不可用")
}
pub const ACTIONS: &str = "edit,delete,restore,progress,batch,order,conflict";
pub fn actions(input: &str) -> std::result::Result<BTreeSet<String>, &'static str> {
    if input.trim() == "none" {
        return Ok(Default::default());
    }
    input
        .split(',')
        .map(|s| {
            if ACTIONS.split(',').any(|a| a == s.trim()) {
                Ok(s.trim().to_owned())
            } else {
                Err("未知的招募同步动作配置")
            }
        })
        .collect()
}
pub struct Phone {
    pub input: SyncInput,
    pub doc: Backup,
    hints: Vec<digest::LegacyHint>,
}
impl Phone {
    pub fn read(i: SyncInput, pairing: bool) -> Result<Self> {
        if i.protocol != PROTOCOL
            || game(&i.game).is_err()
            || !valid(&i.local_archive_id)
            || !(0..i64::MAX).contains(&i.local_revision)
            || !uuid(&i.request_id)
            || !uuid(&i.replica_id)
            || i.selection_ids.len() > 42000
            || !i.selection_ids.iter().all(|id| uuid(id))
            || i.selection_ids.iter().collect::<HashSet<_>>().len() != i.selection_ids.len()
        {
            return Err(invalid("同步协议、档案标识、版本或选项不正确"));
        }
        if pairing {
            if i.direction.is_some()
                || i.pair_id.is_some()
                || i.binding_epoch.is_some()
                || i.preview_id.is_some()
                || !i.selection_ids.is_empty()
            {
                return Err(invalid("配对请求不能包含计划"));
            }
        } else if !i.pair_id.as_deref().is_some_and(uuid)
            || !i.binding_epoch.as_deref().is_some_and(uuid)
            || i.preview_id.as_ref().is_some_and(|p| !uuid(p))
            || i.preview_id.is_none() && !i.selection_ids.is_empty()
            || !matches!(
                i.direction.as_deref(),
                Some("upload" | "download" | "normalize")
            )
            || (i.direction.as_deref() == Some("normalize")) != (i.format == "legacy")
        {
            return Err(invalid("同步方向、配对或预览不正确"));
        }
        let (doc, hints) = match (i.format.as_str(), &i.document, &i.legacy_payload) {
            (SCHEMA, Some(raw), None) => {
                size(raw.len(), MAX_BYTES)?;
                if digest::raw(raw) != i.local_digest {
                    return Err(err(409, "sync_digest_mismatch", "原文摘要不一致"));
                }
                let doc = Backup::read(tree(raw.as_bytes())?)?;
                if doc.game != i.game
                    || doc
                        .source_account
                        .as_ref()
                        .is_some_and(|x| x.account_id != i.expected_account_id)
                {
                    return Err(err(
                        409,
                        "sync_target_mismatch",
                        "招募档案与当前账号或游戏不符",
                    ));
                }
                (doc, vec![])
            }
            ("legacy", None, Some(raw)) => {
                digest::legacy(raw, &i.local_digest, &i.local_archive_id, &i.game)?
            }
            _ => return Err(invalid("需要且只能提供对应格式的原始文档")),
        };
        Ok(Self {
            input: i,
            doc,
            hints,
        })
    }
    pub fn raw(&self) -> &str {
        self.input
            .document
            .as_deref()
            .or(self.input.legacy_payload.as_deref())
            .unwrap_or_default()
    }
    fn upload(&self) -> bool {
        self.input.direction.as_deref() == Some("upload")
    }
}
pub struct Calculation {
    pub plan: Plan,
    pub hash: String,
    pub binding: String,
    pub catalog_revision: String,
    pub candidate: Option<Candidate>,
    pub merged: Option<Merge>,
    pub upload: Option<Upload>,
}
pub struct Candidate {
    pub document: String,
    pub bases: Vec<Base>,
    pub ids: Vec<String>,
}
impl Candidate {
    pub fn digest(&self) -> String {
        digest::raw(&self.document)
    }
}
pub struct Context<'a> {
    pub pair: &'a Pair,
    pub phone: &'a Phone,
    pub hub: &'a Backup,
    pub bases: &'a [Base],
    pub enabled: &'a BTreeSet<String>,
    pub archive: &'a Archive,
}
impl Context<'_> {
    pub fn calculate(
        &self,
        mut directory: Catalog,
        original: Option<&Value>,
    ) -> Result<Calculation> {
        let input = &self.phone.input;
        let local = &self.phone.doc;
        let hub = self.hub;
        let ext = !self.enabled.is_empty() && input.direction.as_deref() != Some("normalize");
        let deductions = if ext
            && hub
                .events
                .iter()
                .any(|e| e.deleted_at.is_some() && e.batch_id.is_some())
        {
            deducted(hub)
        } else {
            Default::default()
        };
        let mut needed: HashSet<_> = local
            .events
            .iter()
            .chain(&hub.events)
            .map(|e| e.agent_snapshot.agent_id.clone())
            .collect();
        let mut pools = HashSet::new();
        for p in local.pools.iter().chain(&hub.pools) {
            pools.extend(p.view().catalog_pool_id.iter().cloned());
            needed.extend(p.choices());
            needed.extend(p.wish_agent_ids.iter().cloned())
        }
        directory
            .pools
            .retain(|id, p| p.game == local.game && pools.contains(id));
        for p in directory.pools.values() {
            let ids: Vec<_> = p
                .up_agents
                .iter()
                .filter(|a| needed.contains(&a.id))
                .filter_map(|a| a.operator_id.clone())
                .collect();
            needed.extend(ids)
        }
        directory
            .agents
            .retain(|id, a| needed.contains(id) && a.games.contains(&local.game));
        let definitions: BTreeMap<_, _> = directory.pools.iter().collect();
        let rarities: BTreeMap<_, _> = directory
            .agents
            .iter()
            .map(|(k, v)| (k, v.rarity))
            .collect();
        let names: BTreeMap<_, _> = directory.agents.iter().map(|(k, v)| (k, &v.name)).collect();
        let catalog_revision = digest::sync(&(definitions, rarities, names))?;
        let binding = digest::Binding {
            pair: self.pair,
            input,
            remote: hub,
            catalog_revision: &catalog_revision,
            bases: self.bases,
            enabled: self.enabled,
            deductions: &deductions,
        }
        .digest()?;
        if original.is_some_and(|v| v["input_hash"] != binding) {
            return Err(err(
                409,
                "sync_preview_changed",
                "档案、目录或配对已变化，请重新预览",
            ));
        }
        let mut plan = self.plan(&directory)?;
        let (candidate, merged, upload, hash) = if ext {
            for g in &mut plan.groups {
                g.describe(self.phone.upload())
            }
            let result = self.merge(&plan, &directory, deductions)?;
            let candidate = result
                .as_ref()
                .filter(|_| !self.phone.upload())
                .map(|m| self.phone.overlay(m))
                .transpose()?;
            let hash = digest::plan(
                &binding,
                &plan,
                candidate.as_ref().map(Candidate::digest).as_deref(),
                result.as_ref(),
            )?;
            (
                candidate,
                result.filter(|_| self.phone.upload()),
                None,
                hash,
            )
        } else {
            let upload = if self.phone.upload() {
                self.append(&plan, &directory)?
            } else {
                None
            };
            let candidate = if self.phone.upload() {
                None
            } else {
                self.download(&plan, &directory)?
            };
            let hash = digest::plan(
                &binding,
                &plan,
                candidate.as_ref().map(Candidate::digest).as_deref(),
                upload.as_ref(),
            )?;
            (candidate, None, upload, hash)
        };
        Ok(Calculation {
            plan,
            hash,
            binding,
            catalog_revision,
            candidate,
            merged,
            upload,
        })
    }
}
pub fn deducted(doc: &Backup) -> BTreeSet<String> {
    doc.events
        .iter()
        .filter(|e| e.batch_count_deducted)
        .map(|e| e.event_id.clone())
        .collect()
}
type Key = (String, String);
fn key(t: &str, id: &str) -> Key {
    (t.into(), id.into())
}
fn base_key(b: &Base) -> Key {
    key(&b.object_type, &b.object_key)
}
fn check_delta(bases: &[Base], delta: &[Base]) -> Result<()> {
    let all: HashMap<_, _> = bases
        .iter()
        .chain(delta)
        .map(|b| (base_key(b), b.common_json.len()))
        .collect();
    if all.len() > 42001 {
        return Err(invalid("共同基线超过对象上限"));
    }
    size(all.values().sum(), MAX_BYTES)
}

#[cfg(test)]
mod tests;
