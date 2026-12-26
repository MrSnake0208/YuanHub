//! Exchange facts and inventory transitions. History is only replayed on explicit edits.
use chrono::{DateTime, Utc};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
pub mod draw;
pub mod mailbox;
pub type Time = DateTime<Utc>;
pub type Result<T> = std::result::Result<T, Error>;
pub const MAX: i64 = i32::MAX as i64;
pub const REWARD: &str = "reward_delta";
pub const SNAPSHOT: &str = "stock_snapshot";
pub const APPLIED: &str = "applied";
pub const HISTORY: &str = "history_only";
pub const SUPERSEDED: &str = "superseded";
#[derive(Debug, Clone)]
pub struct Error {
    pub status: u16,
    pub code: &'static str,
    pub message: String,
    pub record: Option<String>,
    pub entry: Option<String>,
}
impl Error {
    pub fn at(mut self, r: &str, e: Option<&str>) -> Self {
        self.record = Some(r.into());
        self.entry = e.map(str::to_owned);
        self
    }
    pub fn body(&self) -> Value {
        let mut v = json!({"code":self.code,"message":self.message});
        if let Some(id) = &self.record {
            v["record_id"] = json!(id)
        }
        if let Some(id) = &self.entry {
            v["entry_id"] = json!(id)
        }
        json!({"error":v})
    }
}
pub fn err(status: u16, code: &'static str, msg: impl Into<String>) -> Error {
    Error {
        status,
        code,
        message: msg.into(),
        record: None,
        entry: None,
    }
}
pub fn schema(msg: impl Into<String>) -> Error {
    err(422, "schema_validation_failed", msg)
}
pub fn invalid() -> Error {
    schema("Request body does not match the inventory schema")
}
pub fn storage() -> Error {
    err(500, "internal_error", "Unexpected server error")
}
pub fn unavailable() -> Error {
    err(503, "service_unavailable", "Service unavailable")
}
pub fn instant(s: &str, field: &str) -> Result<Time> {
    DateTime::parse_from_rfc3339(s)
        .ok()
        .filter(|t| {
            t.offset().local_minus_utc().abs() <= 64800
                && t.timestamp_subsec_nanos() < 1_000_000_000
        })
        .map(|t| t.to_utc())
        .ok_or_else(|| {
            schema(format!(
                "{field} must be an RFC 3339 date-time with a timezone"
            ))
        })
}
pub fn valid_text(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.encode_utf16().count() <= max
}
fn identifier(s: &str) -> bool {
    s.len() <= 64
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}
fn manual(entity: &str, id: &str) -> bool {
    entity == "item" && matches!(id, "chendengzhiying" | "shizimiaozhiying" | "chuqiquegu")
}
// Absent extension fields are allowed. An explicitly supplied null is invalid.
fn present<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Entry {
    pub id: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub name: Option<String>,
    pub count: i64,
    #[serde(skip)]
    pub original: Option<i64>,
}
impl Entry {
    pub fn correct(&mut self, count: i64) {
        let original = self.original.unwrap_or(self.count);
        self.count = count;
        self.original = (count != original).then_some(original);
    }

    pub fn dto(&self, previous: Option<i64>) -> Value {
        json!({"id":self.id,"name":self.name,"count":self.count,"original_count":self.original,"previous_count":previous,"corrected":self.original.is_some()})
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Record {
    pub account_id: String,
    pub record_id: String,
    pub record_type: String,
    pub entity_type: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub acquisition_channel: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub stamina_cost: Option<i64>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub dispatch_hours: Option<i64>,
    #[serde(deserialize_with = "effective_time")]
    pub effective_at: Time,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub snapshot_scope: Option<String>,
    pub entries: Vec<Entry>,
}
fn effective_time<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Time, D::Error> {
    let value = String::deserialize(d)?;
    instant(&value, "effective_at").map_err(|e| serde::de::Error::custom(e.message))
}
#[derive(Debug, Deserialize)]
pub struct Producer {
    pub platform: String,
    #[serde(default, deserialize_with = "present")]
    pub version: Option<String>,
}
#[derive(Debug, Deserialize)]
struct Account {
    id: String,
    #[serde(default, deserialize_with = "present")]
    name: Option<String>,
}
#[derive(Debug, Deserialize)]
pub struct Exchange {
    #[serde(skip)]
    source: Option<String>,
    format: String,
    version: i32,
    exported_at: String,
    pub producer: Producer,
    #[serde(default, deserialize_with = "present")]
    catalog_version: Option<String>,
    #[serde(default, deserialize_with = "present")]
    accounts: Option<Vec<Account>>,
    pub records: Vec<Record>,
}
fn length(s: &Option<String>, n: usize) -> bool {
    s.as_ref()
        .is_none_or(|v| !v.is_empty() && v.encode_utf16().count() <= n)
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Import,
    Preview,
    Annotate(i64),
}
impl Exchange {
    pub fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }
    pub fn from_connection(body: Value, account: &str, connection: &str) -> Result<Self> {
        let mut batch = Self::parse(body, Mode::Import)?;
        if batch.records.iter().any(|r| r.account_id != account) {
            return Err(err(
                403,
                "account_scope_mismatch",
                "Inventory document contains records outside the API token's account",
            ));
        }
        for r in &batch.records {
            r.validate_auto(true, Mode::Import)?;
        }
        batch.source = Some(connection.into());
        Ok(batch)
    }
    pub fn parse(body: Value, mode: Mode) -> Result<Self> {
        if body.get("user_id").is_some() {
            return Err(invalid());
        }
        if let Some(v) = body["version"].as_i64().filter(|v| *v != 2) {
            return Err(err(
                422,
                "unsupported_version",
                format!("Unsupported inventory exchange version: {v}"),
            ));
        }
        let mut batch: Self = serde_json::from_value(body).map_err(|_| invalid())?;
        if batch.version != 2
            || batch.format != "myshare-inventory-exchange"
            || !(1..=1000).contains(&batch.records.len())
            || !length(&batch.catalog_version, 128)
            || !length(&batch.producer.version, 128)
        {
            return Err(invalid());
        }
        instant(&batch.exported_at, "exported_at")?;
        if !identifier(&batch.producer.platform)
            || batch
                .producer
                .platform
                .bytes()
                .any(|c| c.is_ascii_uppercase())
        {
            return Err(schema("producer.platform is invalid"));
        }
        let mut ids = HashSet::new();
        if let Some(a) = &batch.accounts {
            if !(1..=1000).contains(&a.len()) {
                return Err(invalid());
            }
            for row in a {
                if !identifier(&row.id) || !length(&row.name, 64) {
                    return Err(invalid());
                }
                if !ids.insert(&row.id) {
                    return Err(schema("accounts[].id must be unique"));
                }
            }
        }
        if mode != Mode::Import
            && (batch
                .records
                .iter()
                .any(|r| r.record_type != REWARD || r.account_id != batch.records[0].account_id)
                || ids.iter().any(|id| **id != batch.records[0].account_id))
        {
            return Err(schema(
                "Reward annotations require reward_delta records for one account",
            ));
        }
        for r in &batch.records {
            r.validate(&batch.producer.platform, mode)?
        }
        batch.records.sort_by(|a, b| {
            (&a.account_id, a.effective_at, a.record_type != REWARD).cmp(&(
                &b.account_id,
                b.effective_at,
                b.record_type != REWARD,
            ))
        });
        Ok(batch)
    }
}
/// One batch belongs to one authenticated user. Duplicates still appear in the receipt and preview.
#[derive(Default)]
pub struct BatchKeys<'a>(HashMap<(&'a str, &'a str), &'a Record>);
impl<'a> BatchKeys<'a> {
    pub fn first(&mut self, r: &'a Record) -> Result<bool> {
        match self.0.entry((&r.account_id, &r.record_id)) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(r);
                Ok(true)
            }
            std::collections::hash_map::Entry::Occupied(entry) => {
                r.duplicate(entry.get())?;
                Ok(false)
            }
        }
    }
}
impl Record {
    fn validate(&self, platform: &str, mode: Mode) -> Result<()> {
        let fail = |msg: &str| schema(msg).at(&self.record_id, None);
        if !identifier(&self.account_id)
            || !valid_text(&self.record_id, 128)
            || !matches!(self.entity_type.as_str(), "item" | "agent")
            || !length(&self.acquisition_channel, 64)
        {
            return Err(invalid());
        }
        let reward = self.record_type == REWARD;
        let dispatch = reward
            && self
                .acquisition_channel
                .as_ref()
                .is_some_and(|s| s.contains("派遣"));
        if !dispatch && self.stamina_cost.is_some() {
            return Err(fail("stamina_cost is only allowed for dispatch rewards"));
        }
        if self.stamina_cost.is_some_and(|n| !(0..=MAX).contains(&n)) {
            return Err(invalid());
        }
        if let Some(hours) = self.dispatch_hours
            && (!(1..=MAX).contains(&hours)
                || !self
                    .stamina_cost
                    .is_some_and(|cost| (9 * hours..=10 * hours).contains(&cost)))
        {
            return Err(fail("dispatch_hours requires a matching stamina_cost"));
        }
        match (self.record_type.as_str(), self.snapshot_scope.as_deref()) {
            (REWARD, None) if self.entries.is_empty() => {
                return Err(fail("reward_delta requires at least one entry"));
            }
            (REWARD, Some(_)) => return Err(fail("reward_delta must not contain snapshot_scope")),
            (SNAPSHOT, Some("listed")) if self.entries.is_empty() => {
                return Err(fail("listed snapshots require at least one entry"));
            }
            (REWARD, None) | (SNAPSHOT, Some("full" | "listed")) => (),
            _ => return Err(invalid()),
        }
        let auto = platform.eq_ignore_ascii_case("maayuan")
            || self.record_id.to_ascii_lowercase().starts_with("maayuan:")
            || (self.record_id.starts_with("myshare:")
                && !self.record_id.starts_with("myshare:export:"));
        self.validate_auto(auto, mode)
    }
    fn validate_auto(&self, auto: bool, mode: Mode) -> Result<()> {
        let reward = self.record_type == REWARD;
        let mut ids = HashSet::new();
        for e in &self.entries {
            if !valid_text(&e.id, 128) || !length(&e.name, 256) || !(0..=MAX).contains(&e.count) {
                return Err(invalid());
            }
            let at = |error: Error| error.at(&self.record_id, Some(&e.id));
            if !ids.insert(&e.id) {
                return Err(at(schema(format!("Duplicate entry id: {}", e.id))));
            }
            if reward && e.count == 0 {
                return Err(at(schema("reward_delta count must be at least 1")));
            }
            if mode != Mode::Preview && auto && manual(&self.entity_type, &e.id) {
                return Err(at(err(
                    422,
                    "manual_item_import_forbidden",
                    format!(
                        "{}仅支持在网站手动记录或恢复网站备份，本次报告未导入",
                        e.name.as_ref().unwrap_or(&e.id)
                    ),
                )));
            }
        }
        Ok(())
    }
    pub fn correct_rewards(&mut self, body: &Value) -> Result<bool> {
        let entries = body["entries"]
            .as_array()
            .filter(|rows| !rows.is_empty() && body.as_object().is_some_and(|o| o.len() == 1))
            .ok_or_else(|| schema("请至少选择一项"))?;
        let current: HashMap<_, _> = self.entries.iter().map(|e| (e.id.as_str(), e.count)).collect();
        let mut changes = HashMap::new();
        for item in entries {
            let id = item["id"]
                .as_str()
                .filter(|id| !id.trim().is_empty() && item.as_object().is_some_and(|o| o.len() == 3))
                .ok_or_else(|| schema("请填写条目编号和整数数量"))?;
            let at = |e: Error| e.at(&self.record_id, Some(id));
            let integer = |key: &str| {
                item[key].as_i64().filter(|n| (1..=MAX).contains(n))
                    .ok_or_else(|| at(schema("数量必须在 1 到 2147483647 之间")))
            };
            if changes.insert(id, integer("count")?).is_some() {
                return Err(at(schema("条目编号不能重复")));
            }
            let expected = integer("expected_count")?;
            let count = current.get(id).ok_or_else(|| {
                at(err(404, "entry_not_found", "记录中没有这一项"))
            })?;
            if *count != expected {
                return Err(at(err(409, "entry_count_changed", "记录已变化，请重新读取后再改")));
            }
        }
        let mut changed = false;
        for entry in &mut self.entries {
            if let Some(&count) = changes.get(entry.id.as_str())
                && count != entry.count
            {
                entry.correct(count);
                changed = true;
            }
        }
        Ok(changed)
    }

    pub fn duplicate(&self, old: &Self) -> Result<()> {
        let by_id: HashMap<_, _> = old.entries.iter().map(|e| (&e.id, e)).collect();
        if self.account_id != old.account_id
            || self.record_id != old.record_id
            || self.record_type != old.record_type
            || self.entity_type != old.entity_type
            || self.effective_at != old.effective_at
            || self.acquisition_channel != old.acquisition_channel
            || self.stamina_cost != old.stamina_cost
            || self.dispatch_hours != old.dispatch_hours
            || self.snapshot_scope != old.snapshot_scope
            || self.entries.len() != old.entries.len()
            || !self.entries.iter().all(|e| {
                by_id.get(&e.id).is_some_and(|stored| {
                    stored.name == e.name
                        && (stored.original.unwrap_or(stored.count) == e.count
                            || (self.record_type == REWARD && stored.count == e.count))
                })
            })
        {
            return Err(err(
                409,
                "record_conflict",
                "record_id is already associated with different content",
            )
            .at(&self.record_id, None));
        }
        Ok(())
    }
}
#[derive(Default, Clone, Debug, Serialize)]
pub struct Balance {
    pub count: i64,
    pub listed_baseline_at: Option<Time>,
}
#[derive(Default, Clone, Debug)]
pub struct Stock {
    pub full: Option<Time>,
    pub entries: IndexMap<String, Balance>,
    pub updated: Option<Time>,
}
impl Stock {
    pub fn baseline(&self, entity: &str, id: &str) -> Option<Time> {
        let local = self.entries.get(id).and_then(|b| b.listed_baseline_at);
        if manual(entity, id) {
            local
        } else {
            local.max(self.full)
        }
    }
    pub fn apply(
        &mut self,
        r: &Record,
        ignored: &HashSet<String>,
        annotation: bool,
        now: Time,
    ) -> Result<&'static str> {
        let at = r.effective_at;
        let entity = &r.entity_type;
        let manual_id = |id: &str| manual(entity, id);
        let mut changed = false;
        let mut entries = r
            .entries
            .iter()
            .filter(|e| !ignored.contains(&e.id))
            .peekable();
        let full = r.snapshot_scope.as_deref() == Some("full");
        match r.record_type.as_str() {
            SNAPSHOT if full && self.full <= Some(at) => {
                let mut merged: IndexMap<_, _> = entries
                    .map(|e| {
                        (
                            e.id.clone(),
                            Balance {
                                count: e.count,
                                listed_baseline_at: manual_id(&e.id).then_some(at),
                            },
                        )
                    })
                    .collect();
                for (id, b) in std::mem::take(&mut self.entries) {
                    if b.listed_baseline_at > Some(at)
                        || (manual_id(&id) && !merged.contains_key(&id))
                    {
                        merged.insert(id, b);
                    }
                }
                self.full = Some(at);
                self.entries = merged;
                changed = true;
            }
            SNAPSHOT => {
                if !full && entries.peek().is_none() {
                    return Ok(HISTORY);
                }
                for e in entries {
                    if (!full || manual_id(&e.id)) && self.baseline(entity, &e.id) <= Some(at) {
                        self.entries.insert(
                            e.id.clone(),
                            Balance {
                                count: e.count,
                                listed_baseline_at: Some(at),
                            },
                        );
                        changed = true;
                    }
                }
                if !changed {
                    return Ok(SUPERSEDED);
                }
            }
            REWARD | "resource_delta" => {
                for e in entries {
                    let base =
                        self.baseline(if r.record_type == REWARD { entity } else { "" }, &e.id);
                    if r.record_type == "resource_delta" && base.is_none() {
                        return Err(err(
                            409,
                            "resource_replay_conflict",
                            if self.updated.is_none() {
                                "后续资源操作依赖这次盘点，无法撤销"
                            } else {
                                "后续资源操作缺少库存基准，无法撤销"
                            },
                        ));
                    }
                    if base >= Some(at) {
                        continue;
                    }
                    if annotation {
                        return Err(err(
                            409,
                            if base.is_none() {
                                "annotation_baseline_missing"
                            } else {
                                "annotation_would_change_stock"
                            },
                            format!(
                                "{}未被库存盘点覆盖，请回到盘点核对实际领取时间和库存后再补记",
                                e.name.as_ref().unwrap_or(&e.id)
                            ),
                        )
                        .at(&r.record_id, Some(&e.id)));
                    }
                    let b = self.entries.entry(e.id.clone()).or_default();
                    b.count = b.count.checked_add(e.count).ok_or_else(storage)?;
                    if r.record_type == "resource_delta" && !(0..=MAX).contains(&b.count) {
                        return Err(err(
                            409,
                            "resource_replay_conflict",
                            "后续资源操作依赖这笔收入，无法完成删除或恢复",
                        ));
                    }
                    changed = true;
                }
            }
            "consumption_delta" => {
                for e in entries {
                    let b = self.entries.get_mut(&e.id).ok_or_else(storage)?;
                    if e.count < 0 || b.count < e.count {
                        return Err(storage());
                    }
                    b.count -= e.count;
                }
                changed = true;
            }
            _ => return Err(storage()),
        }
        if changed {
            self.updated = Some(if matches!(r.record_type.as_str(), REWARD | SNAPSHOT) {
                now
            } else {
                at
            });
            Ok(APPLIED)
        } else {
            Ok(HISTORY)
        }
    }
}

pub fn day_start(day: &str, zone: &str) -> Result<Time> {
    use chrono::{NaiveDate, TimeZone};
    let date = day
        .parse::<NaiveDate>()
        .map_err(|_| schema("Invalid request parameter"))?
        .and_hms_opt(0, 0, 0)
        .ok_or_else(invalid)?;
    let bad = || err(422, "invalid_timezone", "Invalid timezone");
    if let Ok(tz) = zone.parse::<chrono_tz::Tz>() {
        if let Some(t) = tz.from_local_datetime(&date).earliest() {
            return Ok(t.to_utc());
        }
        // A zone can skip midnight or even an entire date.
        return chrono_tz::GapInfo::new(&date, &tz)
            .and_then(|gap| gap.end)
            .map(|v| v.to_utc())
            .ok_or_else(bad);
    }
    if zone == "Z" {
        return Ok(date.and_utc());
    }
    let offset = zone.parse::<chrono::FixedOffset>().map_err(|_| bad())?;
    if offset.local_minus_utc().abs() > 64800 {
        return Err(bad());
    }
    offset
        .from_local_datetime(&date)
        .single()
        .map(|d| d.to_utc())
        .ok_or_else(bad)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(n: i64) -> Time {
        Time::from_timestamp_millis(n).unwrap()
    }
    fn row(n: i64, scope: Option<&str>, pairs: &[(&str, i64)]) -> Record {
        Record {
            account_id: "a".into(),
            record_id: format!("r{n}"),
            record_type: if scope.is_some() { SNAPSHOT } else { REWARD }.into(),
            entity_type: "item".into(),
            acquisition_channel: None,
            stamina_cost: None,
            dispatch_hours: None,
            effective_at: t(n),
            snapshot_scope: scope.map(str::to_owned),
            entries: pairs
                .iter()
                .map(|(id, count)| Entry {
                    id: (*id).into(),
                    name: None,
                    count: *count,
                    original: None,
                })
                .collect(),
        }
    }
    fn apply(s: &mut Stock, r: &Record) -> &'static str {
        s.apply(r, &HashSet::new(), false, t(100)).unwrap()
    }
    #[test]
    fn committed_v2_example_is_an_exchange_document() {
        let v = serde_json::from_str(include_str!(
            "../../../backend/docs/inventory-import-example.json"
        ))
        .unwrap();
        let batch = Exchange::parse(v, Mode::Import).unwrap();
        assert!(batch.records.iter().any(|r| r.record_type == REWARD));
    }
    #[test]
    fn per_entry_baselines_and_late_rewards() {
        let mut s = Stock::default();
        apply(&mut s, &row(10, Some("full"), &[("a", 4), ("b", 2)]));
        apply(&mut s, &row(30, Some("listed"), &[("b", 9)]));
        assert_eq!(
            apply(&mut s, &row(20, None, &[("a", 2), ("b", 1)])),
            APPLIED
        );
        assert_eq!(s.entries["a"].count, 6);
        assert_eq!(s.entries["b"].count, 9);
        assert_eq!(apply(&mut s, &row(10, None, &[("a", 3)])), HISTORY);
        apply(&mut s, &row(25, Some("full"), &[]));
        assert!(!s.entries.contains_key("a"));
        assert_eq!(s.entries["b"].count, 9);
        assert_eq!(
            apply(&mut s, &row(23, Some("listed"), &[("a", 3)])),
            SUPERSEDED
        );
        assert_eq!(apply(&mut s, &row(24, Some("full"), &[])), SUPERSEDED);
    }
    #[test]
    fn manual_items_use_local_baseline_only() {
        let mut s = Stock::default();
        let id = "chuqiquegu";
        apply(&mut s, &row(50, Some("full"), &[("x", 3)]));
        apply(&mut s, &row(20, Some("full"), &[(id, 0), ("x", 7)]));
        assert_eq!(s.full, Some(t(50)));
        assert_eq!(s.entries["x"].count, 3);
        assert_eq!(s.entries[id].count, 0);
        apply(&mut s, &row(51, Some("full"), &[]));
        assert_eq!(apply(&mut s, &row(21, None, &[(id, 4)])), APPLIED);
        assert_eq!(s.entries[id].count, 4);
    }
    #[test]
    fn ignored_zero_remains_in_history_and_full_still_clears() {
        let mut s = Stock::default();
        let mut r = row(1, Some("listed"), &[("x", 0)]);
        r.entity_type = "agent".into();
        let ignore = HashSet::from(["x".into()]);
        assert_eq!(s.apply(&r, &ignore, false, t(2)).unwrap(), HISTORY);
        assert!(s.updated.is_none());
        r.snapshot_scope = Some("full".into());
        assert_eq!(s.apply(&r, &ignore, false, t(2)).unwrap(), APPLIED);
        assert_eq!(s.full, Some(t(1)));
        assert!(s.entries.is_empty());
        assert_eq!(r.entries.len(), 1)
    }
    #[test]
    fn repeated_keys_apply_once_per_account_and_conflicts_abort() {
        let r = row(2, None, &[("x", 3)]);
        let mut other = r.clone();
        other.account_id = "b".into();
        let mut conflict = r.clone();
        conflict.entries[0].count = 5;
        let mut keys = BatchKeys::default();
        let mut stock = Stock::default();
        for input in [&r, &r] {
            if keys.first(input).unwrap() {
                apply(&mut stock, input);
            }
        }
        assert_eq!(stock.entries["x"].count, 3);
        assert!(keys.first(&other).unwrap());
        assert_eq!(keys.first(&conflict).unwrap_err().code, "record_conflict");
    }
    #[test]
    fn corrected_reward_accepts_original_and_exported_counts_only() {
        let original = row(1, None, &[("x", 5), ("y", 2)]);
        let mut stored = original.clone();
        for (expected, count) in [(5, 4), (4, 3)] {
            let patch = json!({"entries":[{"id":"x","expected_count":expected,"count":count}]});
            assert!(stored.correct_rewards(&patch).unwrap());
        }
        original.duplicate(&stored).unwrap();
        let exported = row(1, None, &[("y", 2), ("x", 3)]);
        exported.duplicate(&stored).unwrap();
        assert!(row(1, None, &[("x", 4), ("y", 2)]).duplicate(&stored).is_err());
        let mut snapshot = row(1, Some("listed"), &[("x", 5)]);
        snapshot.entries[0].correct(3);
        assert!(row(1, Some("listed"), &[("x", 3)]).duplicate(&snapshot).is_err());
    }
    #[test]
    fn same_key_uses_original_count_and_unordered_entries() {
        let r = row(1, Some("listed"), &[("x", 2), ("y", 3)]);
        let mut old = r.clone();
        old.entries[0].original = Some(2);
        old.entries[0].count = 4;
        old.entries.reverse();
        r.duplicate(&old).unwrap();
        old.entries[0].count = 1;
        assert_eq!(r.duplicate(&old).unwrap_err().code, "record_conflict");
        let mut old = r.clone();
        old.entity_type = "agent".into();
        assert!(r.duplicate(&old).is_err());
    }
    #[test]
    fn dispatch_hours_are_optional_but_part_of_record_identity() {
        let mut v = json!({"format":"myshare-inventory-exchange","version":2,"producer":{"platform":"local"},"exported_at":t(10),"records":[row(1,None,&[("x",2)])]});
        v["records"][0]["acquisition_channel"] = json!("派遣-洛阳");
        v["records"][0]["dispatch_hours"] = json!(20);
        assert!(Exchange::parse(v.clone(), Mode::Import).is_err());
        v["records"][0]["stamina_cost"] = json!(180);
        let batch = Exchange::parse(v.clone(), Mode::Import).unwrap();
        assert_eq!(json!(batch.records[0])["dispatch_hours"], 20);
        for hours in [18, 19] {
            v["records"][0]["dispatch_hours"] = json!(hours);
            let other = Exchange::parse(v.clone(), Mode::Import).unwrap();
            assert!(batch.records[0].duplicate(&other.records[0]).is_err());
        }
        for hours in [
            Value::Null,
            json!(0),
            json!(17),
            json!(21),
            json!(i64::MAX),
            json!(19.5),
        ] {
            v["records"][0]["dispatch_hours"] = hours;
            assert!(Exchange::parse(v.clone(), Mode::Import).is_err());
        }
    }
    #[test]
    fn exchange_omission_null_value_and_stable_order() {
        let mut v = json!({"format":"myshare-inventory-exchange","version":2,"producer":{"platform":"local"},"exported_at":t(10),"records":[row(1,Some("full"),&[]),row(1,None,&[("x",2)])]});
        v["records"][1]["acquisition_channel"] = json!("日常派遣-洛阳");
        let batch = Exchange::parse(v.clone(), Mode::Import).unwrap();
        assert_eq!(batch.records[0].record_type, REWARD);
        assert!(json!(batch.records[0]).get("stamina_cost").is_none());
        v["records"][1]["stamina_cost"] = Value::Null;
        assert!(Exchange::parse(v.clone(), Mode::Import).is_err());
        v["records"][1]["stamina_cost"] = json!(0);
        let zero = Exchange::parse(v.clone(), Mode::Import).unwrap();
        assert!(zero.records[0].duplicate(&batch.records[0]).is_err());
        v["records"][1]["entries"][0]["name"] = Value::Null;
        assert!(Exchange::parse(v.clone(), Mode::Import).is_err());
        v["records"][1]["entries"][0]["name"] = json!("x");
        assert!(Exchange::parse(v.clone(), Mode::Import).is_ok());
        v["records"][1]["snapshot_scope"] = Value::Null;
        assert!(Exchange::parse(v.clone(), Mode::Import).is_err());
        v["version"] = json!(1);
        assert_eq!(
            Exchange::parse(v, Mode::Import).unwrap_err().code,
            "unsupported_version"
        );
    }
    #[test]
    fn annotation_requires_coverage_and_cannot_increment() {
        let mut s = Stock::default();
        let r = row(5, None, &[("x", 1)]);
        assert_eq!(
            s.apply(&r, &HashSet::new(), true, t(6)).unwrap_err().code,
            "annotation_baseline_missing"
        );
        apply(&mut s, &row(4, Some("full"), &[]));
        assert_eq!(
            s.apply(&r, &HashSet::new(), true, t(6)).unwrap_err().code,
            "annotation_would_change_stock"
        );
        apply(&mut s, &row(5, Some("full"), &[]));
        assert_eq!(s.apply(&r, &HashSet::new(), true, t(6)).unwrap(), HISTORY);
        assert!(s.entries.is_empty());
    }
    #[test]
    fn draw_retry_and_monthly_exchange_are_canonical() {
        let mut v = json!({"account_id":"a","game":"g","operation_id":"key","expected_inventory_revision":0,"action":"exchange","ticket_id":"fuchuan","quantity":10,"channel":"monthly-shop"});
        let old = draw::DrawRequest::parse(v.clone(), t(1)).unwrap();
        assert_eq!(serde_json::to_string(&old).unwrap(), v.to_string());
        v["entity_type"] = json!("item");
        let req = draw::DrawRequest::parse(v.clone(), t(1)).unwrap();
        assert_eq!(
            serde_json::to_string(&req).unwrap(),
            serde_json::to_string(&old).unwrap()
        );
        let (_, changes) = req.item_changes().unwrap();
        assert_eq!(changes[0].count, -1600);
        assert_eq!(changes[1].count, 10);
        v["user_id"] = json!("x");
        assert!(draw::DrawRequest::parse(v, t(1)).is_err());
    }
    #[test]
    fn day_boundaries_use_local_zone() {
        let start = day_start("2025-03-09", "America/New_York").unwrap();
        let end = day_start("2025-03-10", "America/New_York").unwrap();
        assert_eq!((end - start).num_hours(), 23);
        assert_eq!(
            day_start("2025-01-01", "invalid").unwrap_err().code,
            "invalid_timezone"
        );
    }
}
