use crate::admin::Names;
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};

pub type Time = DateTime<Utc>;
pub const RESERVED: TimeDelta = TimeDelta::hours(72);

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Mode { Closed, Beta, Open }

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SnapshotStatus { Empty, Building, Ready }

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status { Waiting, Active, Withdrawn }

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Pool { ShareReserved, Public }

#[derive(Debug, PartialEq)]
pub enum Error {
    Business(i32, String),
    Refused(u16, &'static str, String),
    Temporary,
    Retry,
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<crate::admin::Error> for Error {
    fn from(e: crate::admin::Error) -> Self {
        match e { crate::admin::Error::Business(n, s) => Self::Business(n, s), crate::admin::Error::Storage => Self::Temporary }
    }
}

pub fn fail(status: u16, code: &'static str, message: impl Into<String>) -> Error {
    Error::Refused(status, code, message.into())
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Campaign {
    #[serde(rename = "_id")]
    pub id: String,
    pub access_mode: Mode,
    pub public_opened_at: Option<Time>,
    pub admissions_paused: bool,
    pub pause_reason: Option<String>,
    pub starts_at: Time,
    pub reserved_until: Time,
    pub initial_capacity: i32,
    pub capacity: i32,
    pub reserved_initial: i32,
    pub reserved_remaining: i32,
    pub reserved_granted_count: i32,
    pub released_count: i32,
    pub released_at: Option<Time>,
    pub granted_count: i32,
    pub next_queue_sequence: i64,
    pub allocation_revision: i64,
    pub config_version: i64,
    pub snapshot_id: Option<String>,
    pub snapshot_status: SnapshotStatus,
    pub snapshot_at: Option<Time>,
    pub snapshot_locked_at: Option<Time>,
    pub snapshot_count: i64,
    pub snapshot_source_note: String,
    pub rules_version: String,
    pub announcement_timezone: String,
    pub updated_at: Time,
}

impl Campaign {
    pub fn closed(id: &str) -> Self {
        Self {
            id: id.into(), access_mode: Mode::Closed, public_opened_at: None, admissions_paused: true,
            pause_reason: None, starts_at: Time::UNIX_EPOCH, reserved_until: Time::UNIX_EPOCH + RESERVED,
            initial_capacity: 100, capacity: 100, reserved_initial: 25, reserved_remaining: 25,
            reserved_granted_count: 0, released_count: 0, released_at: None, granted_count: 0,
            next_queue_sequence: 0, allocation_revision: 0, config_version: 0, snapshot_id: None,
            snapshot_status: SnapshotStatus::Empty, snapshot_at: None, snapshot_locked_at: None,
            snapshot_count: 0, snapshot_source_note: String::new(), rules_version: "v1".into(),
            announcement_timezone: "Asia/Shanghai".into(), updated_at: Time::UNIX_EPOCH,
        }
    }

    pub fn local(id: &str, now: Time) -> Self {
        let starts_at = now - TimeDelta::seconds(60);
        Self {
            access_mode: Mode::Beta, admissions_paused: false, starts_at, reserved_until: starts_at + RESERVED,
            snapshot_id: Some("local-all-active".into()), snapshot_status: SnapshotStatus::Ready,
            snapshot_at: Some(now), snapshot_locked_at: Some(now), updated_at: now,
            snapshot_source_note: "LOCAL TEST: all active accounts simulate frozen Share eligibility; formal beta data is isolated.".into(),
            ..Self::closed(id)
        }
    }

    pub fn ready(&self) -> bool {
        self.snapshot_status == SnapshotStatus::Ready && self.snapshot_locked_at.is_some() && self.snapshot_id.is_some()
    }

    pub fn started(&self, now: Time) -> bool {
        self.access_mode == Mode::Beta && self.ready() && now >= self.starts_at
    }

    pub fn reserved(&self, now: Time) -> i32 {
        if now >= self.reserved_until { 0 } else { self.reserved_remaining }
    }

    pub fn public(&self, now: Time) -> i32 { self.capacity - self.granted_count - self.reserved(now) }

    pub fn state(&self, now: Time, waiting: bool) -> &'static str {
        if self.access_mode == Mode::Open { "OPEN_ACCESS" }
        else if self.access_mode == Mode::Closed || !self.ready() { "CLOSED" }
        else if now < self.starts_at { "NOT_STARTED" }
        else if self.admissions_paused { "PAUSED" }
        else if self.public(now) > 0 && waiting { "ALLOCATION_PENDING" }
        else if self.public(now) > 0 { "OPEN_REGISTRATION" }
        else if self.reserved(now) > 0 { "PUBLIC_FULL_RESERVED_REMAIN" }
        else { "FULL" }
    }

    pub fn check(&self) -> Result<()> {
        let reserved = i64::from(self.reserved_remaining);
        if !(100..=200).contains(&self.initial_capacity) || self.initial_capacity % 4 != 0
            || self.capacity < self.initial_capacity || self.reserved_initial != self.initial_capacity / 4
            || self.reserved_granted_count < 0 || self.released_count < 0 || reserved < 0
            || self.granted_count < self.reserved_granted_count
            || i64::from(self.granted_count) + reserved > i64::from(self.capacity)
            || reserved + i64::from(self.reserved_granted_count) + i64::from(self.released_count) != i64::from(self.reserved_initial)
            || self.starts_at.checked_add_signed(RESERVED) != Some(self.reserved_until)
            || self.public_opened_at.is_some() && self.access_mode == Mode::Beta
        { return Err(Error::Temporary); }
        Ok(())
    }

    pub fn release(&mut self, now: Time) {
        if now >= self.reserved_until && self.released_at.is_none() {
            self.released_count += self.reserved_remaining;
            self.reserved_remaining = 0;
            self.released_at = Some(now);
        }
    }

    pub fn assign(&mut self, entry: &mut Enrollment, pool: Pool, trigger: &str, now: Time) -> Result<()> {
        if !self.started(now) || self.admissions_paused || entry.status != Status::Waiting || entry.campaign_id != self.id {
            return Err(Error::Temporary);
        }
        match pool {
            Pool::ShareReserved if self.reserved(now) > 0 && entry.share_snapshot_eligible => {
                self.reserved_remaining -= 1;
                self.reserved_granted_count += 1;
            }
            Pool::Public if self.public(now) > 0 => {}
            _ => return Err(Error::Temporary),
        }
        self.granted_count += 1;
        entry.status = Status::Active;
        entry.slot_pool = Some(pool);
        entry.grant_trigger = Some(trigger.into());
        entry.granted_at = Some(now);
        self.check()
    }

    pub fn detach(&mut self, entry: &mut Enrollment, now: Time) {
        if entry.status == Status::Active {
            self.granted_count -= 1;
            if entry.slot_pool == Some(Pool::ShareReserved) {
                self.reserved_granted_count -= 1;
                if now < self.reserved_until { self.reserved_remaining += 1; } else { self.released_count += 1; }
            }
        }
        entry.withdraw(now, "ADMIN_BYPASS");
    }

    pub fn update(&mut self, change: &Change, reason: &str, version: i64, limit: i32, now: Time) -> Result<()> {
        if version != self.config_version { return Err(fail(409, "beta_config_conflict", "配置已更新，请刷新后重试。")); }
        match *change {
            Change::Admissions(paused) => {
                self.admissions_paused = paused;
                self.pause_reason = paused.then(|| reason.trim().into());
            }
            Change::Capacity(target) => {
                if target < self.capacity {
                    return Err(fail(422, "beta_capacity_invalid", format!("目标容量不能低于当前容量（当前 {} 人）。", self.capacity)));
                }
                if target > limit {
                    return Err(fail(422, "beta_capacity_invalid", format!("目标容量超过系统安全上限（最多 {limit} 人）。")));
                }
                self.capacity = target;
            }
            Change::Mode(mode) => {
                if mode == Mode::Beta && (!self.ready() || self.public_opened_at.is_some()) {
                    return Err(fail(409, "beta_state_conflict", "须先锁定快照；正式开放后不能回到旧内测配额。"));
                }
                if mode == Mode::Open { self.public_opened_at.get_or_insert(now); }
                self.access_mode = mode;
            }
        }
        self.config_version = self.config_version.checked_add(1).ok_or(Error::Temporary)?;
        Ok(())
    }
}

pub enum Change { Admissions(bool), Capacity(i32), Mode(Mode) }

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Enrollment {
    #[serde(rename = "_id")]
    pub id: String,
    pub campaign_id: String,
    pub user_id: String,
    pub status: Status,
    pub share_snapshot_eligible: bool,
    pub snapshot_id: Option<String>,
    pub queue_sequence: i64,
    pub joined_at: Time,
    pub created_at: Time,
    pub granted_at: Option<Time>,
    pub slot_pool: Option<Pool>,
    pub grant_trigger: Option<String>,
    pub accepted_rules_version: String,
    pub accepted_at: Time,
    #[serde(default)]
    pub intent_tags: Names,
    pub withdrawn_at: Option<Time>,
    pub withdraw_reason: Option<String>,
}

impl Enrollment {
    pub fn withdraw(&mut self, now: Time, reason: &str) {
        self.status = Status::Withdrawn;
        self.withdrawn_at = Some(now);
        self.withdraw_reason = Some(reason.into());
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Join {
    pub campaign_id: String,
    pub rules_version: String,
    pub accepted_terms: bool,
    pub accept_waitlist: bool,
    pub intent_tags: Names,
}

impl Join {
    pub fn validate(&self) -> Result<()> {
        if !self.accepted_terms || !self.accept_waitlist {
            return Err(fail(400, "beta_terms_required", "请确认测试须知及满额后自动候补。"));
        }
        if self.intent_tags.iter().any(|s| !matches!(s.as_str(),
            "MAAYUAN_SYNC" | "INVENTORY_REWARDS" | "GROWTH_PLANNER" | "BOX_SHARE" | "MOBILE_VIEW"))
        { return Err(fail(400, "beta_intent_invalid", "请选择有效的体验方向。")); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deadline_is_inclusive_and_release_is_once_even_when_paused() {
        let mut c = Campaign::local("local", Time::UNIX_EPOCH);
        let end = c.reserved_until;
        c.granted_count = 91;
        c.reserved_granted_count = 16;
        c.reserved_remaining = 9;
        assert_eq!(c.state(end - TimeDelta::milliseconds(1), true), "PUBLIC_FULL_RESERVED_REMAIN");
        assert_eq!(c.state(end, true), "ALLOCATION_PENDING");
        c.admissions_paused = true;
        c.release(end);
        c.release(end + TimeDelta::seconds(1));
        assert_eq!((c.released_count, c.public(end), c.released_at), (9, 9, Some(end)));
        c.check().unwrap();
        c.granted_count = 101;
        assert!(c.check().is_err());
    }

    #[test]
    fn capacity_and_first_public_open_are_monotonic() {
        let t = Time::UNIX_EPOCH;
        let mut c = Campaign::local("local", t);
        c.update(&Change::Capacity(2000), "扩容", 0, 2000, t).unwrap();
        assert_eq!(c.reserved_remaining, 25);
        assert!(c.update(&Change::Capacity(2001), "扩容", 1, 2000, t).is_err());
        assert!(c.update(&Change::Capacity(1999), "缩容", 1, 2000, t).is_err());
        assert!(c.update(&Change::Mode(Mode::Open), "过期", 0, 2000, t).is_err());
        c.update(&Change::Mode(Mode::Open), "开放", 1, 2000, t).unwrap();
        assert!(c.update(&Change::Mode(Mode::Beta), "退回", 2, 2000, t).is_err());
    }
}
