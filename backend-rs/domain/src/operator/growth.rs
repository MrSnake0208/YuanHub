use super::*;
use crate::inventory::{MAX, Stock, Time};
use indexmap::IndexMap;
pub mod cost;
pub mod reset;
pub mod upgrade;
pub type Amounts = IndexMap<String, i64>;
pub(super) fn max_elite(level: i64) -> i64 {
    [
        1, 10, 15, 30, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100,
    ]
    .partition_point(|n| *n <= level) as i64
}
pub fn target_keys(body: &Value, heart: bool, delete: bool) -> Result<()> {
    let allowed = if heart {
        "target_stage awakening expected_revision"
    } else {
        "level elite star_level huaji heart_paper targets expected_revision"
    };
    for k in body
        .as_object()
        .ok_or_else(|| invalid("Invalid request"))?
        .keys()
    {
        if !allowed.split_whitespace().any(|a| a == k) {
            return Err(invalid(format!("Unknown field: {k}")));
        }
    }
    if delete && body["expected_revision"].as_i64().is_some_and(|n| n < 0) {
        return Err(if heart {
            invalid("expected_revision must be a non-negative integer")
        } else {
            err(
                422,
                "invalid_growth_target",
                "expected_revision must be non-negative",
            )
        });
    }
    Ok(())
}
pub fn target_update(old: &Value, body: &Value, c: &Value, heart: bool) -> Result<Option<Value>> {
    if !heart {
        if body.get("targets").is_some() {
            return Err(err(
                422,
                "invalid_growth_target",
                "targets must be null when present",
            ));
        }
        if only(body, "expected_revision") {
            return Err(err(
                422,
                "invalid_growth_target",
                "target update has no fields",
            ));
        }
        return exchange::subjective::target(old, body, c);
    }
    let fail = |msg: &str| err(422, "invalid_heart_target", msg);
    let stage = body["target_stage"]
        .as_i64()
        .filter(|n| (1..=25).contains(n))
        .ok_or_else(|| fail("target_stage must be an integer in 1..25"))?;
    let awake = body["awakening"]
        .as_bool()
        .ok_or_else(|| fail("awakening must be a boolean"))?;
    if awake && stage != 25 {
        return Err(fail("awakening target requires target_stage 25"));
    }
    if old["target_stage"] == stage && old["awakening"].as_bool().unwrap_or(false) == awake {
        return Ok(None);
    }
    Ok(Some(
        json!({"target_stage":stage,"awakening":awake,"revision":profile::revision(old)?.checked_add(1).ok_or_else(storage)?,"updated_at":timestamp()}),
    ))
}
pub fn target_view(v: &Value, heart: bool) -> Value {
    if heart {
        return json!({"operator_id":v["operator_id"],"target_stage":v["target_stage"],"awakening":v["awakening"].as_bool().unwrap_or(false),"revision":v["revision"],"updated_at":v["updated_at"]});
    }
    json!({"operator_id":v["operator_id"],"level":v["target_level"],"elite":v["target_elite"],"star_level":v["target_star_level"],"heart_paper":v["target_heart_paper"],"revision":v["revision"],"updated_at":v["updated_at"],"huaji":huaji(&v["target_huaji"])})
}
pub fn huaji(v: &Value) -> Value {
    if v.is_null() {
        Value::Null
    } else {
        fields(v, "owned stage awakened")
    }
}
pub fn reset_invalid(message: &str) -> Error {
    err(422, "invalid_reset", message)
}
pub fn bad_reset() -> Error {
    reset_invalid("重置参数无效，请核对后重试")
}
pub fn validate_reset(b: &Value, action: &str) -> Result<()> {
    let keys = match action {
        "preview" => "account_id game operator_id refunds level_breakthrough_stage",
        "execute" => "account_id game preview_token confirmed_game_preview",
        "undo" => "account_id game preview_token",
        _ => "account_id game",
    };
    if !only(b, keys) {
        return Err(bad_reset());
    }
    for k in keys.split_whitespace() {
        let ok = match k {
            "confirmed_game_preview" => b[k].is_boolean(),
            "refunds" => b.get(k).is_none_or(|v| {
                v.as_object()
                    .is_some_and(|m| m.len() <= 40 && m.values().all(Value::is_i64))
            }),
            "level_breakthrough_stage" => {
                b[k].is_null() || b[k].as_i64().is_some_and(|n| i32::try_from(n).is_ok())
            }
            _ => (1..=128).contains(&len(s(&b[k]))),
        };
        if !ok {
            return Err(bad_reset());
        }
    }
    Ok(())
}
pub fn bind_upgrade(b: &mut Value, execute: bool, undo: bool) -> Result<()> {
    let fail = || invalid("Invalid request");
    if !b["account_id"].is_string() {
        return Err(fail());
    }
    if undo {
        return Ok(());
    }
    for k in ["game", "operator_id", "dimension"] {
        if !b[k].is_string() {
            return Err(fail());
        }
    }
    if execute && (!b["preview_token"].is_string() || !b["expected_inventory_revision"].is_i64()) {
        return Err(fail());
    }
    if !b["target"]
        .as_i64()
        .is_some_and(|x| i32::try_from(x).is_ok())
        || !b["expected_operator_revision"].is_i64()
    {
        return Err(fail());
    }
    if b.get("skip_breakthrough_materials").is_none() {
        b["skip_breakthrough_materials"] = json!(false)
    }
    if !b["skip_breakthrough_materials"].is_boolean() {
        return Err(fail());
    }
    Ok(())
}
pub fn advance(e: &mut Value, now: Time) -> Result<()> {
    let rev = e
        .get("revision")
        .map_or(Some(0), Value::as_i64)
        .filter(|x| *x >= 0)
        .and_then(|n| n.checked_add(1))
        .ok_or_else(storage)?;
    e["revision"] = json!(rev);
    e["updated_at"] = json!(now);
    if !e["combat_stats"]["observed_attack"].is_null()
        || !e["combat_stats"]["observed_hp"].is_null()
    {
        e["combat_stats"]["observed_status"] = json!("stale");
    }
    Ok(())
}
pub fn count(stock: &Stock, id: &str) -> i64 {
    stock.entries.get(id).map_or(0, |x| x.count)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn targets_merge_and_retry() {
        let old = json!({"revision":4,"target_elite":7,"target_huaji":{"owned":true,"stage":7}});
        let next = target_update(&old, &json!({"level":60}), &json!({}), false)
            .unwrap()
            .unwrap();
        assert_eq!(next["target_elite"], 7);
        assert!(
            target_update(&next, &json!({"level":60}), &json!({}), false)
                .unwrap()
                .is_none()
        );
        assert!(
            target_update(
                &old,
                &json!({"target_stage":19,"awakening":true}),
                &json!({}),
                true
            )
            .is_err()
        );
        assert!(
            target_update(
                &old,
                &json!({"star_level":6}),
                &json!({"sp_of":"base"}),
                false
            )
            .is_err()
        );
    }
    #[test]
    fn strict_reset() {
        let mut b = json!({"account_id":"a","game":"如鸢","operator_id":"o","refunds":{"x":1}});
        assert!(validate_reset(&b, "preview").is_ok());
        b["refunds"]["x"] = json!(1.0);
        assert!(validate_reset(&b, "preview").is_err());
        b["refunds"] = Value::Null;
        assert!(validate_reset(&b, "preview").is_err());
    }
}
