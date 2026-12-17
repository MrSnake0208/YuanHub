use super::*;
pub fn apply(b: &Value, old: &Value) -> Result<(Value, Vec<String>)> {
    if !only(b, "expected_generation expected_revision ops") {
        return Err(invalid("Expected a JSON object"));
    }
    let ops = b["ops"]
        .as_array()
        .filter(|a| (1..=100).contains(&a.len()))
        .ok_or_else(|| invalid("ops must contain 1 to 100 operations"))?;
    let mut next = snapshot(old);
    let mut entries: BTreeMap<String, Value> = array(&next["inventory"])
        .iter()
        .map(|e| (s(&e["instance_id"]).to_owned(), e.clone()))
        .collect();
    let mut plan: BTreeMap<String, Value> = array(&next["plan_targets"])
        .iter()
        .map(|t| (s(&t["instance_id"]).to_owned(), t.clone()))
        .collect();
    let mut added = vec![];
    for op in ops {
        let action = s(&op["op"]);
        let keys = match action {
            "add" => "op kind name quality level breakthrough_stage",
            "update" => "op kind name quality level breakthrough_stage instance_id",
            "remove" => "op instance_id",
            _ => return Err(invalid("op must be add, update or remove")),
        };
        let fields = op
            .as_object()
            .ok_or_else(|| invalid("Expected a JSON object"))?;
        if let Some(k) = fields
            .keys()
            .find(|k| !keys.split_whitespace().any(|key| key == *k))
        {
            return Err(invalid(&format!("Unknown field: {k}")));
        }
        let id = if action == "add" {
            uuid::Uuid::new_v4().to_string()
        } else {
            op["instance_id"]
                .as_str()
                .ok_or_else(|| invalid("instance_id must be valid text"))?
                .to_owned()
        };
        let missing = || invalid(&format!("instance_id not found in current inventory: {id}"));
        if action == "remove" {
            entries.remove(&id).ok_or_else(missing)?;
            plan.remove(&id);
            continue;
        }
        let prior = if action == "update" {
            if fields.len() == 2 {
                return Err(invalid("update must include at least one star field"));
            }
            Some(entries.get(&id).ok_or_else(missing)?)
        } else {
            None
        };
        let mut row = prior.cloned().unwrap_or_else(|| json!({"instance_id":id}));
        for (k, v) in fields {
            if k != "op" {
                row[k] = v.clone()
            }
        }
        let entry = normalize_entry(&row, prior)?;
        if let Some(old) = prior {
            unchanged(old, &entry)?;
            if let Some(t) = plan.get_mut(&id) {
                let level = number(t, "target_level")?.min(maximum(s(&entry["quality"])));
                if level <= number(&entry, "level")? {
                    plan.remove(&id);
                } else {
                    t["target_level"] = json!(level)
                }
            }
        } else {
            if entries.contains_key(&id) {
                return Err(invalid("instance_id must be unique"));
            }
            added.push(id.clone());
        }
        entries.insert(id, entry);
        if entries.len() > 1000 {
            return Err(invalid("inventory exceeds 1000 entries"));
        }
    }
    next["inventory"] = Value::Array(entries.into_values().collect());
    next["plan_targets"] = Value::Array(plan.into_values().collect());
    Ok((next, added))
}
