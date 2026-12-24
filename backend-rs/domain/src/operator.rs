pub use crate::catalogs::{
    Error, Result, err, fields, invalid, journal::array, len, s, storage, timestamp,
};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
pub mod catalog;
pub mod current;
pub mod exchange;
pub mod profile;
pub mod growth;
pub mod heart_pickup;
pub mod inference;
pub mod training;
pub mod panel;
pub mod projection;
pub mod contribution;

pub fn located(mut e: Error, id: Option<&str>, field: Option<&str>) -> Error {
    e.1["operator_id"] = json!(id);
    e.1["field_path"] = json!(field);
    e
}
pub fn game_ok(g: &str) -> bool {
    matches!(g, "代号鸢" | "如鸢")
}
pub fn safe_id(id: &str) -> bool {
    id.strip_prefix("char_")
        .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
}
fn only(v: &Value, keys: &str) -> bool {
    v.as_object().is_some_and(|m| {
        m.keys()
            .all(|k| keys.split_whitespace().any(|key| key == k))
    })
}
fn exact(v: &Value, keys: &str) -> bool {
    only(v, keys) && keys.split_whitespace().all(|k| v.get(k).is_some())
}
pub fn maximum(c: &Value) -> i64 {
    if c["sp_of"].is_null() && c["rarity"] == 3 {
        19
    } else {
        25
    }
}
pub fn awakening(c: &Value) -> bool {
    matches!(c["rarity"].as_i64(), Some(4 | 5))
        && (c["sp_of"].is_null()
            || matches!(
                s(&c["operator_id"]),
                "char_084_chendengsp" | "char_085_shizimiaosp"
            ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_and_admin_do_not_expose_storage_ids() {
        let v = json!({"id":"private","operator_id":"char_a","rarity":3,"discs":[{"ot_name":"A","aliases":["B"]}],"portrait":"/p","portrait_sha256":"0123456789abcdef123","star_stones":[]});
        let public = catalog::response(&v, false).unwrap();
        let admin = catalog::response(&v, true).unwrap();
        assert_eq!(public["id"], "char_a");
        assert!(public.get("star_stones").is_none());
        assert!(public["discs"][0].get("aliases").is_none());
        assert_eq!(public["portrait"], "/p?v=0123456789abcdef");
        assert_eq!(public["huaji_capabilities"]["max_stage"], 19);
        assert_eq!(public["incomplete_fields"], json!(["special_oddity_name"]));
        assert_eq!(admin["discs"][0]["aliases"], json!(["B"]));
        assert!(admin.get("huaji_capabilities").is_none());
    }
    #[test]
    fn catalog_preserves_renamed_aliases_and_rejects_sp_chains() {
        let old = json!({"operator_id":"char_a","discs":[{"ot_name":"A","aliases":[" Ｂ ","B"]}]});
        let mut body = json!({"id":"char_a","name":"A","rarity":5,"prof":["test"],"games":["如鸢"],"discs":[{"ot_name":"C"}]});
        let images = crate::catalogs::images::ImageLinks::new("").unwrap();
        let next = catalog::edit(&body, &old, &[], &images).unwrap();
        assert_eq!(next["discs"][0]["aliases"], json!(["Ｂ"]));
        body["discs"][0]["aliases"] = json!([]);
        assert_eq!(
            catalog::edit(&body, &old, &[], &images).unwrap()["discs"][0]["aliases"],
            json!([])
        );
        body["spOf"] = json!("char_b");
        let base = json!({"operator_id":"char_b","games":["如鸢"],"sp_of":"char_c"});
        assert_eq!(
            catalog::edit(&body, &old, &[base], &images).unwrap_err().1["code"],
            "invalid_sp_relation"
        );
    }
    #[test]
    fn generic_materialization_mirrors_growth_but_keeps_local_facts() {
        let generic = json!({"char_a":{"level":10,"star_level":7,"elite":2,"revision":3,"combat_stats":{"observed_attack":77,"observed_status":"valid"}}});
        let c = json!({"operator_id":"char_a","rarity":5});
        let members = vec!["char_a".into(), "char_b".into()];
        let patch = |body: &Value| {
            current::Patch {
                id: "char_a",
                body,
                catalog: &c,
                specific: &Value::Null,
                generic: &generic,
                members: &members,
                now: json!("2026-01-01T00:00:00Z"),
            }
            .prepare()
        };
        let mut body = json!({"expected_revision":3,"reason":"manual_correction","level":10});
        assert!(patch(&body).unwrap().updates.is_empty());
        body["level"] = json!(11);
        let result = patch(&body).unwrap();
        assert_eq!(result.entry["revision"], 4);
        assert_eq!(result.entry["combat_stats"]["observed_status"], "stale");
        assert_eq!(result.updates[1].1["level_breakthrough_stage"], 1);
        assert_eq!(result.updates[1].1["star_level"], 0);
        assert_eq!(result.correction["fields"], json!(["level"]));
        assert!(result.correction.get("star_level").is_none());
        body["combat_stats"] = json!({"observed_hp":1});
        assert_eq!(
            patch(&body).unwrap().entry["combat_stats"]["observed_status"],
            "unverified"
        );
        body["expected_revision"] = json!(2);
        assert_eq!(patch(&body).err().unwrap().0, 409);
    }
    #[test]
    fn legacy_projection_is_read_only() {
        let c = json!({"rarity":3,"discs":[{"ot_name":"A","aliases":["B"]}]});
        let old = json!({"star_level":21,"level":10,"huaji":{"owned":true,"stage":21},"discs":[{"ot_name":"B"}],"star_stones":[{"type":"assist"}]});
        let v = current::display(&old, &c, true);
        assert!(v["huaji"]["stage"].is_null());
        assert_eq!(v["huaji_legacy"]["raw"], 21);
        assert!(v["level_breakthrough_stage"].is_null());
        assert!(v["combat_stats"].is_null());
        assert_eq!(v["disc_loadouts"][0]["discs"][0]["ot_name"], "A");
        assert_eq!(v["star_stones"][0]["type"], "assist1");
        assert_eq!(old["discs"][0]["ot_name"], "B");
    }
    #[test]
    fn annotation_retries_and_explicit_clear() {
        let old = json!({"operator_id":"a","growth_state":"discarded","revision":3,"note":"a"});
        let (same, changed) =
            profile::annotate("a", &old, &json!({"expected_revision":1,"note":"a"})).unwrap();
        assert!(!changed);
        assert_eq!(same["growth_state"], "active");
        let (next, changed) =
            profile::annotate("a", &old, &json!({"expected_revision":3,"note":null})).unwrap();
        assert!(changed && next["note"].is_null());
        assert_eq!(next["revision"], 4);
    }
    #[test]
    fn shared_trust_changes_only_on_explicit_edits() {
        let eligible = HashSet::from(["a", "b"]);
        let rules = json!({"version":"1","operators":{"a":{"trust_owner_id":"a","trust":{"max":20}},"b":{"trust_owner_id":"a"}}});
        let old = json!({"revision":3,"entries":{"b":{"trust":9}}});
        let apply = |entries: Value| {
            profile::relationships(
                &json!({"expected_revision":3,"catalog_version":"1","entries":entries}),
                &rules,
                &old,
                &eligible,
            )
        };
        assert_eq!(apply(json!({"b":{"rumors":1}})).unwrap()["b"]["trust"], 9);
        assert_eq!(
            apply(json!({"b":{"trust":3}})).unwrap(),
            json!({"a":{"trust":3}})
        );
        assert!(apply(json!({"a":{"trust":4},"b":{"trust":3}})).is_err());
        assert!(apply(json!({"b":{"trust":21}})).is_err());
    }
    #[test]
    fn retired_order_and_milestone_dates() {
        let (_,content,_)=profile::organization(json!({"expected_revision":1,"schema_version":1,"pinned_ids":[],"tags":[],"status_order":["skip","active","discarded","graduated"]})).unwrap();
        assert_eq!(
            content["status_order"],
            json!(["skip", "active", "graduated"])
        );
        let keys = profile::milestone_keys(&json!({"rarity":3}));
        assert_eq!(keys.len(), 4);
        let dates = |d: Value| {
            profile::dates(
                &json!({"expected_revision":0,"dates":d}),
                &keys,
                "2026-01-01".parse().unwrap(),
            )
        };
        assert!(dates(json!({"star_1":"2024-02-29","star_2":null})).is_ok());
        assert!(dates(json!({"star_1":"2024-02-29","star_3":"2024-02-28"})).is_err());
        assert!(dates(json!({"star_1":"2026-01-02"})).is_err());
    }
}
