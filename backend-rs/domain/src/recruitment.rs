pub use crate::catalogs::{Error, Result, err, len, s, storage};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
pub mod annual;
pub mod catalog;
pub mod digest;
pub mod exchange;
pub mod import;
pub mod mutation;
pub mod stats;
pub mod sync;
#[cfg(test)]
mod tests;
pub fn invalid(msg: impl AsRef<str>) -> Error {
    err(422, "recruitment_validation_failed", msg)
}
pub fn binding() -> Error {
    invalid("请求字段或类型不符合招募档案要求")
}
pub fn malformed() -> Error {
    invalid("请求字段或类型不符合该操作要求")
}
pub fn conflict(msg: &str) -> Error {
    err(409, "recruitment_revision_conflict", msg)
}
pub fn stale() -> Error {
    conflict("档案已变化，请刷新后重新确认保存")
}
pub fn missing(kind: &str) -> Error {
    err(
        404,
        &format!("recruitment_{kind}_not_found"),
        format!("未找到对应记录（{kind}）"),
    )
}
pub fn valid(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
}
pub fn game(g: &str) -> Result<()> {
    if matches!(g, "代号鸢" | "如鸢") {
        Ok(())
    } else {
        Err(invalid("游戏只支持代号鸢或如鸢"))
    }
}
pub fn tokens(v: &Value) -> Result<()> {
    if let Some(a) = v.as_array() {
        for x in a {
            tokens(x)?
        }
    }
    if let Some(o) = v.as_object() {
        for (k, x) in o {
            if x.is_null() {
                continue;
            }
            match k.as_str() {
                "cumulative_choice_agent_ids" => {
                    let a = x.as_array().ok_or_else(|| invalid("累抽自选必须为数组"))?;
                    if a.len() > 3 {
                        return Err(invalid("累抽自选最多3位"));
                    }
                    if a.iter().any(|id| s(id).trim().is_empty()) {
                        return Err(invalid("累抽自选密探ID须为非空字符串"));
                    }
                }
                "start_date" | "end_date" | "acquired_date" => {
                    let t = s(x);
                    if t.len() != 10
                        || !t.bytes().enumerate().all(|(i, b)| {
                            if i == 4 || i == 7 {
                                b == b'-'
                            } else {
                                b.is_ascii_digit()
                            }
                        })
                    {
                        return Err(invalid("纯日期必须为YYYY-MM-DD字符串"));
                    }
                    t.parse::<chrono::NaiveDate>()
                        .map_err(|_| invalid("纯日期不正确"))?;
                }
                "exported_at" | "created_at" | "updated_at" | "deleted_at" | "imported_at" => {
                    if !s(x).ends_with('Z') {
                        return Err(invalid("时间必须为UTC RFC3339字符串"));
                    }
                    s(x).parse::<chrono::DateTime<chrono::Utc>>()
                        .map_err(|_| invalid("时间不正确"))?;
                }
                _ => {}
            }
            tokens(x)?
        }
    }
    Ok(())
}
fn yes() -> bool {
    true
}
fn unknown() -> String {
    "unknown".into()
}
fn five() -> i32 {
    5
}
fn one() -> i64 {
    1
}
fn manual() -> String {
    "manual".into()
}
fn epoch() -> String {
    "1970-01-01T00:00:00Z".into()
}
fn nullable<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> std::result::Result<Option<T>, D::Error> {
    Option::deserialize(d)
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Slot {
    pub id: String,
    pub name: String,
    pub operator_id: Option<String>,
    #[serde(default = "yes")]
    pub active: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct SourcePage {
    pub url: String,
    pub revision: Option<i64>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Definition {
    pub pool_id: String,
    pub game: String,
    pub name: String,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub pool_type: Option<String>,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub revision: i64,
    #[serde(default)]
    pub up_agents: Vec<Slot>,
    #[serde(default = "unknown")]
    pub up_status: String,
    #[serde(default, skip_serializing)]
    pub updated_by: Option<String>,
    #[serde(default = "epoch", skip_serializing)]
    pub updated_at: String,
    #[serde(default)]
    pub source_up_agent_names: Vec<String>,
    pub source_url: Option<String>,
    pub source_revision: Option<i64>,
    #[serde(default)]
    pub source_pages: Vec<SourcePage>,
    pub source_note: Option<String>,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub allow_custom_up: bool,
    #[serde(default)]
    pub allow_cumulative_choice: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Snapshot {
    pub name: String,
    pub game: String,
    pub catalog_pool_id: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    #[serde(default)]
    pub up_agent_ids: Vec<String>,
    #[serde(default = "unknown")]
    pub up_status: String,
    #[serde(default)]
    pub up_agent_names: Vec<String>,
    #[serde(default)]
    pub unmapped_up_agent_names: Vec<String>,
    pub catalog_revision: Option<String>,
    pub pool_type: Option<String>,
    #[serde(default)]
    pub up_agents: Vec<Slot>,
    #[serde(default)]
    pub allow_custom_up: bool,
    #[serde(default)]
    pub allow_cumulative_choice: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Pool {
    pub pool_id: String,
    pub snapshot: Snapshot,
    pub progress: Option<i64>,
    pub mapped_snapshot: Option<Snapshot>,
    #[serde(default)]
    pub wish_agent_ids: Vec<String>,
    pub cumulative_choice_agent_id: Option<String>,
    #[serde(default)]
    pub cumulative_choice_agent_ids: Vec<String>,
}
impl Pool {
    pub fn new(pool_id: String, snapshot: Snapshot, progress: Option<i64>) -> Self {
        Self {
            pool_id,
            snapshot,
            progress,
            mapped_snapshot: None,
            wish_agent_ids: vec![],
            cumulative_choice_agent_id: None,
            cumulative_choice_agent_ids: vec![],
        }
    }
    pub fn view(&self) -> &Snapshot {
        self.mapped_snapshot.as_ref().unwrap_or(&self.snapshot)
    }
    fn set_view(&mut self, s: Snapshot) {
        *self.mapped_snapshot.as_mut().unwrap_or(&mut self.snapshot) = s
    }
    fn choices(&self) -> Vec<String> {
        if self.cumulative_choice_agent_ids.is_empty() {
            self.cumulative_choice_agent_id
                .iter()
                .filter(|x| !x.is_empty())
                .cloned()
                .collect()
        } else {
            self.cumulative_choice_agent_ids.clone()
        }
    }
    fn select(&mut self, ids: Vec<String>) {
        self.cumulative_choice_agent_id = ids.first().cloned();
        self.cumulative_choice_agent_ids = ids
    }
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Temporary {
    pub agent_id: String,
    pub name: String,
    pub mapped_agent_id: Option<String>,
    pub mapped_name: Option<String>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Agent {
    pub agent_id: String,
    pub name: String,
    #[serde(default)]
    pub temporary: bool,
    pub catalog_revision: Option<String>,
    #[serde(default = "five")]
    pub rarity: i32,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Archive {
    pub account_id: String,
    pub game_snapshot: String,
    #[serde(default)]
    pub archive_revision: i64,
    #[serde(default)]
    pub baseline: i64,
    pub current_pool_id: Option<String>,
    #[serde(default)]
    pub pools: Vec<Pool>,
    #[serde(default)]
    pub temporary_agents: Vec<Temporary>,
    #[serde(default = "one")]
    pub next_event_order: i64,
    #[serde(default)]
    pub updated_at: String,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Event {
    pub event_id: String,
    pub pool_id: String,
    pub pool_snapshot: Snapshot,
    pub agent_snapshot: Agent,
    pub pull_span: Option<i64>,
    pub sort_order: i64,
    #[serde(default = "unknown")]
    pub up_status: String,
    pub acquired_date: Option<String>,
    pub note: Option<String>,
    #[serde(default = "manual")]
    pub source: String,
    pub batch_id: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub deleted_revision: Option<i64>,
    pub import_batch_id: Option<String>,
    pub imported_at: Option<String>,
    #[serde(default, skip_serializing)]
    pub batch_count_deducted: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Batch {
    pub batch_id: String,
    pub pool_id: String,
    pub total_pull_count: i64,
    pub created_at: String,
    pub deleted_at: Option<String>,
    pub deleted_revision: Option<i64>,
    pub import_batch_id: Option<String>,
    pub imported_at: Option<String>,
}
#[derive(Debug, Deserialize, Serialize, Default)]
pub struct Receipt {
    pub archive_revision: i64,
    #[serde(default)]
    pub event_ids: Vec<String>,
    pub pool_id: Option<String>,
    pub agent_id: Option<String>,
    pub batch_id: Option<String>,
}
