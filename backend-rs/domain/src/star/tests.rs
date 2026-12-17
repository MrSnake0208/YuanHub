use super::*;
fn entry(id: &str) -> Value {
    json!({"instance_id":id,"kind":"main","name":"天府","quality":"orange","level":10})
}
fn body() -> Value {
    json!({"inventory":[entry("a")],"plan_targets":{},"experience":{},"bag":{}})
}
#[test]
fn patch_preserves_omission_but_honors_explicit_null() {
    let mut input = body();
    let mut old = normalize(&input, &Value::Null, false).unwrap();
    old["inventory"][0]["breakthrough_stage"] = json!(1);
    assert_eq!(normalize(&input, &old, false).unwrap(), old);
    input["inventory"][0]["breakthrough_stage"] = Value::Null;
    assert_eq!(
        normalize(&input, &old, false).unwrap()["inventory"][0]["breakthrough_stage"],
        Value::Null
    );
    input["inventory"][0]["breakthrough_stage"] = json!(2);
    assert!(normalize(&input, &old, false).is_err());
}
#[test]
fn ocr_duplicate_wear_follows_submission_order_and_guaranteed_stages() {
    let mut b = body();
    b["inventory"] = json!([entry("z"), entry("a")]);
    let mut next = normalize(&b, &Value::Null, true).unwrap();
    let mut old = json!({"inventory":[entry("x"),entry("y")]});
    old["inventory"][0]["breakthrough_stage"] = json!(1);
    old["inventory"][1]["breakthrough_stage"] = json!(0);
    let equipped = json!({"loadouts":[{"operator_id":"b","slots":{"main1":"y"}},{"operator_id":"a","slots":{"main2":"x"}}]});
    let present = HashSet::from(["a".into(), "b".into()]);
    let (wear, worn) = wear::ocr(&equipped, &old, &next, array(&b["inventory"]), &present).unwrap();
    assert_eq!(wear[0]["slots"]["main2"], "z");
    inherit(&old, &mut next, &b, &worn).unwrap();
    assert_eq!(next["inventory"][0]["breakthrough_stage"], 0);
    assert_eq!(next["inventory"][1]["breakthrough_stage"], 1);
    b["inventory"] = json!([entry("z")]);
    let mut fewer = normalize(&b, &Value::Null, true).unwrap();
    inherit(&old, &mut fewer, &b, &worn).unwrap();
    assert!(fewer["inventory"][0]["breakthrough_stage"].is_null());
}
#[test]
fn removed_operators_do_not_reserve_instances_or_leak_slots() {
    let rows = json!([{"operator_id":"x","slots":{"main1":"a"}},{"operator_id":"y","slots":{"main1":"a","main2":"a","support1":"a"}}]);
    let (clean, summary) = wear::filter(
        array(&rows),
        &body(),
        &HashSet::from(["y".into()]),
        &[],
        true,
    )
    .unwrap();
    assert_eq!(summary["skipped_operator_ids"], json!(["x"]));
    assert_eq!(summary["skipped_invalid_slots"], 2);
    assert_eq!(clean[0]["slots"]["main1"], "a");
    assert_eq!(wear::count(&clean), (1, 1));
}
#[test]
fn share_only_reveals_known_fields_and_sanitized_facts() {
    let mut state = body();
    state["inventory"][0]["name"] = json!("private");
    state["inventory"][0]["breakthrough_stage"] = json!(5);
    state["experience"] = json!({"orange":0,"purple":-3,"private":1});
    state["bag"] = json!({"current_count":8,"capacity":7});
    let view = public("如鸢", &["star".into()], &state);
    assert_eq!(
        view["inventory"],
        json!([{"kind":"main","name":"未收录星石","quality":"orange","level":10,"breakthrough_stage":null}])
    );
    assert_eq!(
        view["experience"],
        json!({"orange":0,"purple":null,"white":null})
    );
    assert!(view["bag"].is_null() && view.get("plan_targets").is_none());
    assert_eq!(public("如鸢", &[], &Value::Null)["has_state"], false);
}
#[test]
fn scoped_sync_rejects_coercion_and_unknown_counts() {
    let mut v = json!({"format":"maayuan-star-inventory","version":2,"scope":"orange_with_purple_main","scan_id":"00000000-0000-4000-8000-000000000000","complete":true,"inventory":[{"kind":"main","name":"天府","quality":"purple","level":1}],"counts":{"main":1,"support":0},"experience":{"orange":0,"purple":null,"white":0}});
    let wire = sync::wire(&v).unwrap();
    sync::validate(&wire, "如鸢").unwrap();
    assert_eq!(wire["scope"], "orange_with_purple_main");
    v["scope"] = json!("orange");
    assert!(sync::validate(&sync::wire(&v).unwrap(), "如鸢").is_err());
    for invalid in [json!("ORANGE"), Value::Null, json!(0)] {
        v["scope"] = invalid;
        assert!(sync::wire(&v).is_err())
    }
    v["scope"] = json!("orange");
    for invalid in [
        json!({"main":1,"support":0,"other":1}),
        json!({"main":"1","support":0}),
        json!({"main":1.0,"support":0}),
    ] {
        v["counts"] = invalid;
        assert!(sync::wire(&v).is_err())
    }
}
fn command() -> Value {
    json!({"account_id":"a","game":"如鸢","operation_id":"op","expected_generation":0,"expected_star_revision":3,"expected_inventory_revision":2,
        "stars":[{"instance_id":"a","current_level":10,"target_level":20,"start_already_broken":true,"target_also_broken":true}],
        "experience_consumed":{"orange":1,"purple":0,"white":0},"bottles_consumed":{"jiezhuping":10,"jiezheping":0,"jieyangping":0}})
}
#[test]
fn completion_checks_long_bounds_and_typed_identity() {
    let mut b = command();
    let mut other = b["stars"][0].clone();
    other["instance_id"] = json!("0");
    b["stars"].as_array_mut().unwrap().push(other);
    let identity = completion::Request::parse(&b).unwrap().identity().unwrap();
    b["stars"].as_array_mut().unwrap().reverse();
    assert_eq!(
        completion::Request::parse(&b).unwrap().identity().unwrap(),
        identity
    );
    b["expected_inventory_revision"] = json!(i64::MAX);
    assert!(completion::Request::parse(&b).unwrap().validate().is_err());
    for n in [
        json!(1.0),
        json!("0"),
        Value::Null,
        json!(i32::MAX as i64 + 1),
    ] {
        b["experience_consumed"]["orange"] = n;
        assert!(completion::Request::parse(&b).is_err());
    }
}
#[test]
fn completion_uses_node_corrections_and_preserves_unknown_balances() {
    use crate::inventory::{Balance, Stock};
    let request = completion::Request::parse(&command()).unwrap();
    request.validate().unwrap();
    let mut state = body();
    state["experience"]["orange"] = json!(1);
    state["plan_targets"] = json!([{"instance_id":"a","target_level":20}]);
    let mut stock = Stock::default();
    assert_eq!(
        request.transition(&state, &mut stock).unwrap_err().1["code"],
        "star_bottle_inventory_unknown"
    );
    stock.entries.insert(
        "jiezhuping".into(),
        Balance {
            count: 11,
            listed_baseline_at: None,
        },
    );
    let (next, result) = request.transition(&state, &mut stock).unwrap();
    assert_eq!(next["inventory"][0]["breakthrough_stage"], 2);
    assert_eq!(next["plan_targets"], json!([]));
    assert_eq!(
        next["experience"],
        json!({"orange":0,"purple":null,"white":null})
    );
    assert_eq!(
        result["bottle_balances"],
        json!({"jiezhuping":1,"jiezheping":null,"jieyangping":null})
    );
    stock.full = Some(chrono::DateTime::UNIX_EPOCH);
    assert_eq!(completion::balances(&stock)["jiezheping"], 0);
}
