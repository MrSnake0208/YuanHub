use super::*;
use std::collections::BTreeMap;
#[derive(Default)]
pub struct Subject {
    pub annotation: Value,
    pub target: Value,
    pub favorite: bool,
}
pub type Subjects = BTreeMap<String, Subject>;
impl Subject {
    pub fn state(&self, version: Option<i64>) -> Value {
        let annotation = profile::annotation(&self.annotation);
        let mut targets = Value::Null;
        if !self.target.is_null() {
            targets = json!({});
            for k in ["level", "elite", "star_level", "heart_paper", "huaji"] {
                let x = &self.target[format!("target_{k}")];
                if x.is_null()
                    || version.is_some_and(|v| {
                        k == "huaji" && v < 4
                            || k == "star_level" && v >= 4 && !self.target["target_huaji"].is_null()
                    })
                {
                    continue;
                }
                targets[k] = if k == "huaji" {
                    fields(x, "owned stage awakened")
                } else {
                    x.clone()
                };
            }
        }
        json!({"growth_state":annotation["growth_state"],"favorite":self.favorite,"note":annotation["note"],"targets":targets})
    }
    pub fn preview(
        &self,
        account: &str,
        id: &str,
        r: &Value,
        entry: Option<&Value>,
    ) -> Result<Value> {
        let mut out = item(account, id, r);
        let before = self.state(None);
        let mut after = if entry.is_some() {
            before.clone()
        } else {
            Self::default().state(None)
        };
        for k in ["growth_state", "favorite", "note", "targets"] {
            if let Some(v) = entry.and_then(|x| x.get(k)) {
                after[k] = if k == "growth_state" && v == "discarded" {
                    if r["snapshot_scope"] == "full" {
                        json!("active")
                    } else {
                        before[k].clone()
                    }
                } else {
                    v.clone()
                };
            }
            change(&mut out, k, &before[k], &after[k]);
        }
        let changed = out["changes"] != json!({});
        if changed {
            out["status"] = json!("accepted")
        }
        let rev = profile::revision(&self.annotation)?.max(profile::revision(&self.target)?);
        out["target_revision"] = if entry.is_none() {
            json!(0)
        } else {
            json!(rev.checked_add(i64::from(changed)).ok_or_else(storage)?)
        };
        Ok(out)
    }
}
pub fn target(old: &Value, node: &Value, c: &Value) -> Result<Option<Value>> {
    if node.get("star_level").is_some() && node.get("huaji").is_some() {
        return Err(err(
            422,
            "invalid_growth_target",
            "Use one target huaji representation",
        ));
    }
    let mut before = fields(
        old,
        "target_level target_elite target_star_level target_heart_paper target_huaji",
    );
    if !before["target_huaji"].is_null() {
        before["target_huaji"] = fields(&before["target_huaji"], "owned stage awakened");
    }
    let mut next = before.clone();
    for (key, max) in [
        ("level", 100),
        ("elite", 17),
        ("star_level", if c["sp_of"].is_null() { 31 } else { 5 }),
        ("heart_paper", 1_000_000),
    ] {
        if let Some(v) = node.get(key) {
            let n = v
                .as_i64()
                .filter(|n| (0..=max).contains(n))
                .ok_or_else(|| {
                    err(
                        422,
                        "invalid_growth_target",
                        format!("{key} must be an integer in 0..{max}"),
                    )
                })?;
            next[format!("target_{key}")] = v.clone();
            if key == "star_level" {
                if maximum(c) == 19 && n > 19 {
                    return Err(err(
                        422,
                        "invalid_growth_target",
                        "Hidden rarity legacy target requires review",
                    ));
                }
                next["target_huaji"] = current::legacy(n, c, &before["target_huaji"])?;
            }
        }
    }
    if let Some(h) = node.get("huaji") {
        let prior = if before["target_huaji"].is_null() {
            json!({"owned":true,"stage":null,"awakened":null})
        } else {
            fields(&before["target_huaji"], "owned stage awakened")
        };
        next["target_huaji"] = current::patch_facts(h, c, &prior)?;
    }
    if !old.is_null() && next == before {
        return Ok(None);
    }
    next["revision"] = json!(profile::revision(old)?.checked_add(1).ok_or_else(storage)?);
    next["updated_at"] = timestamp();
    Ok(Some(next))
}
