use super::*;
const DAY: &str = "2026-09-12";
fn snapshot() -> Value {
    json!({"schema_version":1,"rules_version":13,"revision":3,"schedule":{"history":[],"context":{"initial_state":{}},"result":{"timeline":[{"date":DAY,"planned":{"spends":[{"kind":"training","group_id":"fh","stage_level":12,"cost_per":20,"value":2},{"id":"stage624","value":4}]},"end":{}}]}}})
}
#[test]
fn existing_fixed_schedules_round_trip() {
    for raw in [
        include_str!(
            "../../../../../backend/src/test/resources/operator-planner/frontend-fixed-schedule.json"
        ),
        include_str!(
            "../../../../../backend/src/test/resources/operator-planner/browser-fixed-schedule.json"
        ),
    ] {
        let mut v: Value = serde_json::from_str(raw).unwrap();
        let mut cat = Catalog::default();
        for id in array(&v["agent_order"]) {
            cat.operators.insert(s(id).into(), json!({}));
        }
        let next = schedule(v.clone(), &cat).unwrap();
        strip(&mut v, "expected_revision");
        assert_eq!(v, next);
    }
}
#[test]
fn paused_plan_retains_adopted_day_and_protects_the_past() {
    let mut w = json!({"revision":2,"active_plan_id":"favorites","plans":[{"id":"favorites"}]});
    let body = json!({"expected_workspace_revision":2,"expected_schedule_revision":3,"action":"pause","business_date":DAY});
    let action = lifecycle::Transition::parse(&body, &Catalog::default()).unwrap();
    let mut saved = action
        .apply(&mut w, "favorites", &snapshot(), true, DAY)
        .unwrap();
    assert_eq!(w["plans"][0]["paused_at"], "2026-09-13");
    assert_eq!(
        saved["schedule"]["result"]["timeline"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    saved["schedule"]["result"]["timeline"][0]["end"] = json!({"changed":{}});
    assert_eq!(
        lifecycle::prepare(&snapshot(), &mut saved, "", "2026-09-13")
            .unwrap_err()
            .1["field_path"],
        "schedule.history"
    );
}
#[test]
fn daily_merge_preserves_progress_and_shares_limit() {
    let src = daily::source(&snapshot(), DAY, &Value::Null).unwrap();
    let mut t = daily::Tasks::default();
    assert!(t.change(daily::Change::Adopt(0, 3), &src, "").unwrap());
    assert!(
        t.change(
            daily::Change::Complete(1, false, json!(true)),
            &src,
            "fh-12"
        )
        .unwrap()
    );
    assert!(!t.change(daily::Change::Adopt(0, 3), &src, "").unwrap());
    let b = json!({"expected_version":2,"items":[{"group_id":"fh","stage_level":2,"count":5}]});
    assert!(
        t.change(
            daily::Change::parse(Action::Supplement, &b, DAY, DAY).unwrap(),
            &src,
            ""
        )
        .is_err()
    );
    let mut empty = snapshot();
    empty["schedule"]["result"]["timeline"][0]["planned"]["spends"] = json!([]);
    let src = daily::source(&empty, DAY, &Value::Null).unwrap();
    assert!(t.change(daily::Change::Adopt(2, 3), &src, "").unwrap());
    let view = t.response("a", "favorites", DAY, src);
    assert_eq!(view["tasks"][0]["count"], 0);
    assert_eq!(view["tasks"][0]["completed_count"], 2);
    assert!(view.get("stage624").is_none());
    assert!(daily::Change::parse(Action::Supplement, &b, DAY, "2026-09-13").is_err());
}
#[test]
fn permissions_and_redaction() {
    let mut token = json!({"scope":[20006],"authorization_version":1,"grant_evidence":"confirmed-v1","granted_scopes":[]});
    assert_eq!(run::grant(&token), None);
    token["granted_scopes"] = json!([20006]);
    assert_eq!(run::grant(&token), Some(1));
    let run = json!({"status":"active","connection_id":"private","entries":[],"open_batch":{"instance_id":"private","runs":1}});
    let view = run::visible(&run, true);
    assert!(view.get("entries").is_none() && view["open_batch"].get("instance_id").is_none());
    assert!(run::visible(&run, false).get("connection_id").is_none());
}
#[test]
fn manual_settlement_at_expiry_and_retry() {
    let mut v = json!({"run_id":"r","entries":[{"group_id":"yy","stage_level":1,"planned_runs":3,"completed_runs":0}],"open_batch":{"execution_id":"e","group_id":"yy","stage_level":1,"runs":2,"claimed_at":"2026-09-12T00:00:00Z","status":"claimed"}});
    let mut r = json!({"run_id":"r"});
    let now = "2026-09-12T00:30:00Z".parse().unwrap();
    assert_eq!(
        run::resolve(&mut v, &r, "e", 1, now - chrono::Duration::milliseconds(1))
            .unwrap_err()
            .1["code"],
        "batch_in_progress"
    );
    assert!(run::resolve(&mut v, &r, "e", 1, now).unwrap());
    assert_eq!(v["status"], "cancelled");
    r["result"] = json!("completed");
    r["actual_runs"] = json!(1);
    assert!(!run::resolve(&mut v, &r, "e", 1, now).unwrap());
    assert!(run::resolve(&mut v, &r, "e", 2, now).is_err());
    assert_eq!(v["entries"][0]["completed_runs"], 1);
}
#[test]
fn templates_and_reserve_boundaries() {
    let mut b = json!({"schema_version":1,"expected_revision":0,"templates":[{"id":"custom-spend-1","label":" X ","yield":{"__xp__":1.5},"cost_per":0}]});
    assert_eq!(
        templates(b.clone(), &Catalog::default()).unwrap()["templates"][0]["label"],
        "X"
    );
    b["templates"][0]["yield"] = json!({"unknown":1});
    assert!(templates(b, &Catalog::default()).is_err());
    let id = Uuid::nil().to_string();
    let b = json!({"schema_version":1,"expected_revision":0,"active_plan_id":id,"plans":[{"id":id,"name":"A","demands":[{"id":id,"count":1,"attribute":"风","profession":"破军","current":{"level":10,"elite":2,"breakthrough_stage":2},"target":{"level":100,"elite":17}}]}]});
    assert_eq!(
        reserve(b).unwrap_err().1["field_path"],
        "plans[0].demands[0].current.breakthrough_stage"
    );
}
