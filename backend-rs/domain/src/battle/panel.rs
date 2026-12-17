use crate::operator::{Error, err};
use serde_json::Value;

pub fn unavailable() -> Error {
    err(503, "battle_rules_unavailable", "当前环境尚未配置入战计算")
}
fn integer(v: &Value) -> bool {
    v.is_i64() || v.is_u64()
}
fn int(v: &Value) -> Option<i32> {
    i32::try_from(v.as_i64()?).ok()
}
// Jackson asInt narrows without a range check for these three draft fields.
fn narrowed(v: &Value) -> Option<i32> {
    v.as_i64()
        .map(|n| n as i32)
        .or_else(|| v.as_u64().map(|n| n as i32))
}
fn attrs(v: &Value, valid: impl Fn(&Value) -> bool) -> bool {
    v.as_object()
        .is_some_and(|m| m.len() <= 4 && m.values().all(valid))
}
fn list(v: &Value, max: usize, valid: impl Fn(&Value) -> bool) -> bool {
    v.as_array()
        .is_some_and(|a| a.len() <= max && a.iter().all(valid))
}
pub fn preview_error(body: &Value) -> Error {
    let invalid = |msg: &str| err(422, "invalid_battle_panel", msg);
    let Some(members) = body["members"]
        .as_array()
        .filter(|a| (1..=5).contains(&a.len()))
    else {
        return invalid("请选择一至五名密探");
    };
    for m in members {
        if int(&m["id"]).is_none() {
            return invalid("密探输入格式无效");
        }
        if m.get("discs").is_some_and(|v| !list(v, 3, integer))
            || m.get("stones")
                .is_some_and(|v| !list(v, 6, Value::is_object))
        {
            return invalid("命盘或星石输入格式无效");
        }
        for k in ["oddities", "base_override"] {
            if let Some(v) = m.get(k)
                && !(k == "base_override" && v.is_null())
                && !attrs(v, |n| int(n).is_some())
            {
                return invalid("奇闻或战斗基础格式无效");
            }
        }
    }
    unavailable()
}

fn text(v: &Value, max: usize) -> bool {
    v.as_str().is_some_and(|s| s.encode_utf16().count() <= max)
}
fn scalar(v: &Value) -> bool {
    v.is_null() || v.is_number() || text(v, 32)
}
fn scalars(v: &Value, fields: &[&str]) -> bool {
    fields.iter().all(|k| v.get(k).is_some_and(scalar))
}
fn member(id: &str, m: &Value) -> bool {
    let Some(n) = int(&m["id"]) else { return false };
    let Some(discs) = m["discs"].as_array() else {
        return false;
    };
    n > 0
        && n.to_string() == id
        && scalars(
            m,
            &[
                "level",
                "breakthrough",
                "potential",
                "star",
                "energy_cap",
                "entry_energy",
            ],
        )
        && m.get("awakened")
            .is_some_and(|v| v.is_boolean() || v.is_null())
        && discs.len() <= 3
        && discs
            .iter()
            .enumerate()
            .all(|(i, d)| integer(d) && !discs[..i].contains(d))
        && list(&m["stones"], 6, |s| {
            scalars(s, &["id", "level", "breakthrough"])
        })
        && attrs(&m["oddities"], scalar)
        && m.get("base_override")
            .is_some_and(|v| v.is_null() || attrs(v, scalar))
}
fn imported(v: &Value) -> bool {
    v["training"].is_boolean()
        && v.get("discIndex")
            .is_some_and(|d| d.is_null() || matches!(narrowed(d), Some(0..=1)))
        && ["missing", "notes"]
            .iter()
            .all(|k| list(&v[*k], 20, |s| text(s, 500)))
}
pub(super) fn valid(node: &Value) -> bool {
    let w = &node["workspace"];
    let (Some(slots), Some(members), Some(imports)) = (
        w["slots"].as_array(),
        w["drafts"].as_object(),
        w["imported"].as_object(),
    ) else {
        return false;
    };
    node["format"] == "yuanhub-battle-panel-draft"
        && narrowed(&node["version"]) == Some(1)
        && node["game"] == "代号鸢"
        && text(&node["rules_version"], 100)
        && slots.len() <= 5
        && members.len() <= 130
        && imports.len() <= 130
        && slots.iter().enumerate().all(|(i, s)| {
            int(s).is_some_and(|n| n > 0 && members.contains_key(&n.to_string()))
                && !slots[..i].contains(s)
        })
        && narrowed(&w["active"]).is_some_and(|n| (0..=4.min(slots.len() as i32)).contains(&n))
        && matches!(
            w["starColor"].as_str(),
            Some("all" | "blue" | "purple" | "orange")
        )
        && scalars(w, &["enemies", "hanLayers"])
        && members.iter().all(|(k, m)| member(k, m))
        && imports
            .iter()
            .all(|(k, v)| members.contains_key(k) && imported(v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn preview_checks_members_before_unavailable() {
        for m in [
            Value::Null,
            json!({"id":1.2}),
            json!({"id":2147483648_i64}),
            json!({"id":1,"stones":[null]}),
            json!({"id":1,"discs":null}),
            json!({"id":1,"oddities":{"101":null}}),
        ] {
            let e = preview_error(&json!({"members":[m]}));
            assert_eq!(e.0, 422);
            assert_eq!(e.1["code"], "invalid_battle_panel");
        }
        let e = preview_error(&json!({"members":[{"id":0,"stones":[{}],"base_override":null}]}));
        assert_eq!(e.0, 503);
        assert_eq!(
            e.1,
            json!({"code":"battle_rules_unavailable","message":"当前环境尚未配置入战计算"})
        );
    }
    #[test]
    fn panel_draft_keeps_empty_values_but_requires_fields() {
        let mut draft = json!({"format":"yuanhub-battle-panel-draft","version":1,"game":"代号鸢","rules_version":"","title":"","workspace":{
            "slots":[1],"active":1,"starColor":"all","enemies":null,"hanLayers":"",
            "drafts":{"1":{"id":1,"level":null,"breakthrough":"","potential":null,"star":null,"energy_cap":null,"entry_energy":null,"awakened":null,"discs":[1,2],"stones":[],"oddities":{},"base_override":null}},
            "imported":{"1":{"training":true,"discIndex":null,"missing":[],"notes":[]}}
        }});
        assert!(
            super::super::Kind::Panel
                .validate(&json!({"draft":draft}), "代号鸢")
                .is_ok()
        );
        for (path, value) in [
            ("/workspace/slots", json!([1, 1])),
            ("/workspace/drafts/1/discs", json!([1, 1])),
            ("/workspace/imported/1/discIndex", json!(2)),
            ("/workspace/active", json!(2)),
        ] {
            let mut bad = draft.clone();
            *bad.pointer_mut(path).unwrap() = value;
            assert!(!valid(&bad));
        }
        draft["workspace"]["drafts"]["1"]
            .as_object_mut()
            .unwrap()
            .remove("awakened");
        assert!(!valid(&draft));
    }
}
