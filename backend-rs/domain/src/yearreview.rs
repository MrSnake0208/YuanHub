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
    pub current: bool,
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
            current: year == today.year(),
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
pub struct Operations {
    gap_ms: i64,
    last: Option<i64>,
}
impl Operations {
    pub fn for_collection(table: &str) -> Option<Self> {
        let gap_ms = match table {
            "operator_v3_import_records" => 30 * 60 * 1000,
            "operator_records" | "operator_correction_records" | "inventory_records" => 10_000,
            _ => return None,
        };
        Some(Self { gap_ms, last: None })
    }

    pub fn starts(&mut self, at: DateTime<Utc>) -> bool {
        let ms = at.timestamp_millis();
        self.last.replace(ms).is_none_or(|last| ms - last > self.gap_ms)
    }
}

pub struct CoinBalance {
    baseline: DateTime<Utc>,
    latest: DateTime<Utc>,
    count: i64,
}
impl CoinBalance {
    pub fn new(at: DateTime<Utc>, count: i64) -> Read<Self> {
        Ok(Self { baseline: at, latest: at, count: safe(count)? })
    }

    pub fn apply(&mut self, at: DateTime<Utc>, kind: &str, count: i64) -> Read<()> {
        if at <= self.baseline {
            return Ok(());
        }
        safe(count.checked_abs().ok_or(Unavailable)?)?;
        let delta = if kind == "consumption_delta" { -count } else { count };
        self.count = self.count.checked_add(delta).ok_or(Unavailable)?;
        self.latest = self.latest.max(at);
        Ok(())
    }

    pub fn finish(self) -> Read<Value> {
        if self.count < 0 {
            return Ok(Value::Null);
        }
        let n = safe(self.count)?;
        Ok(json!({"snapshot_date":date(self.latest),"baijinbi":n,"tickets":n/200}))
    }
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
    parts: [i64; 4],
    adjusted_in: i64,
    stock: StockReplay,
    tickets: i64,
}
pub struct Change {
    pub effective_at: DateTime<Utc>,
    pub kind: String,
    pub record: String,
    pub transaction: Option<String>,
    pub channel: String,
    pub identity: String,
    pub entries: Vec<(String, i64)>,
}
impl Change {
    fn draw_matches(&self, id: &str) -> bool {
        if self.kind != "resource_delta" || self.transaction.is_some() {
            return false;
        }
        let Ok(v) = serde_json::from_str::<Value>(&self.identity) else {
            return false;
        };
        let op = v["operation_id"].as_str().unwrap_or_default();
        if op.trim().is_empty()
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
            (Some("exchange"), Some("zhuyu"), "standard") => self.channel == "茱萸兑换白金币",
            (Some("exchange"), Some("fuchuan" | "tianjifuchuan"), "standard") => {
                self.channel == "白金币兑换"
            }
            (Some("exchange"), Some("fuchuan"), "monthly-shop") => self.channel == "月卡商店兑换",
            _ => false,
        }
    }
}
#[derive(Default)]
struct StockReplay {
    balance: Option<i64>,
    pending_refunds: BTreeMap<String, i64>,
}
impl StockReplay {
    // Return only the difference observed at a comparable snapshot.
    fn apply(&mut self, c: &Change, n: i64, undone_at: Option<i64>) -> Read<i64> {
        if c.kind == "stock_snapshot" {
            let actual = safe(n)?;
            let at = c.effective_at.timestamp_millis();
            let pending = self.pending_refunds.len();
            self.pending_refunds.retain(|_, undo| *undo > at);
            let previous = self.balance.replace(actual);
            // A missing refund makes the interval unreliable, not extra income.
            return Ok(if pending == self.pending_refunds.len() {
                previous.map_or(0, |expected| actual - expected)
            } else {
                0
            });
        }
        safe(n.checked_abs().ok_or(Unavailable)?)?;
        let tx = c.transaction.as_deref().unwrap_or_default();
        if c.kind == "consumption_delta" {
            if let Some(at) = undone_at {
                self.pending_refunds.insert(tx.to_owned(), at);
            }
        } else if c.kind == "resource_delta" && n > 0 {
            self.pending_refunds.remove(tx);
        }
        if let Some(balance) = self.balance {
            let next = if c.kind == "consumption_delta" {
                balance - n
            } else {
                balance + n
            };
            self.balance = if next < 0 { None } else { Some(safe(next)?) };
        }
        Ok(0)
    }
}

pub struct Hearts(BTreeMap<String, (StockReplay, i64)>);

impl Hearts {
    pub fn new(catalog: impl Iterator<Item = (String, i64)>) -> Self {
        Self(catalog
            .filter(|(_, rarity)| *rarity == 5)
            .map(|(id, _)| (id, (StockReplay::default(), 0)))
            .collect())
    }

    pub fn push(&mut self, c: &Change, undone_at: Option<i64>) -> Read<()> {
        for (id, count) in &c.entries {
            let Some((stock, total)) = self.0.get_mut(id) else {
                continue;
            };
            let adjustment = stock.apply(c, *count, undone_at)?;
            let gain = if c.kind == "reward_delta" { *count } else { adjustment };
            add(total, gain.max(0))?;
        }
        Ok(())
    }

    pub fn finish(self) -> Value {
        let mut top: Vec<_> = self.0.into_iter()
            .filter_map(|(id, (_, n))| (n > 0).then_some((id, n)))
            .collect();
        top.sort_by(|(a, n), (b, m)| {
            m.cmp(n).then_with(|| a.encode_utf16().cmp(b.encode_utf16()))
        });
        Value::Array(top.into_iter().take(3)
            .map(|(id, n)| json!({"operator_id":id,"count":n}))
            .collect())
    }
}

impl Coins {
    pub fn push(&mut self, id: &str, c: &Change, undone_at: Option<i64>) -> Read<()> {
        let n = c
            .entries
            .iter()
            .find(|(key, _)| key == "baijinbi")
            .ok_or(Unavailable)?
            .1;
        let m = date(c.effective_at).month0() as usize;
        let adjustment = self.stock.apply(c, n, undone_at)?;
        if c.kind == "stock_snapshot" {
            if adjustment >= 0 {
                add(&mut self.income[m], adjustment)?;
                add(&mut self.adjusted_in, adjustment)?;
            } else {
                add(&mut self.spent[m], -adjustment)?;
                add(&mut self.parts[3], -adjustment)?;
            }
            return Ok(());
        }
        let amount = n.abs();
        let tx = c.transaction.as_deref().unwrap_or_default();
        if c.kind == "reward_delta"
            || (n > 0 && c.channel == "茱萸兑换白金币" && c.draw_matches(id))
        {
            return add(&mut self.income[m], n.max(0));
        }
        if tx.starts_with("reset_") {
            return Ok(());
        }
        let category = if c.kind == "consumption_delta" {
            if n <= 0 || undone_at.is_some() {
                return Ok(());
            }
            if tx.trim().is_empty() || tx.starts_with("upgrade_") {
                1
            } else if tx.starts_with("star_completion_") {
                2
            } else {
                return Ok(());
            }
        } else if n >= 0 || c.channel == "茱萸兑换白金币" || !c.draw_matches(id) {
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
        add(&mut self.spent[m], amount)?;
        add(&mut self.parts[category], amount)
    }
    pub fn finish(self) -> Read<Value> {
        let parts: Vec<_> = ["exchange", "growth", "other", "unspecified"]
            .into_iter()
            .zip(self.parts)
            .filter(|(_, n)| *n > 0)
            .map(|(key, value)| json!({
                "key": key, "value": value,
                "tickets": (key == "exchange" && self.tickets > 0).then_some(self.tickets)
            }))
            .collect();
        Ok(json!({
            "reward_acquired": safe(self.income.iter().sum())?,
            "recorded_spent": safe(self.spent.iter().sum())?,
            "months_in": self.income, "months_out": self.spent, "spent_parts": parts,
            "adjusted_in": self.adjusted_in, "adjusted_out": self.parts[3]
        }))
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

    fn change(kind: &str, count: i64, second: i64) -> Change {
        Change {
            effective_at: "2026-01-31T15:59:58Z".parse::<DateTime<Utc>>().unwrap()
                + chrono::Duration::seconds(second),
            kind: kind.into(),
            record: "r".into(),
            transaction: None,
            channel: String::new(),
            identity: String::new(),
            entries: vec![("baijinbi".into(), count)],
        }
    }

    #[test]
    fn snapshots_start_at_first_observation_and_include_explicit_zero() {
        let mut coins = Coins::default();
        for row in [
            change("stock_snapshot", 1000, 0),
            change("stock_snapshot", 1300, 1),
            change("stock_snapshot", 900, 2),
            change("stock_snapshot", 0, 3),
        ] {
            coins.push("a", &row, None).unwrap();
        }
        let result = coins.finish().unwrap();
        assert_eq!(result["reward_acquired"], 300);
        assert_eq!(result["adjusted_in"], 300);
        assert_eq!(result["months_in"][0], 300);
        assert_eq!(result["months_out"][1], 1300);
        assert_eq!(result["adjusted_out"], 1300);
        assert_eq!(result["recorded_spent"], 1300);
    }

    #[test]
    fn same_instant_flows_precede_snapshot_and_negative_balance_restarts() {
        let mut coins = Coins::default();
        for row in [
            change("stock_snapshot", 100, 0),
            change("reward_delta", 300, 1),
            change("stock_snapshot", 400, 1),
            change("consumption_delta", 500, 2),
            change("stock_snapshot", 800, 3),
            change("stock_snapshot", 750, 4),
        ] {
            coins.push("a", &row, None).unwrap();
        }
        let result = coins.finish().unwrap();
        assert_eq!(result["reward_acquired"], 300);
        assert_eq!(result["adjusted_in"], 0);
        assert_eq!(result["adjusted_out"], 50);
        let parts = result["spent_parts"].as_array().unwrap();
        assert_eq!(parts[0]["key"], "growth");
        assert_eq!(parts[1]["key"], "unspecified");
        assert_eq!(result["recorded_spent"], 550);
        assert_eq!(parts.iter().map(|p| p["value"].as_i64().unwrap()).sum::<i64>(), 550);
    }

    #[test]
    fn undone_upgrade_replays_both_legs_and_handles_missing_refund() {
        for refunded in [true, false] {
            let mut coins = Coins::default();
            let mut cost = change("consumption_delta", 200, 1);
            let mut refund = change("resource_delta", 200, 3);
            cost.transaction = Some("upgrade_1".into());
            refund.transaction = cost.transaction.clone();
            coins.push("a", &change("stock_snapshot", 500, 0), None).unwrap();
            coins.push("a", &cost, Some(refund.effective_at.timestamp_millis())).unwrap();
            coins.push("a", &change("stock_snapshot", 320, 2), None).unwrap();
            if refunded {
                coins.push("a", &refund, None).unwrap();
            }
            coins.push("a", &change("stock_snapshot", 520, 4), None).unwrap();
            coins.push("a", &change("stock_snapshot", 510, 5), None).unwrap();
            let result = coins.finish().unwrap();
            assert_eq!(result["reward_acquired"], 20);
            assert_eq!(result["recorded_spent"], 10);
        }
    }

    #[test]
    fn zhuyu_requires_matching_draw_identity_and_reset_only_moves_balance() {
        let mut coins = Coins::default();
        let mut draw = change("resource_delta", 50, 1);
        draw.record = "yuanhub:draw:x".into();
        draw.channel = "茱萸兑换白金币".into();
        draw.identity = json!({"operation_id":"x","account_id":"a","action":"exchange",
            "ticket_id":"zhuyu","channel":"standard"}).to_string();
        assert!(!draw.draw_matches("other"));
        let mut reset = change("resource_delta", 100, 2);
        reset.transaction = Some("reset_1".into());
        for row in [change("stock_snapshot", 100, 0), draw, reset, change("stock_snapshot", 250, 3)] {
            coins.push("a", &row, None).unwrap();
        }
        let result = coins.finish().unwrap();
        assert_eq!(result["reward_acquired"], 50);
        assert_eq!(result["adjusted_in"], 0);
        assert_eq!(result["adjusted_out"], 0);
        assert_eq!(result["spent_parts"], json!([]));
    }

    #[test]
    fn operations_chain_across_midnight_and_split_only_after_threshold() {
        let start: DateTime<Utc> = "2026-01-31T15:59:59Z".parse().unwrap();
        for (table, gap) in [("inventory_records", 10_000), ("operator_v3_import_records", 1_800_000)] {
            let mut operations = Operations::for_collection(table).unwrap();
            let mut records = Records::default();
            for ms in [0, gap, gap * 2, gap * 3 + 1] {
                let at = start + chrono::Duration::milliseconds(ms);
                if operations.starts(at) {
                    records.push(0, date(at), 1).unwrap();
                }
            }
            let result = records.finish();
            assert_eq!(result["total"], 2);
            assert_eq!(result["days"], 2);
            assert_eq!(result["months"][0], 1);
            assert_eq!(result["months"][1], 1);
        }
        assert!(Operations::for_collection("operator_upgrade_transaction").is_none());
    }

    #[test]
    fn inventory_uses_only_later_movements_and_dates_the_last_one() {
        let at: DateTime<Utc> = "2025-12-31T15:59:59Z".parse().unwrap();
        let mut balance = CoinBalance::new(at, 500).unwrap();
        balance.apply(at, "reward_delta", 500).unwrap();
        balance.apply(at + chrono::Duration::days(2), "consumption_delta", 100).unwrap();
        balance.apply(at + chrono::Duration::days(1), "reward_delta", 50).unwrap();
        balance.apply(at + chrono::Duration::days(1), "resource_delta", -25).unwrap();
        assert_eq!(balance.finish().unwrap(), json!({"snapshot_date":"2026-01-02","baijinbi":425,"tickets":2}));
        let mut negative = CoinBalance::new(at, 1).unwrap();
        negative.apply(at + chrono::Duration::seconds(1), "consumption_delta", 2).unwrap();
        assert!(negative.finish().unwrap().is_null());
    }

    fn papers(kind: &str, second: i64, entries: &[(&str, i64)]) -> Change {
        Change {
            entries: entries.iter().map(|(id, n)| (id.to_string(), *n)).collect(),
            ..change(kind, 0, second)
        }
    }

    #[test]
    fn hearts_replay_each_explicit_balance_and_only_add_unrecorded_gains() {
        let mut hearts = Hearts::new([("a".into(), 5), ("sp".into(), 5)].into_iter());
        for row in [
            papers("stock_snapshot", 0, &[("a", 100)]),
            papers("reward_delta", 1, &[("a", 10), ("sp", 2)]),
            papers("stock_snapshot", 2, &[("a", 110), ("sp", 50)]),
            papers("consumption_delta", 3, &[("sp", 20)]),
            papers("stock_snapshot", 4, &[("a", 115)]),
            papers("stock_snapshot", 5, &[("sp", 40)]),
        ] {
            hearts.push(&row, None).unwrap();
        }
        assert_eq!(hearts.finish(), json!([
            {"operator_id":"a","count":15}, {"operator_id":"sp","count":12}
        ]));
    }

    #[test]
    fn hearts_rank_only_known_five_stars_with_positive_gains() {
        let mut hearts = Hearts::new([
            ("low", 4), ("a", 5), ("b", 5), ("c", 5), ("d", 5), ("empty", 5),
        ].into_iter().map(|(id, rarity)| (id.into(), rarity)));
        let rewards = papers("reward_delta", 0, &[
            ("low", 200), ("unknown", 100), ("d", 3), ("b", 4), ("a", 4), ("c", 5),
        ]);
        hearts.push(&rewards, None).unwrap();
        assert_eq!(hearts.finish(), json!([
            {"operator_id":"c","count":5}, {"operator_id":"a","count":4}, {"operator_id":"b","count":4}
        ]));
    }
}
