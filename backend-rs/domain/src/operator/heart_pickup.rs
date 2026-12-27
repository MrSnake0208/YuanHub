//! 心纸结算只使用绝对盘点、化极事实和有效获得记录。盘点日期不随查询区间移动。
use super::*;
use crate::inventory::Time;
pub use crate::inventory::mailbox::business_day;
use crate::recruitment::{Batch, Event, Pool, stats::KnownPulls};
use chrono::{Days, NaiveDate as Day};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const PIECES: i64 = 80;
const RUMOR: i64 = 10;
fn calendar(at: Time) -> Day {
    at.with_timezone(&chrono_tz::Asia::Shanghai).date_naive()
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Level {
    pub stage: i64,
    pub awakened: Option<bool>,
}
impl Level {
    pub fn new(stage: i64, awakened: Option<bool>) -> Option<Self> {
        (1..=25).contains(&stage).then_some(Self {
            stage,
            awakened: if stage == 25 { awakened } else { Some(false) },
        })
    }
    pub fn read(entry: &Value, catalog: &Value) -> Option<Self> {
        let h = current::display_facts(entry, catalog);
        if h["owned"] != true {
            return None;
        }
        Self::new(h["stage"].as_i64()?, h["awakened"].as_bool())
    }
    pub fn spent(self) -> Option<i64> {
        if !(1..=25).contains(&self.stage) {
            return None;
        }
        let mut cost = growth::cost::Cost::default();
        cost.stars(1, self.stage);
        let base = cost.heart;
        if self.awakened? {
            cost.awaken();
            Some(base + cost.heart)
        } else {
            Some(base)
        }
    }
    fn higher_than(self, other: Self) -> bool {
        self.stage > other.stage
            || (self.stage == other.stage && self.awakened == Some(true) && other.awakened == Some(false))
    }
    fn previous(self) -> Option<Self> {
        Self::new(
            if self.awakened == Some(true) {
                25
            } else {
                self.stage - 1
            },
            Some(false),
        )
    }
}

#[derive(Clone, Serialize)]
pub struct Scan {
    pub id: String,
    pub at: Time,
    pub holding: i64,
    pub explicit: bool,
}
#[derive(Clone, Copy, Serialize)]
pub struct Observation {
    pub at: Time,
    pub level: Level,
    pub paired_from: Option<Level>,
    pub verified: bool,
    pub manual: bool,
}
#[derive(Clone, Serialize)]
pub struct Gain {
    pub id: String,
    // 自选按池内同一密探的第几次领取标识，与列表顺序无关。
    pub choice: Option<i64>,
    pub acquired: Option<Day>,
    pub end: Option<Day>,
    pub booked: Option<Time>,
}
#[derive(Default, Serialize)]
pub struct Facts {
    pub scans: Vec<Scan>,
    pub levels: Vec<Observation>,
    pub gains: Vec<Gain>,
    // 盘点后的到账只影响余额和预计日，不改变核对用的 basis。
    #[serde(skip)]
    pub rewards: Vec<(Time, i64)>,
    pub current: Option<Level>,
    #[serde(skip)]
    pub unowned: bool,
    pub launch: Option<Day>,
    pub target: Option<Level>,
    pub missed: Option<Day>,
    pub unpaired: Option<Time>,
}

pub fn mark_unowned(facts: &mut BTreeMap<String, Facts>, entries: &Value) {
    let owned = |entry: &Value| current::display_facts(entry, &Value::Null)["owned"] == true;
    let recorded = entries.as_object().is_some_and(|rows| rows.values().any(owned));
    for (id, f) in facts {
        f.unowned = recorded && !owned(&entries[id]);
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Settings {
    pub revision: i64,
    pub join_date: Option<Day>,
    #[serde(default)]
    pub rumor_set: bool,
    pub reviews: BTreeMap<String, Review>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Reference {
    id: String,
    at: Time,
}
impl Reference {
    fn new(scan: &Scan) -> Self {
        Self {
            id: scan.id.clone(),
            at: scan.at,
        }
    }
    fn matches(&self, scan: &Scan) -> bool {
        self.at == scan.at && self.id == scan.id
    }
}
#[derive(Default, Serialize, Deserialize)]
pub struct Review {
    #[serde(default)]
    pub rumor: bool,
    level: Option<CheckedLevel>,
    draws: Option<CheckedDraws>,
}
impl Review {
    fn keep(&self) -> bool {
        self.rumor || self.draws.is_some() || self.level.is_some()
    }
}
#[derive(Serialize, Deserialize)]
struct CheckedLevel {
    base: Reference,
    level: Level,
    holding: Option<i64>,
}
#[derive(Serialize, Deserialize)]
struct CheckedDraws {
    base: Reference,
    holding: i64,
    level: Level,
    total: i64,
    events: BTreeSet<String>,
    choices: Vec<(String, i64)>,
}
impl CheckedDraws {
    fn covers(&self, gain: &Gain) -> bool {
        match gain.choice {
            Some(n) => self
                .choices
                .iter()
                .any(|(pool, count)| *pool == gain.id && n <= *count),
            None => self.events.contains(&gain.id),
        }
    }
}

#[derive(PartialEq)]
enum When {
    Included,
    Pending,
    Later,
}
impl Gain {
    fn when(&self, at: Time) -> When {
        let day = calendar(at);
        if self.acquired.is_some_and(|d| d > day) {
            return When::Later;
        }
        if self.acquired.is_some_and(|d| d < day)
            || self.end.is_some_and(|d| d < day)
            || self.booked.is_some_and(|t| t <= at)
        {
            When::Included
        } else {
            When::Pending
        }
    }
    fn before(&self, at: Time) -> bool {
        let day = calendar(at);
        self.acquired.or(self.end).is_some_and(|d| d < day)
    }
}
#[derive(Default)]
struct Draws {
    auto: bool,
    auto_used_rumor: bool,
    recorded: Option<i64>,
    count: Option<i64>,
    pending: i64,
    undated_choices: i64,
    later: i64,
    since: i64,
    certain: i64,
}
impl Facts {
    fn draws(&self, at: Time, prev: Option<Time>, manual: Option<&CheckedDraws>) -> Draws {
        let mut out = Draws::default();
        let mut n = 0;
        let mut earlier = true;
        let owned = self.levels.first().map(|l| calendar(l.at));
        for g in &self.gains {
            let when = g.when(at);
            if when == When::Included {
                n += 1;
                earlier &= owned.zip(g.acquired).is_some_and(|(o, d)| o < d);
            }
            if manual.is_some_and(|m| m.covers(g) || g.before(m.base.at)) {
                continue;
            }
            match when {
                When::Pending => {
                    out.pending += 1;
                    out.undated_choices += i64::from(g.choice.is_some());
                }
                When::Later => out.later += 1,
                When::Included => {
                    out.since += 1;
                    if let Some(t) = prev
                        && g.acquired
                            .is_some_and(|d| d > calendar(t) && d < calendar(at))
                    {
                        out.certain += 1;
                    }
                }
            }
        }
        out.recorded = (n > 0).then_some(n - i64::from(!earlier));
        out.count = manual.map(|m| m.total + out.since).or(out.recorded);
        out
    }
}

fn recent(points: &[(Day, i64)]) -> Value {
    let Some(&(end, mut total)) = points.last() else {
        return Value::Null;
    };
    let mut days = 0;
    let mut gained = 0;
    for &(day, previous) in points.iter().rev().skip(1) {
        let span = (end - day).num_days();
        if span > 90 || previous > total {
            break;
        }
        days = span;
        gained += (total - previous) % PIECES;
        total = previous;
    }
    json!((days > 0).then(|| json!({"days":days,"gained":gained})))
}

struct Point<'a> {
    scan: &'a Scan,
    level: Level,
    spent: i64,
    total: i64,
    draws: Draws,
    picked: Option<i64>,
}

impl Facts {
    // 前后资料有变化时，只在上一合法节点也不足时才把变化归到这次盘点。
    fn stage_at(
        &self,
        index: usize,
        floor: Option<i64>,
        check: Option<&CheckedLevel>,
        ceiling: Option<Level>,
    ) -> (Option<Level>, &'static str, Option<[i64; 2]>) {
        let scan = &self.scans[index];
        let at = scan.at;
        let cap = |level: Level| ceiling.filter(|&c| level.higher_than(c)).unwrap_or(level);
        let levels = match self.levels.as_slice() {
            // 连续手动调低又改回原进度，不把中间的误操作当成盘点前后的变化。
            [.., old, low, last]
                if ceiling == Some(old.level) && low.manual && last.level.higher_than(low.level) =>
            {
                &self.levels[..self.levels.len() - 2]
            }
            levels => levels,
        };
        let split = levels.partition_point(|l| l.at <= at);
        let before = levels[..split].last();
        let after = levels.get(split);
        let checked = check.filter(|c| c.base.at <= at);
        let fixed = checked.filter(|c| c.base.matches(scan));
        let prior = checked
            .filter(|c| before.is_none_or(|b| b.at <= c.base.at))
            .map(|c| c.level)
            .or_else(|| before.map(|b| b.level));
        let later = after.map(|a| a.paired_from.unwrap_or(a.level));
        // 只报五星、没有觉醒字段的后续记录不能推翻已核对的觉醒状态。
        let prior = prior.map(|p| {
            let resolved = checked
                .filter(|c| p.stage == 25 && p.awakened.is_none() && c.level.stage == 25)
                .map_or(p, |c| c.level);
            cap(resolved)
        });
        let later = later.map(cap).map(|l| {
            prior
                .filter(|p| p.stage == 25 && l.stage == 25 && l.awakened.is_none())
                .unwrap_or(l)
        });
        let level = fixed.map(|c| cap(c.level)).or(prior).or(later).or(self.current);
        let Some(mut chosen) = level else {
            return (None, "operator", None);
        };
        let mut range = None;
        if let (Some(a), Some(b)) = (prior, later)
            && a != b
            && fixed.is_none()
            && self
                .scans
                .get(index + 1)
                .is_none_or(|next| after.is_some_and(|x| x.at < next.at))
        {
            range = Some([a.stage.min(b.stage), a.stage.max(b.stage)]);
            if a.stage == 25 && b.stage == 25 && (a.awakened.is_none() || b.awakened.is_none()) {
                return (Level::new(25, None), "awaken", range);
            }
            if self.missed.is_some()
                && index + 1 == self.scans.len()
                && b.stage > a.stage
                && a.spent()
                    .is_some_and(|s| floor.is_none_or(|l| s + scan.holding >= l))
            {
                return (level, "bag", range);
            }
            if floor.is_some_and(|l| {
                let need = l - scan.holding;
                a.spent().is_some_and(|s| s < need)
                    && b.spent().is_some_and(|s| s >= need)
                    && b.previous()
                        .and_then(Level::spent)
                        .is_some_and(|s| s < need)
                    && before.is_some_and(|x| x.at != at)
            }) {
                chosen = b;
            } else {
                return (level, "stage", range);
            }
        }
        let level = Some(chosen);
        let Some(spent) = chosen.spent() else {
            return (level, "awaken", range);
        };
        if floor.is_some_and(|l| spent + scan.holding < l)
            && fixed.and_then(|c| c.holding) != Some(scan.holding)
        {
            let verified = fixed.is_some()
                || after.is_some_and(|a| a.verified && cap(a.level) == chosen)
                || chosen.awakened == Some(true);
            return (level, if verified { "holding" } else { "operator" }, range);
        }
        (level, "", range)
    }

    pub fn summary(&self, review: Option<&Review>, join: Option<Day>, today: Day) -> Value {
        let rumor = review.is_some_and(|r| r.rumor);
        let bonus = if rumor { RUMOR } else { 0 };
        let Some(last) = self.scans.last() else {
            return json!({"issue":"bag","unowned":false,"auto":false,"recent":null,"rumor":rumor,"post_scan_gained":0});
        };
        let unowned = |issue: &str| issue == "operator" && self.unowned && self.gains.is_empty();
        let correction = self.current.filter(|c| {
            c.awakened.is_some() && self.levels.last().is_some_and(|l| l.manual && l.level == *c)
        });
        // 盘点后站内升星已经扣过心纸，不能用调低后的进度覆盖这笔消耗。
        let recount = correction.is_some_and(|c| {
            self.levels
                .iter()
                .any(|l| l.at > last.at && l.paired_from.is_some() && l.level.higher_than(c))
        });
        let ceiling = correction.filter(|_| !recount);
        let valid = |r: &Reference| self.scans.iter().any(|s| r.matches(s));
        let checked = review
            .and_then(|r| r.level.as_ref())
            .filter(|c| valid(&c.base));
        let manual = review
            .and_then(|r| r.draws.as_ref())
            .filter(|m| valid(&m.base));
        let stale = review.is_some_and(|r| r.draws.is_some() && manual.is_none());
        let mut point: Option<Point> = None;
        let mut points = Vec::new();
        let mut issue = "";
        let mut range = None;
        let mut candidate = None;
        let mut suggested = None;
        for (i, scan) in self.scans.iter().enumerate() {
            let active = manual.filter(|m| m.base.at <= scan.at);
            let mut draws = self.draws(scan.at, point.as_ref().map(|p| p.scan.at), active);
            let floor = point.as_ref().map(|p| p.total + PIECES * draws.certain);
            (candidate, issue, range) = self.stage_at(i, floor, checked, ceiling);
            if !matches!(issue, "" | "bag") {
                continue;
            }
            let Some(level) = candidate else {
                continue;
            };
            let Some(spent) = level.spent() else {
                continue;
            };
            let total = spent + scan.holding;
            let net = total - bonus;
            // 连续盘点里，传闻奖励最多解释一次达到 80 片的增长。
            let prior_auto = point.as_ref().filter(|p| p.draws.auto);
            let used_rumor = prior_auto.is_some_and(|p| p.draws.auto_used_rumor);
            let inference_total = if used_rumor { total } else { net };
            if draws.count.is_none()
                && (net < PIECES || prior_auto.is_some_and(|p| inference_total - p.total < PIECES))
            {
                draws.count = Some(0);
                draws.auto = true;
                draws.auto_used_rumor = used_rumor || total - prior_auto.map_or(0, |p| p.total) >= PIECES;
            }
            let picked = draws.count.map(|n| net - n * PIECES);
            let confirmed = active.is_some_and(|m| m.base.matches(scan))
                || checked.is_some_and(|c| c.base.matches(scan) && c.holding == Some(scan.holding));
            let prior = point.as_ref().and_then(|p| p.picked);
            // 领取日未知，不能因当时还没攒满 10 片排除历史盘点。
            let loss = picked.is_some_and(|n| n + bonus < 0 || prior.is_some_and(|p| p > n));
            if (rumor && i + 1 == self.scans.len() && picked.is_some_and(|n| n < 0))
                || (loss && !confirmed && (active.is_none() || draws.since > 0))
                || (stale && i + 1 == self.scans.len())
            {
                issue = "draws";
                if i + 1 != self.scans.len() {
                    continue;
                }
            }
            suggested = draws.count.map(|n| {
                n + if floor.is_some_and(|l| inference_total - l >= PIECES) {
                    draws.pending
                } else {
                    0
                }
            });
            points.push((business_day(scan.at), total));
            point = Some(Point {
                scan,
                level,
                spent,
                total,
                draws,
                picked,
            });
        }

        if recount || self.unpaired.is_some_and(|at| at > last.at) {
            issue = "bag";
        }
        let mut view = json!({
            "latest":{"record_id":last.id,"date":business_day(last.at),"holding":last.holding,"explicit":last.explicit},
            "range":range,"candidate":candidate,"missed":self.missed,"issue":issue,"rumor":rumor,
            "current":self.current,"recent":recent(&points),"auto":false,"target":null,"suggested":suggested,
            "post_scan_gained":0,"unowned":unowned(issue),
        });
        if stale {
            view["stale_total"] = json!(review.and_then(|r| r.draws.as_ref()).map(|m| m.total));
        }
        let Some(p) = point else {
            return view;
        };
        let mut level = p.level;
        let gained_by = |at: Time| {
            self.rewards
                .iter()
                .take_while(|(t, _)| *t <= at)
                .map(|(_, n)| n)
                .sum::<i64>()
        };
        let gained = self.rewards.iter().map(|(_, n)| n).sum::<i64>();
        if issue.is_empty() {
            for op in self
                .levels
                .iter()
                .filter(|e| e.at > p.scan.at && e.paired_from.is_some())
            {
                if op.paired_from != Some(level)
                    || op.level.spent().is_none_or(|s| s > p.total + gained_by(op.at))
                {
                    issue = "bag";
                    break;
                }
                level = op.level;
            }
        }
        let current = match self.current {
            Some(c) if issue.is_empty() && level.higher_than(c) => {
                issue = if level != p.level { "bag" } else { "operator" };
                view["candidate"] = json!(c);
                view["range"] = Value::Null;
                c
            }
            Some(c)
                if c.stage > level.stage
                    || (c.stage == level.stage && c.awakened == Some(true)) =>
            {
                c
            }
            _ => level,
        };
        if issue.is_empty() && current.awakened.is_none() {
            issue = "awaken";
        }
        if issue.is_empty() && current != level {
            let available = self.levels.iter().rev()
                .find(|op| op.level == current && op.at > p.scan.at)
                .map_or(gained, |op| gained_by(op.at));
            if current.spent().is_some_and(|spent| spent <= p.total + available) {
                level = current;
            } else {
                issue = "bag";
            }
        }
        if issue.is_empty() && self.current.is_none() {
            issue = "operator";
            view["candidate"] = Value::Null;
        }
        let as_of = business_day(p.scan.at);
        let (added, eta_from) = if issue.is_empty() {
            (gained, self.rewards.last().map_or(as_of, |(at, _)| as_of.max(business_day(*at))))
        } else {
            if level.spent().is_some_and(|spent| spent > p.total) {
                level = p.level;
            }
            (0, as_of)
        };
        let spent = level.spent().unwrap_or(p.spent);
        let holding = p.total + added - spent;
        let start = join.map(|j| j.max(self.launch.unwrap_or(j)));
        let days = start.map_or(0, |d| (as_of - d).num_days() + 1);
        let target = target_for(level, self.target, p.total + added);
        let pace = p
            .picked
            .filter(|&n| n > 0 && days > 0 && target["state"] != "full")
            .map(|n| days as f64 / n as f64);
        let eta = target["gap"]
            .as_i64()
            .filter(|&g| g > 0 && pace.is_some() && issue.is_empty())
            .and_then(|g| {
                let count = p.picked?;
                eta_from.checked_add_days(Days::new(((g * days + count - 1) / count) as u64))
            });
        let m = manual.filter(|m| m.base.at <= p.scan.at);
        let result = json!({
            "as_of":as_of,"record_id":p.scan.id,"at_scan":p.level,"spent":spent,
            "post_scan_gained":added,"eta_from":eta_from,
            "holding":holding,"total":p.total,"drawn":p.draws.count.map(|n| n*PIECES),
            "picked":p.picked,"auto":p.draws.auto,"duplicates":p.draws.count,"recorded":p.draws.recorded,
            "manual":m.map(|x| json!({"total":x.total,"since":p.draws.since})),
            "pending":p.draws.pending,"later":p.draws.later,"undated_choices":p.draws.undated_choices,
            "included_total":p.draws.count.filter(|_| !p.draws.auto).map_or((p.draws.pending - 1).max(0), |n| n + p.draws.pending),
            "issue":issue,"unowned":unowned(issue),"current":current,"target":issue.is_empty().then_some(target),
            "start":start,"launched":start.is_some() && start==self.launch,
            "days_per_piece":pace,"eta":eta,"wait_days":eta.map(|d| (d-today).num_days())
        });
        if let (Some(dst), Some(fields)) = (view.as_object_mut(), result.as_object()) {
            dst.extend(fields.clone());
        }
        view
    }
}

fn target_for(current: Level, saved: Option<Level>, total: i64) -> Value {
    let Some(spent) = current.spent() else {
        return Value::Null;
    };
    if current.awakened == Some(true) {
        return json!({"state":"full"});
    }
    let planned = saved.filter(|x| x.spent().is_some_and(|cost| cost > spent));
    let goal = planned.unwrap_or(Level {
        stage: (((current.stage + 5) / 6) * 6 + 1).min(25),
        awakened: Some(current.stage == 25),
    });
    json!({"state":"ok","target":goal.stage,"awakening":goal.awakened,"defaulted":planned.is_none(),
        "gap":goal.spent().map(|cost| (cost-total).max(0))})
}

pub fn conflict() -> Error {
    err(
        409,
        "heart_pickup_revision_conflict",
        "记录已变化，请重新核对",
    )
}

fn bad() -> Error {
    err(422, "invalid_heart_pickup", "请核对心纸统计输入")
}

impl Facts {
    fn check_draws(
        &self,
        review: Option<&Review>,
        view: &Value,
        body: &Value,
        included: bool,
    ) -> Result<CheckedDraws> {
        let total = body["total"]
            .as_i64()
            .filter(|n| (0..=i32::MAX as i64).contains(n))
            .ok_or_else(bad)?;
        let scan = self
            .scans
            .iter()
            .find(|x| x.id == view["record_id"])
            .ok_or_else(bad)?;
        let mut events = BTreeSet::new();
        let mut choices = BTreeMap::new();
        for g in &self.gains {
            let covered = review
                .and_then(|r| r.draws.as_ref())
                .is_some_and(|m| m.base.at <= scan.at && m.covers(g));
            if !covered
                && match g.when(scan.at) {
                    When::Included => false,
                    When::Pending => !included,
                    When::Later => true,
                }
            {
                continue;
            }
            if let Some(n) = g.choice {
                let count = choices.entry(g.id.clone()).or_insert(0);
                *count = n.max(*count);
            } else {
                events.insert(g.id.clone());
            }
        }
        Ok(CheckedDraws {
            base: Reference::new(scan),
            holding: scan.holding,
            level: serde_json::from_value(view["at_scan"].clone())
                .map_err(|_| bad())?,
            total,
            events,
            choices: choices.into_iter().collect(),
        })
    }
}

impl Settings {
    fn check_rumor(&self, id: &str, facts: &Facts, today: Day) -> Result<()> {
        let review = self.reviews.get(id);
        if review.is_some_and(|r| r.rumor) {
            return Ok(());
        }
        let view = facts.summary(review, self.join_date, today);
        let count = view["picked"].as_i64().or_else(|| view["total"].as_i64());
        if facts.current.is_none() || view["issue"] != "" || count.is_none_or(|n| n < RUMOR) {
            return Err(bad());
        }
        Ok(())
    }

    pub fn change(
        &mut self,
        body: &Value,
        facts: &BTreeMap<String, Facts>,
        today: Day,
        basis: impl Fn(&str, &Facts) -> Result<String>,
    ) -> Result<()> {
        if body["expected_revision"].as_i64() != Some(self.revision) {
            return Err(conflict());
        }
        let next = self.revision.checked_add(1).ok_or_else(storage)?;
        let action = s(&body["action"]);
        let resolve = |item: &Value| {
            let id = s(&item["operator_id"]);
            let (id, f) = facts.get_key_value(id).ok_or_else(conflict)?;
            if item["basis"] != basis(id, f)? {
                return Err(conflict());
            }
            Ok((id, f))
        };
        if action == "rumor_batch" {
            let ids = body["ids"].as_array().ok_or_else(bad)?;
            if !exact(body, "action expected_revision ids") || ids.len() > facts.len() {
                return Err(bad());
            }
            let mut selected = BTreeSet::new();
            for value in ids {
                let id = value.as_str().ok_or_else(bad)?;
                let f = facts.get(id).ok_or_else(bad)?;
                if !selected.insert(id) {
                    return Err(bad());
                }
                self.check_rumor(id, f, today)?;
            }
            self.reviews.retain(|id, review| {
                review.rumor = selected.remove(id.as_str());
                review.keep()
            });
            for id in selected {
                self.reviews.entry(id.to_owned()).or_default().rumor = true;
            }
            self.rumor_set = true;
        } else if action == "rumor" {
            if !exact(body, "action expected_revision operator_id basis claimed")
                || !body["operator_id"].is_string()
                || !body["basis"].is_string()
            {
                return Err(bad());
            }
            let (id, f) = resolve(body)?;
            let claimed = body["claimed"].as_bool().ok_or_else(bad)?;
            if claimed {
                self.check_rumor(id, f, today)?;
                self.reviews.entry(id.clone()).or_default().rumor = true;
            } else if let Some(review) = self.reviews.get_mut(id) {
                review.rumor = false;
                if !review.keep() {
                    self.reviews.remove(id);
                }
            }
        } else if action == "draws_batch" {
            let items = body["items"].as_array().ok_or_else(bad)?;
            if !exact(body, "action expected_revision items") || !(1..=200).contains(&items.len()) {
                return Err(bad());
            }
            let mut changes = BTreeMap::new();
            for item in items {
                if !exact(item, "operator_id basis total") || !item["operator_id"].is_string() {
                    return Err(bad());
                }
                let (id, f) = resolve(item)?;
                let review = self.reviews.get(id);
                let view = f.summary(review, self.join_date, today);
                if changes.contains_key(id)
                    || view["auto"] != false
                    || view["issue"] != ""
                    || view["pending"] != 0
                {
                    return Err(bad());
                }
                changes.insert(id.clone(), f.check_draws(review, &view, item, false)?);
            }
            for (id, draws) in changes {
                self.reviews.entry(id).or_default().draws = Some(draws);
            }
        } else if action == "join" {
            if !exact(body, "action expected_revision join_date") {
                return Err(bad());
            }
            self.join_date = if body["join_date"].is_null() {
                None
            } else {
                let d = s(&body["join_date"]).parse::<Day>().map_err(|_| bad())?;
                if d > today
                    || d.to_string() != body["join_date"]
                    || d.to_string().as_str() < "2023-01-01"
                {
                    return Err(bad());
                }
                Some(d)
            };
        } else {
            let (id, f) = resolve(body)?;
            let mut review = self.reviews.remove(id).unwrap_or_default();
            let view = f.summary(Some(&review), self.join_date, today);
            let latest = f.scans.last().ok_or_else(bad)?;
            let keys = |extra: &str| {
                exact(
                    body,
                    &format!("action expected_revision operator_id basis {extra}"),
                )
            };
            match action {
                "auto" if keys("") => review.draws = None,
                "draws" if keys("total included") => {
                    let included = body["included"].as_bool().ok_or_else(bad)?;
                    review.draws = Some(f.check_draws(Some(&review), &view, body, included)?);
                }
                _ => {
                    let issue = s(&view["issue"]);
                    let candidate = view["candidate"]["stage"].as_i64().ok_or_else(bad)?;
                    let level = match action {
                        "stage" if keys("stage") && matches!(issue, "operator" | "stage") => {
                            let stage = body["stage"].as_i64().ok_or_else(bad)?;
                            let lo = view["range"][0].as_i64().unwrap_or(candidate);
                            let hi = view["range"][1].as_i64().unwrap_or(candidate);
                            if !(lo..=hi).contains(&stage) {
                                return Err(bad());
                            }
                            let awakened = if issue == "operator" && view["candidate"] == view["current"] {
                                view["candidate"]["awakened"].as_bool()
                            } else {
                                None
                            };
                            Level::new(stage, awakened)
                        }
                        "awaken" if keys("awakened") && issue == "awaken" => {
                            Level::new(25, Some(body["awakened"].as_bool().ok_or_else(bad)?))
                        }
                        "holding" if keys("") && issue == "holding" => {
                            Level::new(candidate, view["candidate"]["awakened"].as_bool())
                        }
                        _ => return Err(bad()),
                    }
                    .ok_or_else(bad)?;
                    review.level = Some(CheckedLevel {
                        base: Reference::new(latest),
                        level,
                        holding: (action == "holding").then_some(latest.holding),
                    });
                }
            }
            if review.keep() {
                self.reviews.insert(id.to_owned(), review);
            }
        }
        self.revision = next;
        Ok(())
    }
}

fn unclaimed_choices(
    pools: &[Pool],
    game: &str,
    today: Day,
    events: &[Event],
    batches: Vec<Batch>,
) -> Vec<Value> {
    let mut pulls = HashMap::<_, KnownPulls>::new();
    for batch in batches {
        pulls.entry(batch.pool_id).or_default().batches += batch.total_pull_count;
    }
    for event in events {
        pulls.entry(event.pool_id.clone()).or_default().add(event);
    }
    let mut choices = Vec::new();
    for pool in pools {
        let snapshot = pool.view();
        if snapshot.game != game || !snapshot.allow_cumulative_choice
            || snapshot.end_date.as_ref().and_then(|d| d.parse::<Day>().ok()).is_none_or(|d| d >= today)
        {
            continue;
        }
        let total = pulls.remove(&pool.pool_id).unwrap_or_default().total(pool.progress.unwrap_or(0));
        let tiers = (total / 300).min(3);
        let missing = tiers - pool.cumulative_choice_agent_ids.len() as i64;
        if missing > 0 {
            choices.push(json!({"pool_id":pool.pool_id,"name":snapshot.name,"pulls":tiers*300,"missing":missing}));
        }
    }
    choices
}

pub fn project(
    facts: &mut BTreeMap<String, Facts>,
    game: &str,
    catalog: &crate::recruitment::catalog::Catalog,
    archive: &crate::recruitment::Archive,
    events: Vec<Event>,
    batches: Vec<Batch>,
    today: Day,
) -> Vec<Value> {
    for p in catalog
        .pools
        .values()
        .filter(|p| p.game == game && !p.hidden && !p.allow_custom_up)
    {
        let Some(day) = p.start_date.as_ref().and_then(|d| d.parse::<Day>().ok()) else {
            continue;
        };
        for slot in p.up_agents.iter().filter(|s| s.active) {
            if let Some(f) = slot.operator_id.as_ref().and_then(|id| facts.get_mut(id)) {
                f.launch = Some(f.launch.map_or(day, |d| d.min(day)));
            }
        }
    }
    if archive.game_snapshot != game {
        return vec![];
    }
    let pools = catalog.project(archive.pools.clone(), None);
    let choices = unclaimed_choices(&pools, game, today, &events, batches);
    let mut by_pool = HashMap::new();
    let temps: HashMap<_, _> = archive
        .temporary_agents
        .iter()
        .map(|t| (&t.agent_id, t))
        .collect();
    for pool in &pools {
        let snapshot = pool.view();
        if snapshot.game != game {
            continue;
        }
        by_pool.insert(&pool.pool_id, pool);
        let mut indices = HashMap::new();
        for key in &pool.cumulative_choice_agent_ids {
            let id = snapshot
                .up_agents
                .iter()
                .find(|s| s.id == *key)
                .and_then(|s| s.operator_id.as_ref())
                .or_else(|| temps.get(key)?.mapped_agent_id.as_ref())
                .unwrap_or(key);
            if let Some(f) = facts.get_mut(id) {
                let n = indices.entry(id).or_insert(0);
                *n += 1;
                f.gains.push(Gain {
                    id: pool.pool_id.clone(),
                    choice: Some(*n),
                    acquired: None,
                    end: snapshot.end_date.as_ref().and_then(|d| d.parse().ok()),
                    booked: None,
                });
            }
        }
    }
    let mut seen = HashSet::new();
    for e in events {
        if e.agent_snapshot.rarity != 5
            || e.deleted_at.is_some()
            || e.pool_snapshot.game != game
            || !seen.insert(e.event_id.clone())
        {
            continue;
        }
        let agent = &e.agent_snapshot.agent_id;
        let pool = by_pool.get(&e.pool_id).copied();
        let (matched, _) = crate::recruitment::stats::identity(&e, pool, temps.get(agent).copied());
        let Some(f) = facts.get_mut(matched.unwrap_or(agent)) else {
            continue;
        };
        let end = pool
            .and_then(|p| p.view().end_date.as_ref())
            .or(e.pool_snapshot.end_date.as_ref());
        f.gains.push(Gain {
            id: e.event_id,
            choice: None,
            acquired: e.acquired_date.and_then(|d| d.parse().ok()),
            end: end.and_then(|d| d.parse().ok()),
            booked: e
                .created_at
                .parse()
                .ok()
                .max(e.imported_at.and_then(|t| t.parse().ok())),
        });
    }
    for f in facts.values_mut() {
        f.gains
            .sort_by(|a, b| (&a.id, a.choice).cmp(&(&b.id, b.choice)));
    }
    choices
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recruitment::{Archive, Event, catalog::Catalog};
    use chrono::Duration;

    fn at(day: i64) -> Time {
        Time::UNIX_EPOCH + Duration::days(20_000 + day)
    }
    fn level(stage: i64) -> Level {
        Level {
            stage,
            awakened: Some(false),
        }
    }
    fn observation(day: i64, stage: i64) -> Observation {
        Observation {
            at: at(day),
            level: level(stage),
            verified: false,
            manual: false,
            paired_from: None,
        }
    }
    fn sample(holdings: &[i64]) -> Facts {
        Facts {
            current: Some(level(13)),
            levels: vec![observation(0, 13)],
            scans: holdings
                .iter()
                .enumerate()
                .map(|(i, &holding)| Scan {
                    id: i.to_string(),
                    at: at(2 + i as i64 * 2),
                    holding,
                    explicit: true,
                })
                .collect(),
            gains: (0..3)
                .map(|n| Gain {
                    id: n.to_string(),
                    choice: None,
                    acquired: None,
                    end: None,
                    booked: Some(at(1)),
                })
                .collect(),
            ..Facts::default()
        }
    }
    fn view(f: &Facts) -> Value {
        f.summary(None, Some(calendar(at(-135))), calendar(at(4)))
    }
    fn apply(f: &Facts, review: &mut Settings, mut b: Value) -> Result<()> {
        b["expected_revision"] = json!(review.revision);
        b["basis"] = json!("test");
        b["operator_id"] = json!("char_a");
        review.change(
            &b,
            &BTreeMap::from([(
                "char_a".into(),
                Facts {
                    scans: f.scans.clone(),
                    gains: f.gains.clone(),
                    levels: f.levels.clone(),
                    current: f.current,
                    ..Facts::default()
                },
            )]),
            calendar(at(10)),
            |_, _| Ok("test".into()),
        )
    }
    fn checked(f: &Facts, settings: &Settings) -> Value {
        f.summary(settings.reviews.get("char_a"), None, calendar(at(7)))
    }

    fn blank(totals: &[i64]) -> Facts {
        Facts {
            levels: vec![observation(0, 1)],
            current: Some(level(1)),
            gains: vec![],
            ..sample(totals)
        }
    }

    #[test]
    fn unowned_requires_a_recorded_roster_and_no_recruitment() -> Result<()> {
        let mut facts = BTreeMap::from([("a".into(), Facts {
            current: None,
            levels: vec![],
            ..blank(&[12])
        })]);
        let mut entries = json!({});
        mark_unowned(&mut facts, &entries);
        assert_eq!(view(&facts["a"])["unowned"], false);
        entries["b"] = json!({"star_level":1});
        mark_unowned(&mut facts, &entries);
        assert_eq!(view(&facts["a"])["issue"], "operator");
        assert_eq!(view(&facts["a"])["unowned"], true);
        entries["a"] = json!({"huaji":{"owned":false,"stage":0}});
        mark_unowned(&mut facts, &entries);
        let f = facts.get_mut("a").ok_or_else(conflict)?;
        assert_eq!(view(f)["unowned"], true);
        f.gains = sample(&[]).gains;
        assert_eq!(view(f)["unowned"], false);
        f.gains.clear();
        entries["a"] = json!({"huaji":{"owned":true,"stage":null}});
        mark_unowned(&mut facts, &entries);
        assert_eq!(view(&facts["a"])["unowned"], false);
        Ok(())
    }

    #[test]
    fn recent_uses_accepted_points_and_restarts_after_a_loss() {
        let mut f = blank(&[80, 85, 1, 168, 329]);
        f.scans[0].at = at(-81);
        f.scans[1].at = at(-80);
        assert_eq!(view(&f)["recent"], json!({"days":90,"gained":4}));
        let day = |n| calendar(at(n));
        assert_eq!(
            recent(&[(day(0), 80), (day(1), 95), (day(2), 81), (day(4), 84)]),
            json!({"days":2,"gained":3})
        );
        assert!(recent(&[(day(1), 1), (day(1), 2)]).is_null());
        assert!(recent(&[(day(1), 2), (day(2), 1)]).is_null());
    }

    #[test]
    fn unclaimed_choices_use_known_pulls_only_after_pool_ends()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let today = calendar(at(5));
        let ended = Some(calendar(at(4)));
        let pool = |id: &str, end: Option<Day>, progress: i64, ids: &[&str]| json!({
            "pool_id":id, "progress":progress, "cumulative_choice_agent_ids":ids,
            "snapshot":{"name":id,"game":"如鸢","end_date":end,"allow_cumulative_choice":true}
        });
        let archive = serde_json::from_value(json!({"account_id":"a","game_snapshot":"如鸢","pools":[
            pool("empty", ended, 10, &[]), pool("part", ended, 602, &["a"]),
            pool("max", ended, 1200, &[]), pool("done", ended, 300, &["b"]),
            pool("open", Some(today), 300, &[]), pool("unknown", None, 300, &[]),
            pool("short", ended, 299, &[])
        ]}))?;
        let batch = serde_json::from_value(json!({
            "batch_id":"b","pool_id":"empty","created_at":at(1),"total_pull_count":280
        }))?;
        let event: Event = serde_json::from_value(json!({
            "event_id":"e","pool_id":"empty","pool_snapshot":{"name":"empty","game":"如鸢"},
            "agent_snapshot":{"agent_id":"a","name":"a"},"created_at":at(1),"sort_order":1,"pull_span":10
        }))?;
        let mut included = event.clone();
        included.batch_id = Some("b".into());
        included.pull_span = Some(300);
        let choices = project(
            &mut BTreeMap::new(), "如鸢", &Catalog::new(vec![], vec![]), &archive,
            vec![event, included], vec![batch], today,
        );
        assert_eq!(choices, vec![
            json!({"pool_id":"empty","name":"empty","pulls":300,"missing":1}),
            json!({"pool_id":"part","name":"part","pulls":600,"missing":1}),
            json!({"pool_id":"max","name":"max","pulls":900,"missing":3}),
        ]);
        Ok(())
    }

    #[test]
    fn rumor_survives_scans_and_rechecks_negative_manual_counts() -> Result<()> {
        let mut settings = Settings::default();
        let claim = |claimed: bool| json!({"action":"rumor","claimed":claimed});
        let f = blank(&[5, 85]);
        apply(&f, &mut settings, claim(true))?;
        assert!(!settings.rumor_set);
        let v = checked(&f, &settings);
        assert_eq!(v["total"], 85);
        assert_eq!(v["auto"], true);
        assert_eq!(v["picked"], 75);
        assert_eq!(v["recent"]["days"], 2);
        assert_eq!(checked(&blank(&[5, 85, 165]), &settings)["auto"], false);
        let f = blank(&[5, 85, 89]);
        assert_eq!(checked(&f, &settings)["picked"], 79);
        apply(&f, &mut settings, json!({"action":"draws","total":1,"included":false}))?;
        let v = checked(&f, &settings);
        assert_eq!(v["picked"], -1);
        assert_eq!(v["issue"], "draws");
        apply(&f, &mut settings, claim(true))?;
        apply(&f, &mut settings, claim(false))?;
        assert_eq!(checked(&f, &settings)["picked"], 9);
        assert_eq!(apply(&f, &mut settings, claim(true)).unwrap_err().0, 422);
        Ok(())
    }

    #[test]
    fn rumor_batch_validates_before_replacing_and_accepts_empty() -> Result<()> {
        let facts = BTreeMap::from([
            ("a".into(), blank(&[10])),
            ("b".into(), blank(&[160])),
            ("few".into(), blank(&[9])),
            ("absent".into(), Facts { current: None, ..blank(&[90]) }),
        ]);
        let mut settings = Settings::default();
        let mut save = |revision, ids: &[&str]| {
            let body = json!({"action":"rumor_batch","expected_revision":revision,"ids":ids});
            settings.change(&body, &facts, calendar(at(10)), |_, _| unreachable!())?;
            Ok::<_, Error>((settings.rumor_set, settings.reviews.keys().cloned().collect::<Vec<_>>()))
        };
        for id in ["a", "few", "absent", "unknown"] {
            assert_eq!(save(0, &["a", id]).unwrap_err().0, 422);
        }
        assert_eq!(save(0, &["a"])?, (true, vec!["a".to_owned()]));
        assert_eq!(save(0, &[]).unwrap_err().0, 409);
        assert_eq!(save(1, &["b"])?.1, ["b"]);
        assert_eq!(save(2, &[])?, (true, vec![]));
        Ok(())
    }

    #[test]
    fn rumor_adjusts_pace_date_and_pending_suggestion() -> Result<()> {
        let mut f = sample(&[45, 130]);
        let mut pending = f.gains[0].clone();
        pending.id = "late".into();
        pending.booked = Some(at(5));
        f.gains.push(pending);
        let mut settings = Settings::default();
        assert_eq!(view(&f)["suggested"], 3);
        apply(&f, &mut settings, json!({"action":"rumor","claimed":true}))?;
        let v = f.summary(settings.reviews.get("char_a"), Some(calendar(at(-135))), calendar(at(4)));
        assert_eq!(v["suggested"], 2);
        assert_eq!(v["picked"], 90);
        assert_eq!(v["days_per_piece"], 140.0 / 90.0);
        assert_eq!(v["eta"], json!(calendar(at(4)) + Days::new(32)));
        Ok(())
    }

    #[test]
    fn auto_zero_uses_only_the_last_accepted_point() -> Result<()> {
        let mut f = blank(&[79, 158, 1, 237]);
        let v = view(&f);
        assert_eq!(v["auto"], true);
        assert_eq!(v["duplicates"], 0);
        assert_eq!(v["picked"], 237);
        for totals in [&[80][..], &[79, 159, 160]] {
            let v = view(&blank(totals));
            assert_eq!(v["auto"], false);
            assert!(v["duplicates"].is_null());
        }
        let mut settings = Settings::default();
        apply(&f, &mut settings, json!({"action":"draws","total":1,"included":false}))?;
        assert_eq!(checked(&f, &settings)["auto"], false);
        assert_eq!(checked(&f, &settings)["duplicates"], 1);
        f.gains.push(sample(&[]).gains.remove(0));
        assert_eq!(view(&f)["auto"], false);
        assert_eq!(view(&f)["duplicates"], 0);
        Ok(())
    }

    #[test]
    fn batch_checks_every_item_before_applying_one_revision() -> Result<()> {
        let mut pending = blank(&[100]);
        let mut gain = sample(&[]).gains.remove(0);
        gain.booked = None;
        pending.gains.push(gain);
        let facts = BTreeMap::from([
            ("a".into(), blank(&[80])),
            ("b".into(), blank(&[160])),
            ("auto".into(), blank(&[79])),
            ("issue".into(), blank(&[120, 110])),
            ("pending".into(), pending),
            ("known".into(), sample(&[100])),
        ]);
        let mut settings = Settings::default();
        let today = calendar(at(10));
        let basis = |id: &str, _: &Facts| Ok(id.to_owned());
        let item = |id: &str| json!({"operator_id":id,"basis":id,"total":1});
        let batch = |items: Vec<Value>| json!({"action":"draws_batch","expected_revision":0,"items":items});
        let mut invalid = vec![batch(vec![]), batch(vec![item("a"); 201])];
        for id in ["a", "auto", "issue", "pending"] {
            invalid.push(batch(vec![item("a"), item(id)]));
        }
        for total in [json!(-1), json!(0.5), json!("1")] {
            let mut bad = item("b");
            bad["total"] = total;
            invalid.push(batch(vec![item("a"), bad]));
        }
        for change in invalid {
            assert_eq!(settings.change(&change, &facts, today, basis).unwrap_err().0, 422);
        }
        let mut change = batch(vec![item("a"), item("b"), item("known")]);
        change["items"][1]["basis"] = json!("old");
        assert_eq!(settings.change(&change, &facts, today, basis).unwrap_err().0, 409);
        assert!(settings.reviews.is_empty());
        assert_eq!(settings.revision, 0);
        change["items"][1]["basis"] = json!("b");
        change["items"][1]["total"] = json!(0);
        settings.change(&change, &facts, today, basis)?;
        assert_eq!(settings.revision, 1);
        for (id, total) in [("a", 1), ("b", 0), ("known", 1)] {
            let v = facts[id].summary(settings.reviews.get(id), None, today);
            assert_eq!(v["manual"]["total"], total);
        }
        assert_eq!(settings.change(&change, &facts, today, basis).unwrap_err().0, 409);
        change["expected_revision"] = json!(1);
        change["items"][2]["total"] = json!(2);
        settings.change(&change, &facts, today, basis)?;
        assert_eq!(settings.revision, 2);
        Ok(())
    }

    #[test]
    fn crossing_requires_the_last_node_and_certain_duplicates() {
        for (holding, issue) in [(175, "stage"), (150, "stage"), (20, "")] {
            let mut f = sample(&[170, holding]);
            f.levels.push(observation(5, 19));
            f.current = Some(level(19));
            let v = view(&f);
            assert_eq!(v["issue"], issue);
            assert_eq!(v["picked"], 140);
            assert_eq!(v["record_id"], if issue.is_empty() { "1" } else { "0" });
        }
        let mut f = sample(&[170, 180]);
        f.gains.pop();
        for id in ["x", "y"] {
            f.gains.push(Gain {
                id: id.into(),
                acquired: Some(calendar(at(3))),
                booked: Some(at(6)),
                end: None,
                choice: None,
            });
        }
        f.levels.push(observation(5, 19));
        f.current = Some(level(19));
        assert_eq!(view(&f)["picked"], 220);
        assert_eq!(view(&f)["target"]["gap"], 100);
    }
    #[test]
    fn rejected_scans_never_become_the_floor_and_checks_resolve() -> Result<()> {
        let mut f = sample(&[170, 20, 21]);
        assert_eq!(view(&f)["record_id"], "0");
        assert_eq!(view(&f)["issue"], "operator");
        let mut settings = Settings::default();
        apply(&f, &mut settings, json!({"action":"stage","stage":13}))?;
        assert_eq!(checked(&f, &settings)["issue"], "holding");
        apply(&f, &mut settings, json!({"action":"holding"}))?;
        assert_eq!(checked(&f, &settings)["issue"], "");
        assert_eq!(checked(&f, &settings)["picked"], -9);
        f.scans[2].holding = 175;
        assert_eq!(checked(&f, &settings)["picked"], 145);
        f.scans.truncate(1);
        assert_eq!(checked(&f, &settings)["picked"], 140);
        let mut f = sample(&[170, 710, 170]);
        f.levels.push(Observation {
            verified: true,
            ..observation(7, 13)
        });
        assert_eq!(view(&f)["issue"], "holding");
        f.scans[1].holding = 170;
        assert_eq!(view(&f)["issue"], "");
        Ok(())
    }
    #[test]
    fn manual_correction_caps_earlier_scans_and_checked_awakening() -> Result<()> {
        let mut f = sample(&[20, 30]);
        f.levels = vec![observation(0, 25), observation(3, 25)];
        f.levels[1].level.awakened = None;
        f.current = Some(f.levels[1].level);
        let mut settings = Settings::default();
        apply(&f, &mut settings, json!({"action":"awaken","awakened":false}))?;
        let original = checked(&f, &settings);
        let correction = Observation {
            manual: true,
            verified: true,
            ..observation(5, 19)
        };
        f.levels.push(correction);
        f.current = Some(correction.level);
        let v = checked(&f, &settings);
        assert_eq!(v["issue"], "");
        assert_eq!(v["current"], json!(level(19)));
        assert_eq!(v["total"], 310);
        assert_eq!(v["recent"]["gained"], 10);
        assert_eq!(v["target"]["target"], 25);
        assert_eq!(v["target"]["awakening"], false);

        f.levels.push(Observation { at: at(6), level: level(25), ..correction });
        f.current = Some(level(25));
        assert_eq!(checked(&f, &settings), original);
        Ok(())
    }
    #[test]
    fn manual_correction_below_paired_upgrade_requires_new_scan() {
        let mut f = sample(&[170]);
        f.levels.push(Observation {
            paired_from: Some(level(13)),
            ..observation(3, 19)
        });
        f.levels.push(Observation {
            manual: true,
            verified: true,
            ..observation(4, 13)
        });
        assert_eq!(view(&f)["issue"], "bag");
    }
    #[test]
    fn post_scan_rewards_change_balance_and_eta_but_not_pickups() {
        let mut f = sample(&[148]);
        let before = view(&f);
        let basis = json!(f);
        f.rewards.push((at(4), 1));
        let after = view(&f);
        assert_eq!(json!(f), basis);
        assert_eq!(after["holding"], 149);
        assert_eq!(after["post_scan_gained"], 1);
        assert_eq!(after["target"]["gap"], 1);
        assert_eq!(after["eta"], json!(calendar(at(4)) + Days::new(2)));
        for key in ["total", "picked", "as_of", "duplicates", "recent", "days_per_piece"] {
            assert_eq!(after[key], before[key]);
        }
        f.rewards.push((at(4), 1));
        assert_eq!(view(&f)["target"]["gap"], 0);
        assert!(view(&f)["eta"].is_null());
    }
    #[test]
    fn upgrade_can_only_spend_rewards_already_received() {
        let mut f = sample(&[149]);
        f.current = Some(level(19));
        f.levels.push(Observation {
            paired_from: Some(level(13)),
            ..observation(3, 19)
        });
        f.rewards.push((at(3) + Duration::minutes(1), 1));
        assert_eq!(view(&f)["issue"], "bag");
        f.rewards[0].0 = at(3) - Duration::minutes(1);
        let result = view(&f);
        assert_eq!(result["issue"], "");
        assert_eq!(result["holding"], 0);
        assert_eq!(result["picked"], 119);
    }
    #[test]
    fn paired_upgrade_moves_balance_and_default_target_without_moving_day() {
        let mut f = sample(&[170]);
        f.levels.push(Observation {
            paired_from: Some(level(13)),
            ..observation(3, 19)
        });
        f.current = Some(level(19));
        let v = view(&f);
        assert_eq!(v["target"]["gap"], 260);
        assert_eq!(v["picked"], 140);
        assert_eq!(v["holding"], 20);
        assert_eq!(v["eta"], json!(calendar(at(2)) + Days::new(257)));
        f.levels.pop();
        f.current = Some(level(13));
        assert_eq!(view(&f)["holding"], 170);
        assert_eq!(view(&f)["target"]["target"], 19);
    }
    #[test]
    fn late_batch_does_not_consume_a_long_intervals_growth() -> Result<()> {
        let mut f = sample(&[170, 270]);
        for id in ["a", "b", "c"] {
            f.gains.push(Gain {
                id: id.into(),
                choice: None,
                booked: Some(at(5)),
                end: None,
                acquired: None,
            });
        }
        let v = view(&f);
        assert_eq!(v["picked"], 240);
        assert_eq!(v["pending"], 3);
        assert_eq!(v["suggested"], 5);
        f.gains[3].acquired = Some(calendar(at(6)));
        f.gains[3].booked = Some(at(1));
        f.gains[4].acquired = Some(calendar(at(4)));
        assert_eq!(view(&f)["pending"], 2);
        assert_eq!(view(&f)["later"], 1);
        let mut settings = Settings::default();
        apply(
            &f,
            &mut settings,
            json!({"action":"draws","included":true,"total":3}),
        )?;
        assert_eq!(checked(&f, &settings)["pending"], 0);
        f.scans.push(Scan {
            id: "2".into(),
            at: at(7),
            holding: 350,
            explicit: true,
        });
        assert_eq!(checked(&f, &settings)["duplicates"], 4);
        Ok(())
    }
    #[test]
    fn unknown_zero_earlier_ownership_and_manual_baseline() -> Result<()> {
        let mut f = sample(&[170]);
        f.gains.clear();
        assert!(view(&f)["duplicates"].is_null());
        let mut settings = Settings::default();
        apply(
            &f,
            &mut settings,
            json!({"action":"draws","included":false,"total":0}),
        )?;
        assert_eq!(checked(&f, &settings)["picked"], 300);
        apply(&f, &mut settings, json!({"action":"auto"}))?;
        assert!(checked(&f, &settings)["picked"].is_null());
        f = sample(&[170]);
        f.gains.pop();
        for g in &mut f.gains {
            g.acquired = Some(calendar(at(1)));
        }
        assert_eq!(view(&f)["duplicates"], 2);
        apply(
            &f,
            &mut settings,
            json!({"action":"draws","included":false,"total":2}),
        )?;
        f.gains.clear();
        f.gains.push(Gain {
            id: "old".into(),
            choice: None,
            acquired: Some(calendar(at(1))),
            end: None,
            booked: Some(at(3)),
        });
        f.gains.push(Gain {
            id: "new".into(),
            choice: None,
            acquired: None,
            end: None,
            booked: Some(at(3)),
        });
        f.scans.push(Scan {
            id: "1".into(),
            at: at(4),
            holding: 170,
            explicit: true,
        });
        assert_eq!(
            checked(&f, &settings)["manual"],
            json!({"total":2,"since":1})
        );
        assert_eq!(checked(&f, &settings)["issue"], "draws");
        apply(
            &f,
            &mut settings,
            json!({"action":"draws","included":false,"total":2}),
        )?;
        assert_eq!(checked(&f, &settings)["picked"], 140);
        f.scans.pop();
        assert_eq!(checked(&f, &settings)["stale_total"], 2);
        Ok(())
    }
    #[test]
    fn awakening_and_net_loss_are_not_zero() -> Result<()> {
        let mut f = sample(&[0]);
        f.current = Level::new(25, None);
        f.levels.clear();
        assert_eq!(view(&f)["issue"], "awaken");
        let mut settings = Settings::default();
        apply(
            &f,
            &mut settings,
            json!({"action":"awaken","awakened":true}),
        )?;
        assert_eq!(checked(&f, &settings)["total"], 660);
        apply(
            &f,
            &mut settings,
            json!({"action":"draws","included":false,"total":9}),
        )?;
        let v = checked(&f, &settings);
        assert_eq!(v["picked"], -60);
        assert_eq!(v["target"]["state"], "full");
        assert!(v["eta"].is_null());
        Ok(())
    }
    #[test]
    fn no_observation_from_late_import_and_no_floor_for_first_scan() -> Result<()> {
        let mut f = sample(&[170, 70]);
        f.levels.push(observation(5, 13));
        assert_eq!(view(&f)["issue"], "operator");
        f.levels[1].verified = true;
        assert_eq!(view(&f)["issue"], "holding");
        let mut settings = Settings::default();
        apply(&f, &mut settings, json!({"action":"holding"}))?;
        assert_eq!(checked(&f, &settings)["picked"], 40);
        assert_eq!(checked(&f, &settings)["issue"], "");

        f.scans.remove(0);
        f.levels[1] = observation(5, 19);
        f.current = Some(level(19));
        assert_eq!(view(&f)["issue"], "stage");
        let mut checked_stage = Settings::default();
        apply(&f, &mut checked_stage, json!({"action":"stage","stage":14}))?;
        let v = checked(&f, &checked_stage);
        assert_eq!(v["issue"], "bag");
        assert_eq!(v["picked"], 60);
        assert!(v["target"].is_null());
        assert!(v["eta"].is_null());

        f.scans[0].holding = 170;
        let v = checked(&f, &checked_stage);
        assert_eq!(v["issue"], "");
        assert_eq!(v["spent"], 280);
        assert_eq!(v["holding"], 40);
        assert_eq!(v["total"], 320);
        assert_eq!(v["picked"], 160);
        assert_eq!(v["target"]["gap"], 240);
        Ok(())
    }

    #[test]
    fn unpaired_trade_or_missed_scan_preserves_last_settlement() {
        let mut f = sample(&[170, 175]);
        f.unpaired = Some(at(5));
        let result = view(&f);
        assert_eq!(result["issue"], "bag");
        assert!(result["target"].is_null());
        f.unpaired = None;
        f.missed = Some(calendar(at(6)));
        f.levels.push(observation(5, 19));
        let result = view(&f);
        assert_eq!(result["issue"], "bag");
        assert_eq!(result["picked"], 145);
        assert_eq!(result["record_id"], "1");
    }

    #[test]
    fn first_pending_copy_is_not_a_duplicate_and_dates_take_precedence() {
        let mut f = sample(&[170]);
        f.gains.truncate(1);
        f.gains[0].booked = Some(at(3));
        assert!(view(&f)["duplicates"].is_null());
        assert_eq!(view(&f)["included_total"], 0);
        let mut low = blank(&[79]);
        low.gains.clone_from(&f.gains);
        assert_eq!(view(&low)["auto"], true);
        assert_eq!(view(&low)["included_total"], 0);
        f.gains[0].end = Some(calendar(at(1)));
        assert_eq!(view(&f)["duplicates"], 0);
        f.gains[0].acquired = Some(calendar(at(3)));
        assert_eq!(view(&f)["later"], 1);
    }

    #[test]
    fn choices_count_positions_fallback_once_and_survive_reordering()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let mut f = sample(&[170]);
        f.gains.clear();
        let mut facts = BTreeMap::from([("a".into(), f)]);
        let archive: Archive = serde_json::from_value(
            json!({"account_id":"a","game_snapshot":"如鸢","pools":[
                {"pool_id":"p","snapshot":{"name":"p","game":"如鸢","end_date":calendar(at(1))},"cumulative_choice_agent_ids":["a","b","a"],"cumulative_choice_agent_id":"a"},
                {"pool_id":"q","snapshot":{"name":"q","game":"如鸢"},"cumulative_choice_agent_id":"a"}
            ]}),
        )?;
        let event: Event = serde_json::from_value(
            json!({"event_id":"one","pool_id":"p","agent_snapshot":{"agent_id":"a","name":"a","rarity":5},"pool_snapshot":{"name":"p","game":"如鸢"},"created_at":at(1),"imported_at":at(3),"sort_order":1}),
        )?;
        let catalog = Catalog::new(vec![], vec![]);
        project(
            &mut facts,
            "如鸢",
            &catalog,
            &archive,
            vec![event.clone(), event],
            vec![],
            calendar(at(10)),
        );
        let f = &facts["a"];
        assert_eq!(
            f.gains
                .iter()
                .find(|g| g.id == "one")
                .and_then(|g| g.booked),
            Some(at(3))
        );
        assert_eq!(view(f)["duplicates"], 2);
        assert_eq!(view(f)["pending"], 1);
        let mut settings = Settings::default();
        assert!(
            apply(
                f,
                &mut settings,
                json!({"action":"draws","included":true,"total":3})
            )
            .is_ok()
        );
        let mut reordered = archive.clone();
        reordered.pools[0].cumulative_choice_agent_ids.swap(0, 1);
        if let Some(f) = facts.get_mut("a") {
            f.gains.clear();
        }
        project(&mut facts, "如鸢", &catalog, &reordered, vec![], vec![], calendar(at(10)));
        assert_eq!(checked(&facts["a"], &settings)["duplicates"], 3);
        assert_eq!(checked(&facts["a"], &settings)["pending"], 0);
        Ok(())
    }
}
