//! A reserve is an observation. Only a claim creates a stock delta.
use super::*;
use chrono::{Duration, Months, NaiveDate, TimeZone};
use chrono_tz::Asia::Shanghai;
use sha2::{Digest, Sha256};

const LIMIT: i32 = 1_000_000;
const MAX_VERSION: i64 = 9_007_199_254_740_990;
pub const MONTHLY: &str = "yuanhub:daily-whitecoin:monthly-card:";

pub fn conflict(message: &str) -> Error {
    err(409, "mailbox_claim_conflict", message)
}
pub fn stale_reserve() -> Error {
    err(
        409,
        "mailbox_reserve_conflict",
        "邮箱储备已变更或账号已删除，请重新读取后核对",
    )
}
pub fn business_day(at: Time) -> NaiveDate {
    (at.with_timezone(&Shanghai) - Duration::hours(5)).date_naive()
}
pub fn start(day: NaiveDate) -> Result<Time> {
    Shanghai
        .from_local_datetime(&day.and_hms_opt(5, 0, 0).ok_or_else(storage)?)
        .earliest()
        .map(|t| t.to_utc())
        .ok_or_else(storage)
}
pub fn day(s: &str) -> Result<NaiveDate> {
    s.parse::<NaiveDate>()
        .ok()
        .filter(|v| s.len() == 10 && v.to_string() == s)
        .ok_or_else(|| schema("请输入有效日期"))
}
pub fn monthly_day(r: &Record) -> Result<Option<NaiveDate>> {
    let Some(s) = r
        .record_id
        .strip_prefix(MONTHLY)
        .filter(|_| r.record_type == REWARD)
    else {
        return Ok(None);
    };
    let date = day(s)?;
    if date != business_day(r.effective_at) {
        return Err(schema("月卡记录日期与发生时间不一致"));
    }
    Ok(Some(date))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Coins,
    Tickets,
}
pub const KINDS: [Kind; 2] = [Kind::Coins, Kind::Tickets];
impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Coins => "coins",
            Self::Tickets => "tickets",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mail {
    pub count: i32,
    pub coins_per_mail: i32,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Schedule {
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub coins_per_mail: i32,
    pub through_date: Option<NaiveDate>,
}
impl Schedule {
    pub fn next(&self) -> Option<NaiveDate> {
        let next = match self.through_date {
            Some(d) => self.start_date.max(d.succ_opt()?),
            None => self.start_date,
        };
        (next <= self.end_date).then_some(next)
    }
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reserve {
    pub mails: Vec<Mail>,
    pub tickets: i32,
    pub version: i64,
    pub updated: Option<Time>,
    pub coins_schedule: Option<Schedule>,
    pub tickets_schedule: Option<Schedule>,
}
impl Reserve {
    pub fn response(&self, account: &str, markers: Option<(i64, i64)>) -> Value {
        json!({"account_id":account,"white_coin_mails":self.mails,"fu_chuan_mail_count":self.tickets,
            "version":self.version,"updated_at":self.updated,"inventory_revision":markers.map(|v|v.0),
            "inventory_record_count":markers.map(|v|v.1),"white_coin_schedule":self.coins_schedule,
            "fu_chuan_schedule":self.tickets_schedule})
    }
    pub fn schedule(&self, kind: Kind) -> Option<&Schedule> {
        match kind {
            Kind::Coins => self.coins_schedule.as_ref(),
            Kind::Tickets => self.tickets_schedule.as_ref(),
        }
    }
    pub fn due(&self, today: NaiveDate) -> Option<NaiveDate> {
        KINDS
            .into_iter()
            .filter_map(|k| self.schedule(k)?.next())
            .min()
            .filter(|d| *d <= today)
    }
    pub fn count(&self, kind: Kind, amount: i32) -> i64 {
        match kind {
            Kind::Coins => self
                .mails
                .iter()
                .filter(|m| m.coins_per_mail == amount)
                .map(|m| i64::from(m.count))
                .sum(),
            Kind::Tickets => self.tickets.into(),
        }
    }
    pub fn tracked_reductions(
        &self,
        after: &Self,
        kind: Kind,
        amount: i32,
        pending: usize,
    ) -> usize {
        let remaining = after.count(kind, amount);
        (self.count(kind, amount).min(pending as i64) - remaining).max(0) as usize
    }
    pub fn validate_capacity(&self) -> Result<()> {
        for kind in KINDS {
            let Some(s) = self.schedule(kind) else {
                continue;
            };
            let Some(next) = s.next() else { continue };
            let count = match kind {
                Kind::Tickets => self.tickets,
                Kind::Coins => self
                    .mails
                    .iter()
                    .find(|m| m.coins_per_mail == s.coins_per_mail)
                    .map_or(0, |m| m.count),
            };
            if i64::from(count) + (s.end_date - next).num_days() + 1 > i64::from(LIMIT) {
                return Err(schema(
                    "当前封数与剩余累计封数超过上限，请减少封数或缩短截止日期",
                ));
            }
        }
        Ok(())
    }
    // A tracked or manually included day advances the schedule without adding stock again.
    pub fn advance(&mut self, kind: Kind, date: NaiveDate, add: bool) -> Result<()> {
        let s = match kind {
            Kind::Coins => &mut self.coins_schedule,
            Kind::Tickets => &mut self.tickets_schedule,
        }
        .as_mut()
        .ok_or_else(storage)?;
        if s.next() != Some(date) {
            return Err(storage());
        }
        if add {
            match kind {
                Kind::Tickets => {
                    if self.tickets >= LIMIT {
                        return Err(schema("符传邮件已达上限，请先调整储备"));
                    }
                    self.tickets += 1;
                }
                Kind::Coins => {
                    if let Some(m) = self
                        .mails
                        .iter_mut()
                        .find(|m| m.coins_per_mail == s.coins_per_mail)
                    {
                        if m.count >= LIMIT {
                            return Err(schema("白金币邮件已达上限，请先调整储备"));
                        }
                        m.count += 1;
                    } else {
                        if self.mails.len() >= 20 {
                            return Err(schema("邮件分组已达20组，请先整理储备"));
                        }
                        self.mails.push(Mail {
                            count: 1,
                            coins_per_mail: s.coins_per_mail,
                        });
                    }
                }
            }
        }
        s.through_date = Some(date);
        Ok(())
    }
    pub fn stamp(&mut self, at: Time) -> Result<()> {
        if self.version >= MAX_VERSION {
            return Err(schema("邮件储备版本已达上限"));
        }
        self.update(at);
        Ok(())
    }
    fn update(&mut self, at: Time) {
        self.version += 1;
        self.updated = self
            .updated
            .max(Time::from_timestamp_millis(at.timestamp_millis()));
    }
    pub fn deduct_daily(&self, record: &Record, amount: i32, at: Time) -> Result<Self> {
        if record.entity_type != "item"
            || !matches!(&record.entries[..],[e] if e.id=="baijinbi" && e.count==i64::from(amount))
        {
            return Err(schema(
                "领取数量须与该日邮件的单封奖励一致，请在邮件管理中核对",
            ));
        }
        let mut after = self.clone();
        let row = after
            .mails
            .iter_mut()
            .find(|m| m.coins_per_mail == amount && m.count > 0)
            .ok_or_else(|| conflict("邮件封数已变化，请重新读取"))?;
        row.count -= 1;
        after.stamp(at)?;
        Ok(after)
    }
}
fn fields(v: &Value, required: &[&str], optional: &[&str]) -> bool {
    v.as_object().is_some_and(|obj| {
        required.iter().all(|k| obj.contains_key(*k))
            && obj
                .keys()
                .all(|k| required.contains(&k.as_str()) || optional.contains(&k.as_str()))
    })
}
fn count(v: &Value) -> Option<i32> {
    v.as_i64()
        .filter(|n| (0..=i64::from(LIMIT)).contains(n))
        .map(|n| n as i32)
}
fn version(v: &Value) -> Option<i64> {
    v["expected_version"]
        .as_i64()
        .filter(|n| (0..=MAX_VERSION).contains(n))
}
fn schedule(
    node: Option<&Value>,
    old: Option<&Schedule>,
    coins: bool,
    today: NaiveDate,
) -> Result<Option<Schedule>> {
    let Some(v) = node else {
        return Ok(old.cloned());
    };
    if v.is_null() {
        return Ok(None);
    }
    let keys: &[&str] = if coins {
        &["start_date", "end_date", "coins_per_mail"]
    } else {
        &["start_date", "end_date"]
    };
    if !fields(v, keys, &[]) {
        return Err(schema("自动累计设置无效"));
    }
    let start_date = day(v["start_date"].as_str().unwrap_or_default())?;
    let end_date = day(v["end_date"].as_str().unwrap_or_default())?;
    let coins_per_mail = if coins {
        count(&v["coins_per_mail"])
            .filter(|n| *n > 0)
            .ok_or_else(|| schema("自动累计的单封奖励须为1至1000000的整数"))?
    } else {
        0
    };
    if end_date < start_date
        || end_date
            > today
                .checked_add_months(Months::new(120))
                .ok_or_else(storage)?
    {
        return Err(schema("截止日期须不早于首次日期，且不超过未来10年"));
    }
    if old.is_none_or(|s| s.start_date != start_date) && start_date < today {
        return Err(schema("首次累计日期不能早于当前业务日"));
    }
    let through_date = match old {
        Some(s) if s.end_date < today && end_date > s.end_date => Some(
            s.through_date
                .unwrap_or(s.start_date)
                .max(today.pred_opt().ok_or_else(storage)?),
        ),
        _ => old.and_then(|s| s.through_date),
    };
    Ok(Some(Schedule {
        start_date,
        end_date,
        coins_per_mail,
        through_date,
    }))
}
pub struct Save<'a> {
    body: &'a Value,
    expected: i64,
    mails: Vec<Mail>,
    tickets: i32,
    pub included: HashSet<Kind>,
}
impl<'a> Save<'a> {
    pub fn parse(v: &'a Value) -> Result<Self> {
        let bad = || schema("邮箱储备字段不正确");
        if !fields(
            v,
            &[
                "expected_version",
                "white_coin_mails",
                "fu_chuan_mail_count",
            ],
            &[
                "white_coin_schedule",
                "fu_chuan_schedule",
                "manual_today_included",
            ],
        ) {
            return Err(bad());
        }
        let mut included = HashSet::new();
        if let Some(list) = v.get("manual_today_included") {
            let invalid = || schema("今日已计入封数的邮件类型无效");
            for item in list.as_array().ok_or_else(invalid)? {
                let kind = KINDS
                    .into_iter()
                    .find(|k| item == k.key())
                    .ok_or_else(invalid)?;
                if !included.insert(kind) {
                    return Err(invalid());
                }
            }
        }
        let expected = version(v).ok_or_else(|| schema("储备版本不正确，请重新读取"))?;
        let rows = v["white_coin_mails"]
            .as_array()
            .filter(|rows| rows.len() <= 20)
            .ok_or_else(|| schema("白金币邮件最多填写20行"))?;
        let amount =
            |v: &Value| count(v).ok_or_else(|| schema("封数及每封奖励须为0至1000000的整数"));
        let mut mails = vec![];
        for row in rows {
            if !fields(row, &["count", "coins_per_mail"], &[]) {
                return Err(bad());
            }
            mails.push(Mail {
                count: amount(&row["count"])?,
                coins_per_mail: amount(&row["coins_per_mail"])?,
            });
        }
        Ok(Self {
            body: v,
            expected,
            mails,
            tickets: amount(&v["fu_chuan_mail_count"])?,
            included,
        })
    }
    pub fn replacement(&self, old: &Reserve, at: Time) -> Result<Option<Reserve>> {
        if old.version != self.expected {
            return Err(stale_reserve());
        }
        let today = business_day(at);
        let mut next = Reserve {
            mails: self.mails.clone(),
            tickets: self.tickets,
            version: old.version,
            updated: old.updated,
            coins_schedule: schedule(
                self.body.get("white_coin_schedule"),
                old.coins_schedule.as_ref(),
                true,
                today,
            )?,
            tickets_schedule: schedule(
                self.body.get("fu_chuan_schedule"),
                old.tickets_schedule.as_ref(),
                false,
                today,
            )?,
        };
        if next.coins_schedule.as_ref().is_some_and(|s| {
            !next
                .mails
                .iter()
                .any(|m| m.coins_per_mail == s.coins_per_mail)
        }) {
            return Err(schema("请保留自动累计对应的单封奖励分组，或关闭自动累计"));
        }
        if old.updated.is_some() && &next == old {
            return Ok(None);
        }
        next.update(at);
        Ok(Some(next))
    }
}

pub struct Claim {
    expected: i64,
    pub id: String,
    selection: Option<(Vec<i32>, i32)>,
}
impl Claim {
    pub fn parse(v: &Value) -> Result<Self> {
        let bad = || schema("邮件领取参数无效，请重新读取储备");
        if !fields(v, &["expected_version", "operation_id"], &["selection"]) {
            return Err(bad());
        }
        let expected = version(v).ok_or_else(bad)?;
        let operation = v["operation_id"]
            .as_str()
            .filter(|s| {
                (1..=64).contains(&s.len())
                    && s.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            })
            .ok_or_else(bad)?;
        let mut id = format!("yuanhub:mail:{expected}:{operation}");
        let selection = if let Some(s) = v.get("selection") {
            let bad = || schema("请选择正确的邮件领取封数");
            if !fields(s, &["white_coin_mail_counts", "fu_chuan_mail_count"], &[]) {
                return Err(bad());
            }
            let coins = s["white_coin_mail_counts"]
                .as_array()
                .filter(|a| a.len() <= 20)
                .ok_or_else(bad)?
                .iter()
                .map(count)
                .collect::<Option<Vec<_>>>()
                .ok_or_else(bad)?;
            let tickets = count(&s["fu_chuan_mail_count"]).ok_or_else(bad)?;
            let counts = coins
                .iter()
                .map(i32::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let digest = Sha256::digest(format!("{counts}:{tickets}"));
            id.push(':');
            id.push_str(&hex::encode(&digest[..16]));
            Some((coins, tickets))
        } else {
            None
        };
        Ok(Self {
            expected,
            id,
            selection,
        })
    }
    pub fn apply(&self, account: &str, old: &Reserve, at: Time) -> Result<(Reserve, Exchange)> {
        if old.version != self.expected {
            return Err(conflict("邮件储备已变更，请重新读取后核对"));
        }
        let (counts, tickets) = self
            .selection
            .clone()
            .unwrap_or_else(|| (old.mails.iter().map(|m| m.count).collect(), old.tickets));
        if counts.len() != old.mails.len()
            || tickets > old.tickets
            || counts.iter().zip(&old.mails).any(|(n, m)| *n > m.count)
        {
            return Err(schema("领取封数不能超过已保存储备"));
        }
        let mut next = old.clone();
        let mut coins = 0_i64;
        for (n, m) in counts.into_iter().zip(&mut next.mails) {
            coins = coins
                .checked_add(i64::from(n) * i64::from(m.coins_per_mail))
                .ok_or_else(storage)?;
            m.count -= n;
        }
        next.tickets -= tickets;
        let mut entries = vec![];
        for (id, name, total) in [
            ("baijinbi", "白金币", coins),
            ("fuchuan", "符传", i64::from(tickets) * 3),
        ] {
            if total > MAX {
                return Err(schema("邮件奖励超过支持上限，请分批维护储备"));
            }
            if total > 0 {
                entries.push(json!({"id":id,"name":name,"count":total}));
            }
        }
        if entries.is_empty() {
            return Err(schema("没有可记录领取的邮件奖励"));
        }
        next.update(at);
        let batch = Exchange::parse(
            json!({
                "format":"myshare-inventory-exchange","version":2,"producer":{"platform":"yuanhub"},
                "exported_at":next.updated,"records":[{"account_id":account,"record_id":self.id,
                "record_type":REWARD,"entity_type":"item","acquisition_channel":"邮件领取",
                "effective_at":next.updated,"entries":entries}]
            }),
            Mode::Import,
        )?;
        Ok((next, batch))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(s: &str) -> Time {
        instant(s, "test").unwrap()
    }
    fn row(n: i32) -> Mail {
        Mail {
            count: n,
            coins_per_mail: 90,
        }
    }
    fn reserve() -> Reserve {
        Reserve {
            mails: vec![
                row(2),
                Mail {
                    count: 1,
                    coins_per_mail: 65,
                },
            ],
            tickets: 2,
            version: 1,
            ..Default::default()
        }
    }
    #[test]
    fn cutover_precision_and_monotone_observations() {
        let before = at("2026-11-02T20:59:59.999999999Z");
        let after = at("2026-11-02T21:00:00Z");
        assert_eq!(business_day(before), day("2026-11-02").unwrap());
        assert_eq!(business_day(after), day("2026-11-03").unwrap());
        assert_eq!(start(business_day(after)).unwrap(), after);
        let mut r = reserve();
        r.stamp(before).unwrap();
        assert_eq!(r.updated, Some(at("2026-11-02T20:59:59.999Z")));
        r.stamp(after).unwrap();
        r.stamp(before).unwrap();
        assert_eq!(r.updated, Some(after));
        assert!(day("2026-02-29").is_err());
        assert!(day("2026-2-03").is_err());
    }
    #[test]
    fn both_schedules_share_daily_version_and_skip_tracked_days() {
        let from = day("2026-11-01").unwrap();
        let end = day("2026-11-03").unwrap();
        let mut r = reserve();
        let s = Schedule {
            start_date: from,
            end_date: end,
            coins_per_mail: 90,
            through_date: None,
        };
        r.coins_schedule = Some(s.clone());
        r.tickets_schedule = Some(Schedule {
            coins_per_mail: 0,
            ..s
        });
        while let Some(d) = r.due(end) {
            r.advance(Kind::Coins, d, d != from).unwrap();
            r.advance(Kind::Tickets, d, true).unwrap();
            r.stamp(start(d).unwrap()).unwrap();
        }
        assert_eq!((r.version, r.mails[0].count, r.tickets), (4, 4, 5));
        assert_eq!(r.due(end.succ_opt().unwrap()), None);
        assert!(r.advance(Kind::Coins, end, true).is_err());
        let renewed = schedule(
            Some(&json!({"start_date":"2026-11-01","end_date":"2026-11-10","coins_per_mail":65})),
            r.coins_schedule.as_ref(),
            true,
            day("2026-11-08").unwrap(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(renewed.next(), Some(day("2026-11-08").unwrap()));
    }
    #[test]
    fn save_is_strict_and_distinguishes_omission_from_null() {
        let mut body = json!({"expected_version":0,"white_coin_mails":[{"count":1000000,"coins_per_mail":90}],
            "fu_chuan_mail_count":1,"white_coin_schedule":{"start_date":"2026-11-01","end_date":"2026-11-01","coins_per_mail":90}});
        let now = at("2026-11-01T00:00:00Z");
        let mut r = Save::parse(&body)
            .unwrap()
            .replacement(&Reserve::default(), now)
            .unwrap()
            .unwrap();
        assert!(r.validate_capacity().is_err());
        r.advance(Kind::Coins, business_day(now), false).unwrap();
        r.validate_capacity().unwrap();
        body["expected_version"] = json!(1);
        body.as_object_mut().unwrap().remove("white_coin_schedule");
        assert!(
            Save::parse(&body)
                .unwrap()
                .replacement(&r, now)
                .unwrap()
                .is_none()
        );
        body["white_coin_schedule"] = Value::Null;
        assert!(
            Save::parse(&body)
                .unwrap()
                .replacement(&r, now)
                .unwrap()
                .unwrap()
                .coins_schedule
                .is_none()
        );
        for v in [
            json!(1.1),
            json!("1"),
            json!(-1),
            json!(1000001),
            Value::Null,
        ] {
            body["fu_chuan_mail_count"] = v;
            assert!(Save::parse(&body).is_err());
        }
        body["fu_chuan_mail_count"] = json!(1);
        body["manual_today_included"] = json!(["coins", "coins"]);
        assert!(Save::parse(&body).is_err());
    }
    #[test]
    fn partial_receipt_and_equal_baseline() {
        let mut body = json!({"operation_id":"op","expected_version":1,
            "selection":{"white_coin_mail_counts":[1,0],"fu_chuan_mail_count":1}});
        let c = Claim::parse(&body).unwrap();
        let at = at("2026-11-01T00:00:00.456987Z");
        assert_eq!(
            c.id,
            format!(
                "yuanhub:mail:1:op:{}",
                hex::encode(&Sha256::digest(b"1,0:1")[..16])
            )
        );
        let (after, batch) = c.apply("a", &reserve(), at).unwrap();
        assert_eq!(
            (after.mails[0].count, after.mails[1].count, after.tickets),
            (1, 1, 1)
        );
        let record = &batch.records[0];
        assert_eq!(record.record_id, Claim::parse(&body).unwrap().id);
        assert_eq!(record.entries[0].count, 90);
        assert_eq!(record.entries[1].count, 3);
        assert_eq!(after.updated, Some(record.effective_at));
        assert_eq!(record.effective_at.timestamp_subsec_nanos(), 456000000);
        let mut stock = Stock {
            full: after.updated,
            ..Default::default()
        };
        assert_eq!(
            stock.apply(record, &HashSet::new(), false, at).unwrap(),
            HISTORY
        );
        assert!(stock.entries.is_empty());
        body["selection"]["white_coin_mail_counts"] = json!([0, 1]);
        let other = Claim::parse(&body).unwrap();
        assert_ne!(other.id, c.id);
        assert_eq!(other.apply("a", &after, at).unwrap_err().status, 409);
        body["selection"] = Value::Null;
        assert!(Claim::parse(&body).is_err());
        body.as_object_mut().unwrap().remove("selection");
        let all = Claim::parse(&body).unwrap();
        assert_eq!(all.id, "yuanhub:mail:1:op");
        let (empty, _) = all.apply("a", &reserve(), at).unwrap();
        assert!(empty.mails.iter().all(|m| m.count == 0));
        assert_eq!(empty.tickets, 0);
    }
    #[test]
    fn standard_monthly_identity_and_untracked_first() {
        let at = at("2026-11-01T21:00:00Z");
        let mut r = reserve();
        r.tickets = 0;
        r.mails = vec![row(1)];
        let c = Claim::parse(&json!({"operation_id":"x","expected_version":1})).unwrap();
        let mut record = c.apply("a", &r, at).unwrap().1.records.remove(0);
        assert!(monthly_day(&record).unwrap().is_none());
        record.record_id = format!("{MONTHLY}2026-11-01");
        assert_eq!(monthly_day(&record).unwrap_err().status, 422);
        record.record_id = format!("{MONTHLY}2026-11-02");
        assert_eq!(monthly_day(&record).unwrap(), Some(business_day(at)));
        assert!(r.deduct_daily(&record, 60, at).is_err());
        r.mails = vec![row(0), row(2), row(2)];
        let next = r.deduct_daily(&record, 90, at).unwrap();
        assert_eq!(next.mails, vec![row(0), row(1), row(2)]);
        assert_eq!(r.tracked_reductions(&next, Kind::Coins, 90, 3), 0);
        assert_eq!(r.tracked_reductions(&next, Kind::Coins, 90, 4), 1);
        record.entity_type = "agent".into();
        assert!(r.deduct_daily(&record, 90, at).is_err());
    }
}
