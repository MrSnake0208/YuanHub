use super::*;
fn names(row: &Value, k: &str) -> Vec<String> {
    let mut v: Vec<_> = array(&row[k])
        .iter()
        .map(|d| s(&d["ot_name"]).to_owned())
        .collect();
    v.sort();
    v
}
pub fn discs(row: &Value, k: &str) -> Value {
    Value::Array(
        array(&row[k])
            .iter()
            .map(|d| fields(d, "ot_name"))
            .collect(),
    )
}
pub fn align(patch: &mut Value, existing: &[Value]) -> Result<Option<&'static str>> {
    let Some(incoming) = patch["disc_loadouts"].as_array() else {
        return Ok(None);
    };
    if existing
        .iter()
        .all(|x| x["status"] == "unmarked" && array(&x["target_discs"]).is_empty())
        || (!incoming.is_empty()
            && incoming
                .iter()
                .all(|i| i.get("status").is_some() && i.get("target_discs").is_some()))
    {
        return Ok(None);
    }
    let mut ids = HashSet::new();
    for x in incoming {
        let id = s(&x["id"]).trim();
        if !(1..=64).contains(&len(id)) || !ids.insert(id) {
            return Err(err(
                422,
                "invalid_disc_loadout",
                "loadout id must be unique with length 1..64",
            ));
        }
    }
    let keys = |v: &[Value]| v.iter().map(|x| names(x, "discs")).collect::<Vec<_>>();
    let old = keys(existing);
    let new = keys(incoming);
    let duplicate = |v: &[Vec<String>]| v.iter().collect::<HashSet<_>>().len() != v.len();
    if !new.is_empty()
        && (duplicate(&old) || duplicate(&new))
        && existing.windows(2).any(|w| {
            w[0]["status"] != w[1]["status"]
                || names(&w[0], "target_discs") != names(&w[1], "target_discs")
        })
    {
        return Ok(Some(
            "命盘词条重复且旧标记或目标不同，无法确定归属；本次未覆盖命盘，请对照游戏复核。",
        ));
    }
    let mut left: Vec<_> = (0..new.len()).collect();
    let mut paired = vec![None; old.len()];
    for pass in 0..3 {
        if pass == 1 && !left.is_empty() && new.len() < old.len() {
            return Ok(Some(
                "只采集到部分命盘且词条无法匹配旧标记或目标；本次未覆盖命盘，请对照游戏复核。",
            ));
        }
        for (i, p) in paired.iter_mut().enumerate() {
            if p.is_some() {
                continue;
            }
            if let Some(pos) = left.iter().position(|&j| match pass {
                0 => new[j] == old[i],
                1 => s(&incoming[j]["id"]).trim() == s(&existing[i]["id"]),
                _ => true,
            }) {
                *p = Some(left.remove(pos))
            }
        }
    }
    let mut out = vec![];
    let mut used = HashSet::new();
    for (i, row) in existing.iter().enumerate() {
        let mut x = paired[i]
            .map(|j| incoming[j].clone())
            .unwrap_or_else(|| json!({"name":row["name"],"discs":discs(row,"discs")}));
        x["id"] = row["id"].clone();
        used.insert(s(&x["id"]).to_owned());
        if x.get("status").is_none() {
            x["status"] =
                if paired[i].is_some_and(|j| new[j] != old[i]) && row["status"] == "perfect" {
                    json!("unmarked")
                } else {
                    row["status"].clone()
                }
        }
        if x.get("target_discs").is_none() {
            x["target_discs"] = discs(row, "target_discs")
        }
        out.push(x)
    }
    for i in left {
        let mut x = incoming[i].clone();
        if used.contains(s(&x["id"]).trim()) {
            x["id"] = json!(
                ["disc_1", "disc_2"]
                    .into_iter()
                    .find(|k| !used.contains(*k))
                    .ok_or_else(storage)?
            )
        }
        used.insert(s(&x["id"]).trim().to_owned());
        if x.get("status").is_none() {
            x["status"] = json!("unmarked")
        }
        if x.get("target_discs").is_none() {
            x["target_discs"] = json!([])
        }
        out.push(x)
    }
    patch["disc_loadouts"] = Value::Array(out);
    Ok(None)
}
/// For the star rebuild port. Only submitted slots with an omitted stage may inherit.
/// An explicit null consumes a possible match and remains unknown.
pub fn inherit_breakthroughs(
    previous: &[Value],
    normalized: &mut [Value],
    submitted: &[Value],
    worn: &HashMap<String, i64>,
) -> Result<()> {
    fn key(x: &Value) -> Result<(String, String, String, i64)> {
        let text = |k: &str| x[k].as_str().map(str::to_owned).ok_or_else(storage);
        Ok((
            text("kind")?,
            text("name")?.trim().into(),
            text("quality")?,
            x["level"].as_i64().ok_or_else(storage)?,
        ))
    }
    let mut old = HashMap::new();
    for x in previous {
        old.entry(key(x)?).or_insert_with(Vec::new).push(x)
    }
    let mut ids = HashMap::new();
    for (i, v) in normalized.iter().enumerate() {
        if ids.insert(s(&v["instance_id"]).to_owned(), i).is_some() {
            return Err(storage());
        }
    }
    let mut groups = HashMap::new();
    let mut omitted = HashSet::new();
    for v in submitted {
        let i = ids.remove(s(&v["instance_id"])).ok_or_else(storage)?;
        if v.get("breakthrough_stage").is_none() {
            omitted.insert(i);
        }
        groups
            .entry(key(&normalized[i])?)
            .or_insert_with(Vec::new)
            .push(i);
    }
    for (group, indices) in groups {
        let Some(prior) = old.get(&group) else {
            continue;
        };
        let max = match group.2.as_str() {
            "white" => 30,
            "green" => 40,
            "blue" => 50,
            "purple" | "orange" => 60,
            _ => return Err(storage()),
        };
        let level = group.3;
        if level % 10 != 0 || level <= 0 || level >= max {
            continue;
        }
        let stages = [level / 10 - 1, level / 10];
        let removed = prior.len().saturating_sub(indices.len());
        let mut available = stages.map(|n| {
            let accounted = indices
                .iter()
                .filter(|&&i| {
                    !omitted.contains(&i)
                        && (normalized[i]["breakthrough_stage"].is_null()
                            || normalized[i]["breakthrough_stage"] == n)
                })
                .count();
            prior
                .iter()
                .filter(|v| v["breakthrough_stage"] == n)
                .count()
                .saturating_sub(removed + accounted)
        });
        let mut candidates: Vec<_> = indices
            .into_iter()
            .filter(|i| omitted.contains(i))
            .collect();
        for &i in &candidates {
            if let Some(stage) = worn.get(s(&normalized[i]["instance_id"]))
                && let Some(k) = stages.iter().position(|x| x == stage)
                && available[k] > 0
            {
                normalized[i]["breakthrough_stage"] = json!(stage);
                available[k] -= 1;
                omitted.remove(&i);
            }
        }
        candidates.sort_by_key(|&i| worn.contains_key(s(&normalized[i]["instance_id"])));
        for i in candidates {
            if !omitted.contains(&i) {
                continue;
            }
            let Some(k) = available.iter().position(|n| *n > 0) else {
                break;
            };
            normalized[i]["breakthrough_stage"] = json!(stages[k]);
            available[k] -= 1;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_guaranteed_counts_and_worn_priority() {
        let stone = |id: &str, n: i32| json!({"instance_id":id,"kind":"main","name":"X","quality":"purple","level":10,"breakthrough_stage":n});
        let old = [stone("a", 1), stone("b", 1), stone("c", 0)];
        let mut next = [stone("n", 0), stone("m", 0)];
        for x in &mut next {
            x["breakthrough_stage"] = Value::Null
        }
        let input = [json!({"instance_id":"n"}), json!({"instance_id":"m"})];
        inherit_breakthroughs(&old, &mut next, &input, &HashMap::from([("m".into(), 1)])).unwrap();
        assert!(next[0]["breakthrough_stage"].is_null());
        assert_eq!(next[1]["breakthrough_stage"], 1);
        let mut explicit = next.clone();
        explicit[1]["breakthrough_stage"] = Value::Null;
        inherit_breakthroughs(
            &old,
            &mut explicit,
            &[
                input[0].clone(),
                json!({"instance_id":"m","breakthrough_stage":null}),
            ],
            &HashMap::new(),
        )
        .unwrap();
        assert!(explicit.iter().all(|x| x["breakthrough_stage"].is_null()));
    }
}
