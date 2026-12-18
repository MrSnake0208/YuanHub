use super::*;
use indexmap::IndexMap;
use std::cmp::Reverse;

#[derive(Clone, Serialize)]
struct Stone<'a> {
    name: &'a str,
    level: i64,
    breakthrough_stage: i64,
    key: String,
    quality: &'static str,
    #[serde(skip)]
    instance: &'a str,
}
#[derive(Serialize)]
struct OptionRow<'a> {
    value: i64,
    attack: i64,
    hp: i64,
    stones: Vec<&'a Stone<'a>>,
    change_count: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    assumed_fields: Vec<String>,
}
fn diverse(mut rows: Vec<OptionRow>, limit: usize) -> Value {
    rows.sort_by_key(|v| (v.change_count, v.value));
    if rows.len() > limit {
        let mut rest = rows.split_off(limit.div_ceil(2));
        while rows.len() < limit {
            let mut used = HashMap::new();
            for stone in rows.iter().flat_map(|row| &row.stones) {
                *used.entry(&stone.key).or_insert(0) += 1
            }
            let Some((i, _)) = rest
                .iter()
                .enumerate()
                .min_by_key(|(_, row)| {
                    row.stones
                        .iter()
                        .map(|s| *used.get(&s.key).unwrap_or(&0))
                        .max()
                        .unwrap_or(0)
                }) else { break };
            rows.push(rest.remove(i));
        }
        rows.sort_by_key(|v| (v.change_count, v.value));
    }
    json!(rows)
}
struct Pool<'a> {
    stones: Vec<Stone<'a>>,
    by_id: HashMap<&'a str, usize>,
    counts: Vec<usize>,
}
impl Context<'_> {
    fn pool(&self, rules: &Rules) -> Pool<'_> {
        let mut pool = Pool {
            stones: vec![],
            by_id: HashMap::new(),
            counts: vec![],
        };
        let mut inventory = IndexMap::new();
        for v in array(&self.data.state["inventory"]) {
            inventory.insert(s(&v["instance_id"]), v);
        }
        let mut items = vec![];
        for (instance, v) in inventory {
            let name = s(&v["name"]);
            let level = number(&v["level"]);
            if v["kind"] != "main"
                || v["quality"] != "orange"
                || !rules.orange.get(name).is_some_and(|r| r.kind == "main")
                || !(1..=60).contains(&level)
            {
                continue;
            }
            let Some(stage) = v["breakthrough_stage"]
                .as_i64()
                .filter(|n| ((level - 1) / 10..=(level / 10).min(5)).contains(n))
            else {
                continue;
            };
            items.push(Stone {
                name,
                level,
                breakthrough_stage: stage,
                key: format!("{name}|{level}|{stage}"),
                quality: "orange",
                instance,
            });
        }
        items.sort_by(|a, b| a.key.encode_utf16().cmp(b.key.encode_utf16()));
        for item in items {
            if let Some((last, count)) = pool.stones.last_mut().zip(pool.counts.last_mut())
                .filter(|(x, _)| x.key == item.key) {
                last.instance = item.instance;
                *count += 1;
            } else {
                pool.counts.push(1);
                pool.stones.push(item.clone())
            }
            pool.by_id.insert(item.instance, pool.stones.len() - 1);
        }
        pool
    }
    pub(super) fn search(&self, b: &Value) -> Value {
        let d = self.data;
        let reason = if d.state.is_null() {
            Some("star_state_unavailable")
        } else if !self.generation_ok {
            Some("generation_mismatch")
        } else if d.rules.is_none() {
            Some("rules_unavailable")
        } else {
            None
        };
        let pool = d.rules.as_deref().filter(|_| reason.is_none()).map(|rules| self.pool(rules));
        let targets = array(&b["targets"]);
        let mut unique = IndexMap::new();
        for t in targets {
            unique.insert(
                (s(&t["operator_id"]), s(&t["stat"]), number(&t["threshold"])),
                Value::Null,
            );
        }
        let mut remaining = 60_000i64;
        let count = unique.len();
        for (i, (&(id, stat, threshold), v)) in unique.iter_mut().enumerate() {
            let reserved = remaining - remaining / (count - i) as i64;
            *v = json!({"operator_id":id,"stat":stat,"threshold":threshold,"status":"unavailable","current_value":null,"reason":reason,"options":[]});
            let Some(pool) = &pool else { continue };
            let Some(c) = d.catalog.get(id) else {
                v["reason"] = json!("operator_unavailable");
                continue;
            };
            let original = self.slots(id);
            if original
                .iter()
                .any(|(_, i)| !self.inventory.contains_key(i))
            {
                v["reason"] = json!("instance_unavailable");
                continue;
            }
            let (main, support): (Slots, Slots) = original
                .iter()
                .copied()
                .partition(|(k, _)| k.starts_with("main"));
            remaining -= 1;
            let base = self.saved(id, &support);
            if base.status != "calculated" {
                v["reason"] = json!(base.reason.unwrap_or(
                    if base.missing_fields.iter().any(|k| k == "loadout") {
                        "loadout_unconfirmed"
                    } else {
                        "cultivation_incomplete"
                    }
                ));
                continue;
            }
            let keys: Vec<_> = main
                .iter()
                .filter_map(|(_, i)| pool.by_id.get(i).copied())
                .collect();
            let issue = if main
                .iter()
                .any(|(_, i)| self.inventory[i]["quality"] != "orange")
            {
                Some("current_main_quality_unsupported")
            } else if main
                .iter()
                .any(|(_, i)| self.inventory[i]["breakthrough_stage"].is_null())
            {
                Some("current_main_breakthrough_unknown")
            } else if keys.len() != main.len() {
                Some("current_main_unavailable")
            } else {
                None
            };
            let current = if main.is_empty() {
                base
            } else {
                remaining -= 1;
                self.saved(id, &original)
            };
            let value = |p: &Panel| if stat == "attack" { p.attack } else { p.hp };
            let pass = value(&current).is_some_and(|n| n >= threshold);
            v["current_value"] = json!(value(&current));
            if !current.assumed_fields.is_empty() {
                v["assumed_fields"] = json!(current.assumed_fields)
            }
            let mut rows = vec![];
            let mut collect = |indices: &[usize], p: &Panel, actual: bool| {
                let Some(n) = value(p).filter(|x| *x >= threshold) else {
                    return;
                };
                let (Some(attack), Some(hp)) = (p.attack, p.hp) else { return };
                let changes = if actual {
                    0
                } else {
                    indices.len().max(main.len())
                        - indices.iter().filter(|i| keys.contains(i)).count()
                };
                if !actual && pass && changes == 0 {
                    return;
                }
                rows.push(OptionRow {
                    value: n,
                    attack,
                    hp,
                    stones: indices.iter().map(|&i| &pool.stones[i]).collect(),
                    change_count: changes,
                    assumed_fields: p.assumed_fields.clone(),
                });
            };
            if pass {
                collect(if issue.is_some() { &[] } else { &keys }, &current, true)
            }
            let mut evaluate = |indices: &[usize]| {
                if remaining == reserved {
                    return None;
                }
                remaining -= 1;
                let mut slots = support.clone();
                slots.extend(
                    indices
                        .iter()
                        .enumerate()
                        .map(|(k, &i)| (SLOTS[k], pool.stones[i].instance)),
                );
                Some(self.saved(id, &slots))
            };
            let mut groups = IndexMap::new();
            for (j, x) in pool.stones.iter().enumerate() {
                groups.entry(x.name).or_insert_with(Vec::new).push(j)
            }
            let mut tiers = [vec![], vec![], vec![]];
            let mut exhausted = false;
            for (name, group) in groups {
                if !wearable(name, c) {
                    continue;
                }
                let mut singles = vec![];
                for j in group {
                    let Some(p) = evaluate(&[j]) else {
                        exhausted = true;
                        break;
                    };
                    if let Some(n) = value(&p) {
                        singles.push((j, n, p))
                    }
                }
                // Pool order already breaks ties by UTF-16 stone key.
                singles.sort_by_key(|(j, n, _)| (Reverse(*n), !keys.contains(j)));
                for (tier, (j, _, p)) in singles.into_iter().take(3).enumerate() {
                    tiers[tier].push(j);
                    collect(&[j], &p, false)
                }
                if exhausted {
                    break;
                }
            }
            let mut ranked: Vec<_> = tiers.into_iter().flatten().collect();
            ranked.sort_by_key(|j| !keys.contains(j));
            'combos: for size in 2..=3 {
                for (a, &x) in ranked.iter().enumerate() {
                    for (b, &y) in ranked[..a].iter().enumerate() {
                        let name = |i: usize| pool.stones[i].name;
                        if name(x) == name(y) {
                            continue;
                        }
                        if size == 2 {
                            let Some(p) = evaluate(&[x, y]) else {
                                exhausted = true;
                                break 'combos;
                            };
                            collect(&[x, y], &p, false);
                        } else {
                            for &z in &ranked[..b] {
                                if name(x) == name(z) || name(y) == name(z) {
                                    continue;
                                }
                                let Some(p) = evaluate(&[x, y, z]) else {
                                    exhausted = true;
                                    break 'combos;
                                };
                                collect(&[x, y, z], &p, false)
                            }
                        }
                    }
                }
            }
            v["status"] = json!(if pass {
                "current_pass"
            } else if rows.is_empty() {
                "not_found"
            } else {
                "options"
            });
            v["reason"] = json!(if exhausted {
                Some("search_budget_exhausted")
            } else {
                issue.or(rows.is_empty().then_some("no_matching_option"))
            });
            v["options"] = diverse(
                rows,
                b["max_options_per_target"].as_u64().unwrap_or(8) as usize,
            );
        }
        let results: Vec<_> = targets
            .iter()
            .map(|t| &unique[&(s(&t["operator_id"]), s(&t["stat"]), number(&t["threshold"]))])
            .collect();
        let stones: Vec<_> = pool
            .iter()
            .flat_map(|p| p.stones.iter().zip(&p.counts))
            .map(|(x, count)| {
                let mut v = json!(x);
                v["count"] = json!(count);
                v
            })
            .collect();
        let rev = |x: &Value| x["revision"].as_i64().unwrap_or(i64::from(!x.is_null()));
        json!({"rule_version":d.rules.as_ref().map(|r|&r.version),"star_state_generation":number(&d.state["generation"]),"star_state_revision":rev(&d.state),
            "star_loadout_generation":number(&d.equipped["generation"]),"star_loadout_revision":rev(&d.equipped),"support_search_skipped":d.rules.as_ref().is_some_and(|r|r.support),"stone_pool":stones,"results":results})
    }
}
