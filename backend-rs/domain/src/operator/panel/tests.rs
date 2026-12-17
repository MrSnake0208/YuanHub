use super::*;
fn table(start: i64, end: i64, f: impl Fn(i64) -> Value) -> Value {
    Value::Object((start..=end).map(|i| (i.to_string(), f(i))).collect())
}
fn fixture() -> Snapshot {
    let op = json!({"id":"test:operator:123","source_id":"123","version":"test","operator_id":"operator.test","rarity":5,"max_star":25,
        "base":{"hp":101,"attack":11},"experience":table(1,100,|i|json!({"hp":i})),
        "breakthrough":table(0,9,|i|json!({"hp":100*i,"attack":i})),"star":table(1,25,|i|json!({"attack":i})),
        "potential":table(1,17,|i|json!({"step":i,"attributes":{"hp":10*i}})),
        "potential_extra":{"3":{"hp_percent":500},"6":{"attack_percent":500}},"awake":{"hp_percent":1000,"attack_percent":1000}});
    let mut stars = vec![];
    for series in 102..=105 {
        for q in 1..=5 {
            let max = [30, 40, 50, 60, 60][q - 1];
            stars.push(json!({"id":format!("test:star:{series}{q}"),"version":"test","source_id":format!("{series}{q}"),
                "series":series,"quality":q,"kind":"main","max_level":max,"levels":table(1,max,|i|json!({"attack":i*q as i64})),
                "breakthrough":table(0,max/10-1,|i|json!({"attack":i*20})),"name":format!("test.{series}")}));
        }
    }
    let set = json!({"id":"test","games":["如鸢"],"operator_count":1,"star_count":stars.len(),"kizunas":[{"series":[102,103],"qualities":table(1,5,|i|json!({"attack_percent":500*i}))}]});
    let rules = Rules::load("如鸢", "test", set, vec![op], stars).unwrap();
    Snapshot {
        rules: Some(Arc::new(rules)),
        catalog: HashMap::from([("operator.test".into(), json!({"rarity":5,"games":["如鸢"]}))]),
        entries: serde_json::from_value(
            json!({"operator.test":{"elite":3,"star_level":1,"level":11}}),
        )
        .unwrap(),
        state: json!({"generation":1,"revision":1,"inventory":[{"instance_id":"mine","kind":"main","name":"test.102","quality":"orange","level":10,"breakthrough_stage":1}]}),
        equipped: json!({"generation":1,"loadouts":[{"operator_id":"operator.test","slots":{"main1":"mine"}}]}),
    }
}
fn preview(d: &Snapshot, patch: Value) -> Value {
    let mut body = json!({"account_id":"a","operator_id":"operator.test","level":11,"elite":3,"huaji":{"owned":true,"stage":1},"oddities":{"hp":0,"attack":0},"loadout":{}});
    body.as_object_mut()
        .unwrap()
        .extend(patch.as_object().unwrap().clone());
    let mut r = Request::parse(Action::Preview, body).unwrap();
    r.after_owner().unwrap();
    d.run(&r).unwrap()
}
#[test]
fn cumulative_growth_and_exact_boundaries() {
    let d = fixture();
    for (patch, hp, attack) in [
        (json!({}), 254, 13),
        (
            json!({"huaji":{"owned":true,"stage":25,"awakened":true}}),
            278,
            40,
        ),
        (json!({"oddities":{"hp":30,"attack":3}}), 285, 16),
        (json!({"elite":6}), 285, 13),
        (json!({"level":10,"level_breakthrough_stage":0}), 148, 12),
        (json!({"level":10,"level_breakthrough_stage":1}), 253, 13),
        (json!({"loadout":{"main1":"mine"}}), 254, 83),
    ] {
        let v = preview(&d, patch);
        assert_eq!(v["hp"], hp);
        assert_eq!(v["attack"], attack);
        assert!(v.get("assumed_fields").is_none());
    }
    assert_eq!(
        preview(&d, json!({"level":41,"scene":"dungeon"})),
        preview(&d, json!({"level":40,"level_breakthrough_stage":4}))
    );
    assert_eq!(
        preview(&d, json!({"level":10}))["assumed_fields"],
        json!(["level_breakthrough_stage"])
    );
    let c = &d.catalog["operator.test"];
    let e = json!({"operator_id":"operator.test","game":"如鸢"});
    assert!(
        reference(
            d.rules.clone(),
            c,
            &e,
            &json!({"level":10,"elite":3,"stage":1})
        )
        .is_null()
    );
}
#[test]
fn ordered_assumptions_and_orange_only() {
    let mut d = fixture();
    d.state["inventory"][0]["breakthrough_stage"] = Value::Null;
    let patch = json!({"level":10,"loadout":{"main2":"mine"}});
    let v = preview(&d, patch.clone());
    assert_eq!(
        v["assumed_fields"],
        json!(["level_breakthrough_stage", "loadout.main2"])
    );
    d.state["inventory"][0]["quality"] = json!("purple");
    assert_eq!(preview(&d, patch)["reason"], "quality_unsupported");
    d.equipped["generation"] = json!(2);
    assert_eq!(preview(&d, json!({}))["missing_fields"], json!(["loadout"]));
}
#[test]
fn garrison_preserves_duplicates_and_pair_order() {
    let mut d = fixture();
    let target = json!({"operator_id":"operator.test","threshold":80,"stat":"attack"});
    let r = Request::parse(
        Action::Garrison,
        json!({"account_id":"a","targets":[target,target]}),
    )
    .unwrap();
    d.state["inventory"].as_array_mut().unwrap().push(json!({"instance_id":"second","kind":"main","name":"test.103","quality":"orange","level":1,"breakthrough_stage":0}));
    let v = d.run(&r).unwrap();
    assert_eq!(v["results"][0], v["results"][1]);
    let row = &v["results"][0];
    assert_eq!(row["current_value"], 83);
    assert_eq!(row["options"][0]["change_count"], 0);
    assert_eq!(row["options"][1]["value"], 110);
    assert_eq!(row["options"][1]["stones"][0]["key"], "test.103|1|0");
    assert_eq!(v["stone_pool"][0]["key"], "test.102|10|1");
    d.state["inventory"][0]["quality"] = json!("blue");
    assert_eq!(
        d.run(&r).unwrap()["results"][0]["reason"],
        "current_main_quality_unsupported"
    );
}
