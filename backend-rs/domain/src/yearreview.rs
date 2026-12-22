use chrono::{DateTime, Datelike, NaiveDate, Utc};
use chrono_tz::Asia::Shanghai;
use serde_json::{Value, json};
use std::collections::BTreeMap;
#[derive(Debug)]
pub struct Unavailable;
pub type Read<T> = Result<T, Unavailable>;
pub fn date(t: DateTime<Utc>) -> NaiveDate {
    t.with_timezone(&Shanghai).date_naive()
}
pub fn player_window_open(year: i32, now: DateTime<Utc>) -> bool {
    let today = date(now);
    today.year() == year && today.month() == 12 && today.day() >= 24
}
pub struct Period {
    pub from: NaiveDate,
    pub through: NaiveDate,
    pub start: i64,
    pub until: i64,
}
impl Period {
    pub fn new(year: i32, now: DateTime<Utc>) -> Option<Self> {
        let today = date(now);
        if !(1000..=today.year()).contains(&year) {
            return None;
        }
        let from = NaiveDate::from_ymd_opt(year, 1, 1)?;
        let through = today.min(NaiveDate::from_ymd_opt(year, 12, 31)?);
        let midnight = |d: NaiveDate| {
            Some(
                d.and_hms_opt(0, 0, 0)?
                    .and_local_timezone(Shanghai)
                    .earliest()?
                    .timestamp_millis(),
            )
        };
        Some(Self {
            from,
            through,
            start: midnight(from)?,
            until: midnight(through.succ_opt()?)?,
        })
    }
}
pub fn safe(n: i64) -> Read<i64> {
    (0..=9_007_199_254_740_991)
        .contains(&n)
        .then_some(n)
        .ok_or(Unavailable)
}
fn add(total: &mut i64, n: i64) -> Read<()> {
    *total = safe(total.checked_add(safe(n)?).ok_or(Unavailable)?)?;
    Ok(())
}
#[derive(Default)]
pub struct Records {
    days: BTreeMap<NaiveDate, i64>,
    months: [i64; 12],
    modules: [i64; 3],
    total: i64,
}
impl Records {
    pub fn push(&mut self, module: usize, day: NaiveDate, n: i64) -> Read<()> {
        add(&mut self.total, n)?;
        add(&mut self.modules[module], n)?;
        add(&mut self.months[day.month0() as usize], n)?;
        add(self.days.entry(day).or_default(), n)
    }
    pub fn finish(self) -> Value {
        let modules: Vec<_> = ["inventory", "recruitment", "operators"]
            .into_iter()
            .zip(self.modules)
            .filter(|(_, n)| *n > 0)
            .map(|(key, n)| json!({"key":key,"n":n}))
            .collect();
        let busiest = self
            .days
            .iter()
            .rev()
            .max_by_key(|(_, n)| **n)
            .map(|(d, n)| json!({"date":d,"n":n}));
        json!({"total":self.total,"days":self.days.len(),"first_record_date":self.days.keys().next(),"months":self.months,"modules":modules,"busiest_day":busiest})
    }
}
#[derive(Default)]
pub struct Coins {
    income: [i64; 12],
    spent: [i64; 12],
    parts: [i64; 3],
    tickets: i64,
}
pub struct Change {
    pub day: NaiveDate,
    pub kind: String,
    pub record: String,
    pub transaction: Option<String>,
    pub channel: String,
    pub identity: String,
    pub entries: Vec<(String, i64)>,
}
impl Change {
    fn payment(&self, id: &str) -> bool {
        let Ok(v) = serde_json::from_str::<Value>(&self.identity) else {
            return false;
        };
        let op = v["operation_id"].as_str().unwrap_or_default();
        if self.transaction.is_some()
            || op.trim().is_empty()
            || self.record != format!("yuanhub:draw:{op}")
            || v["account_id"] != id
        {
            return false;
        }
        let channel = v["channel"].as_str().unwrap_or_default();
        match (v["action"].as_str(), v["ticket_id"].as_str(), channel) {
            (Some("use"), Some("baijinbi"), _) => {
                !channel.trim().is_empty()
                    && self.channel == format!("白金币使用 · {}", channel.trim())
            }
            (Some("exchange"), Some("fuchuan" | "tianjifuchuan"), "standard") => {
                self.channel == "白金币兑换"
            }
            (Some("exchange"), Some("fuchuan"), "monthly-shop") => self.channel == "月卡商店兑换",
            _ => false,
        }
    }
}
impl Coins {
    pub fn push(&mut self, id: &str, c: &Change, undone: bool) -> Read<()> {
        let n = c
            .entries
            .iter()
            .find(|(key, _)| key == "baijinbi")
            .ok_or(Unavailable)?
            .1;
        let m = c.day.month0() as usize;
        let tx = c.transaction.as_deref().unwrap_or_default();
        if c.kind == "reward_delta" {
            return add(&mut self.income[m], n.max(0));
        }
        if tx.starts_with("reset_") {
            return Ok(());
        }
        let category = if c.kind == "consumption_delta" {
            if n <= 0 || undone {
                return Ok(());
            }
            if tx.trim().is_empty() || tx.starts_with("upgrade_") {
                1
            } else if tx.starts_with("star_completion_") {
                2
            } else {
                return Ok(());
            }
        } else if n >= 0 || !c.payment(id) {
            return Ok(());
        } else if matches!(c.channel.as_str(), "白金币兑换" | "月卡商店兑换") {
            for (key, v) in &c.entries {
                if *v > 0 && matches!(key.as_str(), "fuchuan" | "tianjifuchuan") {
                    add(&mut self.tickets, *v)?
                }
            }
            0
        } else {
            2
        };
        let amount = n.checked_abs().ok_or(Unavailable)?;
        add(&mut self.spent[m], amount)?;
        add(&mut self.parts[category], amount)
    }
    pub fn finish(self) -> Read<Value> {
        let parts:Vec<_>=["exchange","growth","other"].into_iter().zip(self.parts).filter(|(_,n)|*n>0).map(|(key,value)|json!({"key":key,"value":value,"tickets":(key=="exchange"&&self.tickets>0).then_some(self.tickets)})).collect();
        Ok(
            json!({"reward_acquired":safe(self.income.iter().sum())?,"recorded_spent":safe(self.spent.iter().sum())?,"months_in":self.income,"months_out":self.spent,"spent_parts":parts}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_window_uses_shanghai_dates_and_current_year() {
        for (instant, year, open) in [
            ("2026-12-23T15:59:59.999Z", 2026, false),
            ("2026-12-23T16:00:00Z", 2026, true),
            ("2026-12-23T16:00:00Z", 2025, false),
            ("2026-12-23T16:00:00Z", 2027, false),
            ("2026-12-31T15:59:59.999Z", 2026, true),
            ("2026-12-31T16:00:00Z", 2026, false),
            ("2026-12-31T16:00:00Z", 2027, false),
        ] {
            assert_eq!(
                player_window_open(year, instant.parse().unwrap()),
                open,
                "{instant} year={year}"
            );
        }
    }
}
