use super::*;
use crate::catalogs::instant;

#[derive(Default)]
pub struct Directory {
    pub rows: HashMap<String, Value>,
    pub groups: HashMap<String, Vec<String>>,
}
fn advance(e: &mut Value, now: &Value) -> Result<()> {
    e["revision"] = json!(
        e["revision"]
            .as_i64()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or_else(storage)?
    );
    e["updated_at"] = now.clone();
    Ok(())
}
fn inherited(entries: &Value, members: &[String], source: &Value) -> Value {
    members
        .iter()
        .map(|id| &entries[id])
        .filter(|x| x["level"] == source["level"])
        .map(stage)
        .find(|v| !v.is_null())
        .unwrap_or_default()
}
pub(in crate::operator) fn sync(
    entries: &mut Value,
    id: &str,
    members: &[String],
    now: &Value,
    inherit: bool,
) -> Result<()> {
    let mut src = entries[id].clone();
    if inherit && src["level_breakthrough_stage"].is_null() {
        let shared = inherited(entries, members, &src);
        if !shared.is_null() {
            src["level_breakthrough_stage"] = shared;
            advance(&mut src, now)?;
            stale(&mut src)
        }
    }
    src["level_breakthrough_stage"] = stage(&src);
    entries[id] = src.clone();
    for key in members.iter().filter(|m| *m != id) {
        let other = &mut entries[key];
        if !other.is_null()
            && other["level"] == src["level"]
            && other["elite"] == src["elite"]
            && stage(other) == stage(&src)
        {
            continue;
        }
        if other.is_null() {
            *other = empty()
        }
        for k in ["level", "elite", "level_breakthrough_stage"] {
            other[k] = src[k].clone()
        }
        advance(other, now)?;
        stale(other)
    }
    Ok(())
}
impl Directory {
    pub fn forms(&self, entries: &mut Value, ids: &[String], now: &Value) -> Result<()> {
        let mut seen = HashSet::new();
        for id in ids {
            if entries.get(id).is_none() {
                continue;
            }
            let members = self.groups.get(id).ok_or_else(storage)?;
            if seen.insert(members.first().ok_or_else(storage)?) {
                sync(entries, id, members, now, true)?
            }
        }
        Ok(())
    }
    pub fn snapshot(&self, state: &mut Value, r: &Value, now: &Value) -> Result<&'static str> {
        let at = instant(&r["effective_at"])?;
        let full = r["snapshot_scope"] == "full";
        let later = |v: &Value| -> Result<bool> { Ok(!v.is_null() && instant(v)? > at) };
        let old = &state["entries"];
        let requests = array(&r["entries"]);
        if full && later(&state["full_baseline_at"])? {
            return Ok("superseded");
        }
        if !full {
            let mut superseded = true;
            for x in requests {
                superseded &= later(&old[s(&x["id"])]["listed_baseline_at"])?;
            }
            if superseded {
                return Ok("superseded");
            }
        }
        let mut next = if full || old.is_null() {
            json!({})
        } else {
            old.clone()
        };
        let mut ids = vec![];
        for x in requests {
            let id = x["id"].as_str().ok_or_else(storage)?;
            ids.push(id.to_owned());
            next[id] = merge(
                &old[id],
                x,
                self.rows.get(id).ok_or_else(storage)?,
                if full { Value::Null } else { json!(at) },
                now,
            )?;
        }
        if full {
            if let Some(m) = old.as_object() {
                for (key, x) in m {
                    if later(&x["listed_baseline_at"])? {
                        next[key] = x.clone()
                    }
                }
            }
            state["full_baseline_at"] = json!(at);
        }
        self.forms(&mut next, &ids, now)?;
        state["entries"] = next;
        state["updated_at"] = now.clone();
        Ok("applied")
    }
    pub fn correction(&self, state: &mut Value, r: &Value) -> Result<()> {
        let id = r["operator_id"].as_str().ok_or_else(storage)?;
        let now = &r["created_at"];
        let c = self.rows.get(id).ok_or_else(storage)?;
        if r["reason"] == "catalog_removed" {
            if state["entries"].is_null() {
                state["entries"] = json!({})
            }
            state["entries"]
                .as_object_mut()
                .ok_or_else(storage)?
                .shift_remove(id);
            state["updated_at"] = now.clone();
            return Ok(());
        }
        if c.is_null() {
            return Ok(());
        }
        let entries = &mut state["entries"];
        let members = self.groups.get(id).ok_or_else(storage)?;
        let mut old = if entries[id].is_null() {
            let mut e = empty();
            if let Some(shared) = members.iter().find_map(|k| entries.get(k)) {
                for k in ["level", "elite", "level_breakthrough_stage"] {
                    e[k] = shared[k].clone()
                }
            }
            e
        } else {
            normalize(&entries[id], &Value::Null)
        };
        let mut e = old.clone();
        e["level_breakthrough_stage"] = stage(&old);
        if e["level_breakthrough_stage"].is_null() {
            e["level_breakthrough_stage"] = inherited(entries, members, &old)
        }
        let keys = r["fields"].as_array().ok_or_else(storage)?;
        let has = |k: &str| keys.iter().any(|x| x == k);
        if has("level") && old["level"] != r["level"] {
            e["level"] = r["level"].clone();
            e["level_breakthrough_stage"] = stage(&fields(&e, "level"))
        }
        for k in ["level_breakthrough_stage", "elite", "combat_stats"] {
            if has(k) {
                e[k] = r[k].clone()
            }
        }
        old["huaji"] = display_facts(&old, c);
        if has("star_level") || has("huaji") {
            if !r["star_level"].is_null() {
                e["star_level"] = r["star_level"].clone()
            }
            e["huaji"] = if r["huaji"].is_null() {
                legacy(
                    e["star_level"].as_i64().ok_or_else(storage)?,
                    c,
                    &old["huaji"],
                )?
            } else {
                r["huaji"].clone()
            };
            e["huaji_legacy"] = r["huaji_legacy"].clone()
        }
        for k in ["disc_loadouts", "star_stones"] {
            if has(k) {
                e[k] = json!(array(&r[k]))
            }
        }
        if has("disc_loadouts") {
            e["discs"] = json!(array(&e["disc_loadouts"][0]["discs"]))
        }
        if !has("combat_stats") && differs(&old, &e) {
            stale(&mut e)
        }
        advance(&mut e, now)?;
        entries[id] = normalize(&e, &Value::Null);
        sync(entries, id, members, now, false)?;
        state["updated_at"] = now.clone();
        Ok(())
    }
}
fn differs(a: &Value, b: &Value) -> bool {
    let fact = |x: &Value| {
        if x["huaji"].is_null() {
            x["star_level"].clone()
        } else {
            fields(&x["huaji"], "owned stage awakened")
        }
    };
    a["level"] != b["level"]
        || a["elite"] != b["elite"]
        || stage(a) != stage(b)
        || fact(a) != fact(b)
        || equipment::stones_changed(a, b)
}
fn merge(old: &Value, x: &Value, c: &Value, listed: Value, now: &Value) -> Result<Value> {
    let mut before = normalize(old, &Value::Null);
    if !c.is_null() {
        before["huaji"] = display_facts(&before, c)
    }
    let mut e = fields(x, "elite star_level level discs star_stones");
    e["listed_baseline_at"] = listed;
    e["level_breakthrough_stage"] = if before["level"] == e["level"] {
        stage(&before)
    } else {
        stage(&e)
    };
    e["combat_stats"] = before["combat_stats"].clone();
    if !c.is_null() {
        e["huaji"] = legacy(
            x["star_level"].as_i64().ok_or_else(storage)?,
            c,
            &before["huaji"],
        )?
    }
    e["huaji_legacy"] = if !before["huaji_legacy"].is_null() {
        before["huaji_legacy"].clone()
    } else if old.is_null() {
        json!({"raw":x["star_level"],"source":"v2_import"})
    } else {
        json!({"raw":old["star_level"],"source":"legacy_current"})
    };
    e["disc_loadouts"] = before["disc_loadouts"].clone();
    if !array(&e["disc_loadouts"]).is_empty() {
        e["disc_loadouts"][0]["discs"] = x["discs"].clone()
    }
    let mut next = normalize(&e, &Value::Null);
    let changed = differs(&before, &next);
    if !old.is_null()
        && !changed
        && before["disc_loadouts"] == next["disc_loadouts"]
        && before["star_stones"] == next["star_stones"]
    {
        for k in ["star_level", "revision", "updated_at"] {
            next[k] = before[k].clone()
        }
    } else {
        next["revision"] = if old.is_null() {
            json!(-1)
        } else {
            before["revision"].clone()
        };
        advance(&mut next, now)?;
        if !old.is_null() && changed {
            stale(&mut next)
        }
    }
    Ok(next)
}
pub fn replay_key(v: &Value) -> Result<(chrono::DateTime<chrono::Utc>, Vec<u16>)> {
    let (at, key) = if let Some(id) = v["record_id"].as_str() {
        ("received_at", format!("record:{id}"))
    } else {
        (
            "created_at",
            format!("correction:{}", v["id"].as_str().ok_or_else(storage)?),
        )
    };
    Ok((instant(&v[at])?, key.encode_utf16().collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_received_order_and_full_preserves_newer_listed() {
        let now = json!("2026-01-01T00:00:00Z");
        assert!(replay_key(&json!({"created_at":now,"id":"z"})).unwrap()<replay_key(&json!({"received_at":now,"record_id":"a","effective_at":"2025-01-01T00:00:00Z"})).unwrap());
        let mut state = json!({"entries":{"a":{"level":7,"listed_baseline_at":"2026-01-02T00:00:00Z"},"b":{"level":2}}});
        let dir = Directory::default();
        let r = json!({"effective_at":now,"snapshot_scope":"full","entries":[]});
        assert_eq!(dir.snapshot(&mut state, &r, &now).unwrap(), "applied");
        assert_eq!(state["entries"]["a"]["level"], 7);
        assert!(state["entries"].get("b").is_none());
    }
}
