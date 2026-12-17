use super::*;
use crate::yearreview::{Period, Read, Unavailable, date, safe};
use indexmap::IndexMap;
use stats::{identity, permanent};
struct Row {
    pool: Pool,
    regular: bool,
    pulls: i64,
    fours: usize,
    golds: usize,
    unknown: usize,
}
struct Gold {
    event: String,
    agent: String,
    operator: Option<String>,
    name: String,
    date: Option<String>,
    pool: String,
    order: i64,
}
impl Gold {
    fn id(&self) -> &str {
        self.operator.as_deref().unwrap_or(&self.agent)
    }
}
pub struct Draws<'a> {
    rows: IndexMap<String, Row>,
    temporary: &'a [Temporary],
    period: &'a Period,
    batches: HashMap<String, String>,
    golds: Vec<Gold>,
}
impl<'a> Draws<'a> {
    pub fn new(pools: Vec<Pool>, temporary: &'a [Temporary], period: &'a Period) -> Self {
        let mut rows = IndexMap::new();
        for pool in pools {
            let regular = permanent(pool.view());
            if !regular
                && !pool
                    .view()
                    .start_date
                    .as_ref()
                    .and_then(|s| s.parse().ok())
                    .is_some_and(|d| (period.from..=period.through).contains(&d))
            {
                continue;
            }
            let pulls = if regular {
                0
            } else {
                pool.progress.unwrap_or(0)
            };
            rows.insert(
                pool.pool_id.clone(),
                Row {
                    pool,
                    regular,
                    pulls,
                    fours: 0,
                    golds: 0,
                    unknown: 0,
                },
            );
        }
        Self {
            rows,
            temporary,
            period,
            batches: HashMap::new(),
            golds: vec![],
        }
    }
    pub fn ids(&self) -> Vec<String> {
        self.rows.keys().cloned().collect()
    }
    pub fn batch(&mut self, b: Batch) -> Read<()> {
        let Some(r) = self.rows.get_mut(&b.pool_id) else {
            return Ok(());
        };
        if r.regular
            && !(self.period.from..=self.period.through)
                .contains(&date(b.created_at.parse().map_err(|_| Unavailable)?))
        {
            return Ok(());
        }
        self.batches.insert(b.batch_id, b.pool_id);
        r.pulls = r.pulls.checked_add(b.total_pull_count).ok_or(Unavailable)?;
        Ok(())
    }
    pub fn event(&mut self, e: Event) -> Read<()> {
        let Some(r) = self.rows.get_mut(&e.pool_id) else {
            return Ok(());
        };
        if let Some(id) = &e.batch_id {
            if self.batches.get(id) != Some(&e.pool_id) {
                return Ok(());
            }
        } else if r.regular {
            let day = match &e.acquired_date {
                Some(d) => d.parse().map_err(|_| Unavailable)?,
                None => date(e.created_at.parse().map_err(|_| Unavailable)?),
            };
            if !(self.period.from..=self.period.through).contains(&day) {
                return Ok(());
            }
        }
        match e.agent_snapshot.rarity {
            4 => {
                r.fours += 1;
                return Ok(());
            }
            5 => r.golds += 1,
            _ => return Ok(()),
        }
        if let Some(span) = e.pull_span {
            if e.batch_id.is_none() {
                r.pulls = r.pulls.checked_add(span).ok_or(Unavailable)?
            }
        } else {
            r.unknown += 1
        }
        let (op, name) = identity(
            &e,
            Some(&r.pool),
            self.temporary
                .iter()
                .find(|t| t.agent_id == e.agent_snapshot.agent_id),
        );
        self.golds.push(Gold {
            operator: op.map(str::to_owned),
            name: name.into(),
            event: e.event_id,
            agent: e.agent_snapshot.agent_id,
            date: e.acquired_date,
            pool: e.pool_id,
            order: e.sort_order,
        });
        Ok(())
    }
    pub fn finish(mut self) -> (Value, Read<Value>) {
        self.golds
            .sort_by_key(|e| (e.date.is_none(), e.date.clone(), e.order, e.event.clone()));
        let mut groups = IndexMap::new();
        let mut pools = IndexMap::<&str, Vec<&str>>::new();
        let mut events = vec![];
        for e in &self.golds {
            groups.entry(e.id()).or_insert((e, 0usize)).1 += 1;
            pools.entry(&e.pool).or_default().push(e.id());
            events.push(json!({"event_id":e.event,"agent_id":e.agent,"operator_id":e.operator,"name":e.name,"date":e.date,"pool_id":e.pool}))
        }
        groups.sort_by(|_, a, _, b| b.1.cmp(&a.1));
        let grouped:Vec<_>=groups.iter().map(|(id,(e,n))|json!({"agent_id":id,"operator_id":e.operator,"name":e.name,"count":n})).collect();
        let top=pools.iter().rev().max_by_key(|(_,ids)|ids.len()).map(|(id,ids)|{
 let members:HashSet<_>=ids.iter().copied().collect();let avatars:Vec<_>=groups.keys().filter(|id|members.contains(**id)).take(4).collect();
 json!({"name":self.rows[*id].pool.view().name,"count":ids.len(),"agent_ids":avatars})});
        let rec = json!({"gold_count":events.len(),"golds":grouped,"top_gold":grouped.first().filter(|v|v["count"].as_u64()>=Some(2)),"top_pool":top,"gold_events":events,"first_gold":events.first()});
        (rec, self.pulls())
    }
    fn pulls(&self) -> Read<Value> {
        let mut rows: Vec<_> = self
            .rows
            .values()
            .filter(|x| x.pulls > 0 || x.golds + x.fours > 0)
            .collect();
        rows.sort_by(|a, b| {
            a.regular
                .cmp(&b.regular)
                .then(a.pool.view().start_date.cmp(&b.pool.view().start_date))
                .then(a.pool.pool_id.cmp(&b.pool.pool_id))
        });
        let (mut total, mut unknown, mut fours) = (0i64, 0, 0);
        let mut pools = vec![];
        for r in rows {
            let p = r.pool.view();
            total = safe(total.checked_add(safe(r.pulls)?).ok_or(Unavailable)?)?;
            unknown += r.unknown;
            fours += r.fours;
            pools.push(json!({"id":r.pool.pool_id,"name":p.name,"start":p.start_date,"end":p.end_date,"type":if r.regular{Some("permanent")}else{p.pool_type.as_deref()},"pulls":r.pulls,"unknown_span_count":r.unknown}))
        }
        Ok(
            json!({"total":total,"golds":self.golds.len(),"four_stars":fours,"unknown_span_count":unknown,"incomplete":unknown>0,"pools":pools}),
        )
    }
}
