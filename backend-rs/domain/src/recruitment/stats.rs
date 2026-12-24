use super::*;
use catalog::{Catalog, effective};
pub fn permanent(p: &Snapshot) -> bool {
    p.end_date.is_none()
        && matches!(
            p.pool_type
                .as_deref()
                .unwrap_or("")
                .trim()
                .to_lowercase()
                .as_str(),
            "permanent" | "standard" | "常驻" | "常驻卡池" | "常驻招募"
        )
}
fn choice(p: &Snapshot) -> bool {
    let t = p.pool_type.as_deref().unwrap_or("").trim();
    p.allow_custom_up
        || matches!(t.to_lowercase().as_str(), "choice" | "select")
        || t.contains("自选")
}
pub fn identity<'a>(
    e: &'a Event,
    p: Option<&'a Pool>,
    t: Option<&'a Temporary>,
) -> (Option<&'a str>, &'a str) {
    let a = &e.agent_snapshot;
    let slot = p.and_then(|p| p.view().up_agents.iter().find(|x| x.id == a.agent_id));
    (
        slot.and_then(|x| x.operator_id.as_deref())
            .or_else(|| t?.mapped_agent_id.as_deref()),
        slot.map(|x| x.name.as_str())
            .or_else(|| t?.mapped_name.as_deref())
            .unwrap_or(&a.name),
    )
}
#[derive(Default)]
struct Leaders(HashMap<String, (String, i64)>);
impl Leaders {
    fn add(&mut self, id: &str, name: &str) {
        let item = self.0.entry(id.into()).or_default();
        item.0 = name.into();
        item.1 += 1
    }
    fn top(&self, two: bool) -> Value {
        let mut rows: Vec<_> = self.0.iter().collect();
        rows.sort_by(|(a, (_, x)), (b, (_, y))| {
            y.cmp(x)
                .then_with(|| a.encode_utf16().cmp(b.encode_utf16()))
        });
        let max = rows.first().map(|r| r.1.1).unwrap_or(0);
        Value::Array(
            rows.into_iter()
                .take(if two { 2 } else { usize::MAX })
                .take_while(|(_, (_, n))| two || *n == max)
                .map(|(id, (name, n))| json!({"agent_id":id,"name":name,"count":n}))
                .collect(),
        )
    }
}
#[derive(Default)]
struct Up {
    wins: i64,
    known: i64,
    unknown: i64,
    guaranteed: i64,
}
#[derive(Default)]
pub(crate) struct KnownPulls {
    recorded: i64,
    pub(crate) batches: i64,
}
impl KnownPulls {
    pub(crate) fn add(&mut self, e: &Event) {
        if e.agent_snapshot.rarity != 4 && e.batch_id.is_none() {
            self.recorded += e.pull_span.unwrap_or(0);
        }
    }
    pub(crate) fn total(&self, progress: i64) -> i64 {
        self.recorded + self.batches + progress
    }
}
#[derive(Default)]
struct Totals {
    known: KnownPulls,
    events: i64,
    fours: i64,
    exact: i64,
    unknown: i64,
    pulls: i64,
    golds: i64,
    early: i64,
    small: i64,
    wins: i64,
    previous: Option<&'static str>,
    up: Up,
    counts: HashMap<String, i64>,
    leaders: Leaders,
}
fn ratio(n: i64, d: i64, scale: f64, precision: f64) -> Option<f64> {
    (d > 0).then(|| (n as f64 / d as f64 * scale).round() / precision)
}
impl Totals {
    fn add(&mut self, e: &Event, status: &str) {
        self.events += 1;
        let rarity = e.agent_snapshot.rarity;
        if rarity == 4 {
            self.fours += 1;
            return;
        }
        if let Some(n) = e.pull_span {
            self.exact += 1;
            self.known.add(e);
            if rarity == 5 && n > 0 {
                self.pulls += n;
                self.golds += 1;
                self.early += i64::from(n <= 30)
            }
        } else {
            self.unknown += 1
        }
        let known = matches!(status, "up" | "non_up") && rarity == 5;
        if rarity == 5 {
            self.up.wins += i64::from(status == "up");
            self.up.known += i64::from(known);
            self.up.unknown += i64::from(!known)
        }
        if known {
            match self.previous {
                None | Some("up") => {
                    self.small += 1;
                    self.wins += i64::from(status == "up")
                }
                Some("non_up") if status == "up" => self.up.guaranteed += 1,
                _ => {}
            }
        }
        self.previous = Some(if !known {
            "unknown"
        } else if status == "up" {
            "up"
        } else {
            "non_up"
        });
    }
    fn summary(
        &self,
        progress: i64,
        unknown: usize,
        baseline: i64,
        pool: Option<&Pool>,
        up: Option<&Up>,
    ) -> Value {
        let counts = pool.map(|p| {
            let mut v = json!({});
            for slot in p.view().up_agents.iter().filter(|x| x.active) {
                let mut n = self.counts.get(&slot.id).copied().unwrap_or(0);
                if let Some(id) = &slot.operator_id
                    && id != &slot.id
                {
                    n += self.counts.get(id).copied().unwrap_or(0)
                }
                v[&slot.id] = json!(n)
            }
            v
        });
        let precision = if pool.is_some() { 10.0 } else { 100.0 };
        let mut row = json!({
            "known_total_pulls":baseline+self.known.total(progress),
            "recorded_pulls": self.known.recorded,
            "batch_pulls": self.known.batches,
            "known_progress": progress,
            "event_count": self.events,
            "exact_event_count": self.exact,
            "unknown_event_count": self.unknown,
            "unknown_progress_count": unknown,
            "has_unknown": unknown>0||self.unknown>0,
            "up_agent_counts": counts,
            "four_star_count": self.fours,
            "average_gold_pulls": ratio(self.pulls,self.golds,precision,precision),
            // A pity sequence belongs to one pool. The account summary only aggregates UP counts.
            "small_pity_win_rate": pool.and(up).and_then(|_|ratio(self.wins,self.small,1000.,10.)),
            "permanent_known_total_pulls": null,
            "most_obtained_gold_agents": null,
            "most_non_up_gold_agents": null,
            "most_permanent_gold_agents": null,
            "up_gold_count": up.map(|x|x.wins),
            "known_up_gold_count": up.map(|x|x.known),
            "unknown_up_gold_count": up.map(|x|x.unknown),
            "total_up_rate": up.and_then(|x|ratio(x.wins,x.known,1000.,10.)),
            "guaranteed_gold_count": up.map(|x|x.guaranteed),
            "early_gold_count": self.early,
            "pity_history_assumption": up.map(|_|"first_gold_small_pity"),
            "pity_status": up.map_or("not_applicable",|x|if x.known+x.unknown==0{"no_samples"}else{"inferred"})
        });
        if pool.is_some_and(|p| permanent(p.view())) {
            row["top_gold_agents"] = self.leaders.top(true)
        }
        row
    }
}
pub struct Stats<'a> {
    catalog: &'a Catalog,
    archive: &'a Archive,
    pools: indexmap::IndexMap<String, Pool>,
    by_pool: HashMap<String, Totals>,
    all: Totals,
    obtained: Leaders,
    off: Leaders,
    regular: Leaders,
}
impl<'a> Stats<'a> {
    pub fn new(catalog: &'a Catalog, archive: &'a Archive, game: &str) -> Self {
        let pools = catalog.project(
            archive.pools.clone(),
            (game == archive.game_snapshot).then_some(game),
        );
        Self {
            catalog,
            archive,
            pools: pools.into_iter().map(|p| (p.pool_id.clone(), p)).collect(),
            by_pool: HashMap::new(),
            all: Totals::default(),
            obtained: Leaders::default(),
            off: Leaders::default(),
            regular: Leaders::default(),
        }
    }
    pub fn batch(&mut self, b: Batch) {
        self.all.known.batches += b.total_pull_count;
        self.by_pool.entry(b.pool_id).or_default().known.batches += b.total_pull_count
    }
    pub fn event(&mut self, e: Event) {
        let agent = &e.agent_snapshot;
        let tmp = self
            .archive
            .temporary_agents
            .iter()
            .find(|x| x.agent_id == agent.agent_id);
        let pool = self.pools.get(&e.pool_id);
        let status = effective(
            &e,
            self.catalog.latest(&e.pool_snapshot),
            tmp.and_then(|x| x.mapped_agent_id.as_deref()),
            pool,
        );
        let t = self.by_pool.entry(e.pool_id.clone()).or_default();
        *t.counts.entry(agent.agent_id.clone()).or_default() += 1;
        self.all.add(&e, status);
        t.add(&e, status);
        if agent.rarity != 5 {
            return;
        }
        let (id, name) = identity(&e, pool, tmp);
        let id = id.unwrap_or(&agent.agent_id);
        self.obtained.add(id, name);
        if let Some(p) = pool {
            if permanent(p.view()) {
                self.regular.add(id, name);
                t.leaders.add(id, name)
            } else if !choice(p.view()) && status == "non_up" {
                self.off.add(id, name)
            }
        }
    }
    pub fn finish(self, game: &str) -> Value {
        let a = self.archive;
        let mut states = json!({});
        let mut summaries = json!({});
        let mut aggregate = None;
        let mut regular = 0;
        let empty = Totals::default();
        for (id, p) in &self.pools {
            let r = p.view();
            let t = self.by_pool.get(id).unwrap_or(&empty);
            if let Some(d) = self.catalog.latest(r) {
                states[id] = json!(if d.hidden {
                    "hidden"
                } else if d.enabled {
                    "enabled"
                } else {
                    "disabled"
                })
            }
            let slots =
                |p: &Pool| !p.snapshot.up_agents.is_empty() || !p.view().up_agents.is_empty();
            let eligible = !permanent(r)
                && !choice(r)
                && (slots(p) || a.pools.iter().any(|old| old.pool_id == *id && slots(old)));
            if eligible {
                let x = aggregate.get_or_insert_with(Up::default);
                x.wins += t.up.wins;
                x.known += t.up.known;
                x.unknown += t.up.unknown;
                x.guaranteed += t.up.guaranteed
            }
            let progress = p.progress.unwrap_or(0);
            if permanent(r) {
                regular += t.known.total(progress)
            }
            summaries[id] = t.summary(
                progress,
                usize::from(p.progress.is_none()),
                0,
                Some(p),
                eligible.then_some(&t.up),
            )
        }
        let mut summary = self.all.summary(
            a.pools.iter().filter_map(|p| p.progress).sum(),
            a.pools.iter().filter(|p| p.progress.is_none()).count(),
            a.baseline,
            None,
            aggregate.as_ref(),
        );
        summary["permanent_known_total_pulls"] = json!(regular);
        summary["most_obtained_gold_agents"] = self.obtained.top(false);
        summary["most_non_up_gold_agents"] = self.off.top(false);
        summary["most_permanent_gold_agents"] = self.regular.top(false);
        json!({
            "account_id":a.account_id,
            "game_snapshot": a.game_snapshot,
            "archive_revision": a.archive_revision,
            "baseline": a.baseline,
            "current_pool_id": a.current_pool_id,
            "pools": self.pools.into_values().collect::<Vec<_>>(),
            "temporary_agents": a.temporary_agents,
            "summary": summary,
            "game_mismatch": game!=a.game_snapshot,
            "pool_summaries": summaries,
            "pool_states": states
        })
    }
}
