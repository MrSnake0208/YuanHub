use super::*;
use catalog::Catalog;
use mutation::{Command, Records};
const NOW: &str = "2026-01-01T00:00:00Z";
#[test]
fn jackson_generators_and_recursive_sort() {
    let sample:Value=serde_json::from_str(r#"{"密探🎯":"中文😀\n\"引号\"\\反斜线\t\u0001","z":[{"b":{},"a":[3,1,null,false,[],{"乙":-2.5,"a":true}]}],"a":{"z":[],"a":{}}}"#).unwrap();
    let sorted = r#"{"a":{"a":{},"z":[]},"z":[{"a":[3,1,null,false,[],{"a":true,"乙":-2.5}],"b":{}}],"密探\uD83C\uDFAF":"中文\uD83D\uDE00\n\"引号\"\\反斜线\t\u0001"}"#;
    assert_eq!(digest::command(&sample).unwrap(), digest::raw(sorted));
    let doc = "招募😀\n\"\\".repeat(4097);
    for v in [
        sample.clone(),
        json!(doc),
        json!([{"raw":doc},sample]),
        json!({}),
        json!([]),
    ] {
        assert_eq!(digest::sync(&v).unwrap(), digest::raw(&v.to_string()))
    }
    assert_eq!(
        digest::command(&json!({"\u{e000}":0,"😀":"\u{001a}"})).unwrap(),
        digest::raw(r#"{"\uD83D\uDE00":"\u001A","":0}"#)
    );
    assert_ne!(digest::raw(&doc), digest::sync(&doc).unwrap());
    let result = digest::raw(&sample.to_string());
    let wire = format!(r#"["binding",{},null,"{}"]"#, sample, result);
    assert_eq!(
        digest::plan("binding", &sample, None, Some(&sample)).unwrap(),
        digest::raw(&wire)
    );
}
#[test]
fn legacy_presence_and_raw_identity() {
    let input = json!({"version":1,"exported_at":NOW,"baseline":0,"current_pool_id":null,"pools":[{"pool_id":"p","catalog_pool_id":"pool","name":"池","progress":null,"summary_only_count":0,"downloaded_indices":[1],"rows":[{"agent_id":"a","name":"甲","rarity":5,"pull_span":null,"uncertain_span":false,"up_status":"unknown"},{"agent_id":"a","name":"甲","rarity":5,"pull_span":null,"uncertain_span":false,"up_status":"unknown"}]}]});
    let parse = |v: &Value| {
        digest::legacy(
            &v.to_string(),
            &digest::raw(&v.to_string()),
            "local",
            "如鸢",
        )
    };
    let (doc, hints) = parse(&input).unwrap();
    assert_eq!(doc.events.len(), 2);
    assert!(hints[0].historical_id.is_some());
    assert!(hints[1].historical_id.is_none());
    for (path, key) in [
        ("", "current_pool_id"),
        ("/pools/0", "progress"),
        ("/pools/0/rows/0", "pull_span"),
    ] {
        let mut v = input.clone();
        v.pointer_mut(path)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .remove(key);
        assert!(parse(&v).is_err())
    }
    let raw = input.to_string();
    assert!(digest::legacy(&format!(" {raw}"), &digest::raw(&raw), "local", "如鸢").is_err());
}
fn catalog() -> Catalog {
    let p=serde_json::from_value(json!({"pool_id":"one","game":"如鸢","name":"池","start_date":"2026-09-01","up_agents":[{"id":"one:up:1","name":"甲","operator_id":"a"}],"up_status":"partial"})).unwrap();
    let a =
        serde_json::from_value(json!({"operator_id":"a","games":["如鸢"],"name":"甲","rarity":5}))
            .unwrap();
    Catalog::new(vec![p], vec![a])
}
fn empty() -> Archive {
    serde_json::from_value(json!({"account_id":"a","game_snapshot":"如鸢"})).unwrap()
}
fn run(a: &mut Archive, r: &mut Records, op: &str, data: Value) -> Result<Receipt> {
    let c = Command::parse(
        json!({"account_id":"a","expected_revision":a.archive_revision,"request_id":"x","operation":op,"data":data}),
    )?;
    a.apply(&catalog(), c.action()?, r, NOW)
}
#[test]
fn personal_wishes_fill_only_missing_event_wishes() {
    let mut directory = catalog();
    directory.pools["one"].allow_custom_up = true;
    let event: Event = serde_json::from_value(json!({
        "event_id":"e", "pool_id":"p", "sort_order":1, "created_at":NOW,
        "pool_snapshot":{"name":"池","game":"如鸢","catalog_pool_id":"one","allow_custom_up":true},
        "agent_snapshot":{"agent_id":"c","name":"丙"}
    })).unwrap();
    let mut archive = empty();
    let mut pool = Pool::new("p".into(), event.pool_snapshot.clone(), None);
    pool.wish_agent_ids = vec!["a".into(), "b".into()];
    archive.pools.push(pool);
    let status = |mut e: Event, a: &Archive| {
        directory.event(&mut e, a);
        e.up_status
    };
    assert_eq!(status(event.clone(), &archive), "non_up");
    let mut hit = event.clone();
    hit.agent_snapshot.agent_id = "a".into();
    assert_eq!(status(hit, &archive), "up");
    let mut saved = event.clone();
    saved.pool_snapshot.up_agent_ids = vec!["b".into(), "c".into()];
    saved.pool_snapshot.up_status = "verified".into();
    assert_eq!(status(saved, &archive), "up");
    archive.pools[0].wish_agent_ids.pop();
    assert_eq!(status(event, &archive), "unknown");
}
#[test]
fn early_record_batch_undo_and_year() {
    let mut a = empty();
    let mut r = Records::default();
    let input = json!({"pool_id":"catalog:one","mode":"historical","total_pull_count":36,"batch_id":"b","entries":[{"agent_id":"a","event_id":"e","pull_span":24}]});
    run(&mut a, &mut r, "batch_create", input).unwrap();
    assert_eq!(r.events["e"].agent_snapshot.agent_id, "one:up:1");
    run(&mut a, &mut r, "event_delete", json!({"event_id":"e"})).unwrap();
    assert_eq!(r.batches["b"].total_pull_count, 12);
    run(&mut a, &mut r, "event_restore", json!({"event_id":"e"})).unwrap();
    assert_eq!(r.batches["b"].total_pull_count, 36);
    let directory = catalog();
    let mut stats = stats::Stats::new(&directory, &a, "如鸢");
    stats.batch(r.batches["b"].clone());
    stats.event(r.events["e"].clone());
    let summary = stats.finish("如鸢");
    assert_eq!(summary["summary"]["known_total_pulls"], 36);
    assert_eq!(summary["summary"]["up_gold_count"], 1);
    let period =
        crate::yearreview::Period::new(2026, "2026-12-31T00:00:00Z".parse().unwrap()).unwrap();
    let mut draws = annual::Draws::new(a.pools.clone(), &[], &period);
    draws.batch(r.batches["b"].clone()).unwrap();
    draws.event(r.events["e"].clone()).unwrap();
    let (gold, pulls) = draws.finish();
    assert_eq!(gold["first_gold"]["operator_id"], "a");
    assert!(gold["first_gold"]["date"].is_null());
    assert_eq!(pulls.unwrap()["total"], 36);
    let b = exchange::Backup::export(
        a,
        r.events.into_values().collect(),
        r.batches.into_values().collect(),
        &directory,
        NOW.parse().unwrap(),
    )
    .unwrap();
    assert!(json!(b)["events"][0].get("batch_count_deducted").is_none());
}
#[test]
fn strict_mutations_and_slot_identity() {
    let mut a = empty();
    let mut r = Records::default();
    for data in [
        json!({"pool_id":"catalog:one"}),
        json!({"pool_id":"catalog:one","progress":1.5}),
        json!({"pool_id":"catalog:one","progress":null,"x":1}),
    ] {
        assert!(run(&mut a, &mut r, "progress_set", data).is_err())
    }
    run(
        &mut a,
        &mut r,
        "progress_set",
        json!({"pool_id":"catalog:one","progress":null}),
    )
    .unwrap();
    let directory = catalog();
    let v = json!({"pool_id":"one","game":"如鸢","name":"池","expected_revision":0});
    let saved = directory
        .change(v.clone(), Some("one"), "admin", NOW)
        .unwrap();
    assert!(!saved.up_agents[0].active);
    assert_eq!(saved.revision, 1);
    let mut bad = v;
    bad["up_agents"] = json!([{"id":"one:up:1","name":"乙","operator_id":null}]);
    assert!(directory.change(bad, Some("one"), "admin", NOW).is_err());
}

#[test]
fn retry_and_binding_include_owner_epoch_and_sorted_bases() {
    use digest::*;
    let input:SyncInput=serde_json::from_value(json!({"protocol":PROTOCOL,"request_id":"request","expected_account_id":"a","game":"如鸢","local_archive_id":"local","replica_id":"replica","local_revision":4,"local_digest":"raw","format":"yuanhub.recruitment.v1","document":"{}"})).unwrap();
    let request_hash = raw(
        r#"{"protocol":"yuanhub.recruitment.sync.v1","request_id":"request","expected_account_id":"a","game":"如鸢","local_archive_id":"local","replica_id":"replica","local_revision":4,"local_digest":"raw","format":"yuanhub.recruitment.v1","document":"{}","legacy_payload":null,"pair_id":null,"binding_epoch":null,"direction":null,"selection_ids":[],"preview_id":null}"#,
    );
    let epoch = sync_id(&["epoch", "replica", "local"]);
    let p:Pair=serde_json::from_value(json!({"pair_id":"p","user_id":"user","account_id":"a","connection_id":"conn","game":"如鸢","archive_epoch":"epoch","binding_epoch":epoch,"local_archive_id":"local","replica_id":"replica","request_id":"request","request_hash":request_hash,"slot":0})).unwrap();
    p.check_owner("user", "a", "conn", "如鸢", "epoch").unwrap();
    p.check_retry(&input).unwrap();
    assert!(
        p.check_owner("user", "a", "other", "如鸢", "epoch")
            .is_err()
    );
    let remote = exchange::Backup::hub(empty(), vec![], vec![]).unwrap();
    let base = |id: &str| {
        serde_json::from_value::<Base>(json!({"id":id,"pair_id":"p","object_type":"event","object_key":id,"local_key":id,"common_json":"{}"})).unwrap()
    };
    let bases = [base("z"), base("a")];
    let binding = Binding {
        pair: &p,
        input: &input,
        remote: &remote,
        catalog_revision: "cat",
        bases: &bases,
        enabled: &Default::default(),
        deductions: &Default::default(),
    };
    let expected = json!([
        PROTOCOL,
        "user",
        "a",
        "conn",
        "如鸢",
        "epoch",
        "p",
        epoch,
        "local",
        "replica",
        0,
        null,
        null,
        null,
        4,
        "raw",
        "yuanhub.recruitment.v1",
        raw(&json!(remote).to_string()),
        "cat",
        raw(&json!([bases[1], bases[0]]).to_string()),
        [],
        []
    ]);
    assert_eq!(binding.digest().unwrap(), raw(&expected.to_string()));
}
#[test]
fn save_keeps_slots_and_deleted_batch_counts() {
    let mut a = empty();
    let mut r = Records::default();
    run(&mut a,&mut r,"batch_create",json!({"pool_id":"catalog:one","mode":"historical","total_pull_count":60,"batch_id":"b","entries":[{"agent_id":"a","event_id":"e","pull_span":24},{"agent_id":"a","event_id":"f","pull_span":12}]})).unwrap();
    let changed=run(&mut a,&mut r,"pool_records_save",json!({"pool_id":"catalog:one","entries":[{"event_id":"f","agent_id":"a","pull_span":18},{"event_id":"n","agent_id":"a","pull_span":null}],"deleted_event_ids":["e"],"ordered_event_ids":["n","f"],"remaining_pulls":7})).unwrap();
    assert_eq!(changed.event_ids, ["f", "n"]);
    assert_eq!(r.batches["b"].total_pull_count, 36);
    assert!(r.events["e"].batch_count_deducted);
    assert_eq!(r.events["n"].sort_order, 2);
    assert_eq!(r.events["f"].sort_order, 3);
    assert_eq!(a.pools[0].progress, Some(33));
    r.events.get_mut("e").unwrap().batch_count_deducted = false;
    run(&mut a, &mut r, "event_restore", json!({"event_id":"e"})).unwrap();
    assert_eq!(r.batches["b"].total_pull_count, 36);
    assert!(
        run(
            &mut a,
            &mut r,
            "event_reorder",
            json!({"pool_id":"catalog:one","event_ids":["f","n"]})
        )
        .is_err()
    );
}

#[test]
fn record_import_requires_confirmation_and_binds_resolved_catalog() {
    let a = empty();
    let c = catalog();
    let mut v = json!({"account_id":"a","document":{"schema":"yuanhub.recruitment.import.v1","game":"如鸢","events":[{"event_id":digest::sync_id(&["e"]),"catalog_pool_id":"one","agent_id":"a","pull_span":25}],"batches":[{"batch_id":digest::sync_id(&["b"]),"catalog_pool_id":"one","total_pull_count":60}]}});
    let old = exchange::Backup::stored(a.clone(), vec![], vec![]);
    for confirmed in [false, true] {
        v["options"] = json!({"confirm_count_change":confirmed});
        let i = import::Input::parse(v.clone(), false).unwrap();
        let doc = i.resolve(&a, &c).unwrap();
        let mut p = import::plan(
            a.clone(),
            old.clone(),
            &doc,
            &c,
            &i,
            chrono::DateTime::UNIX_EPOCH,
        )
        .unwrap();
        assert_eq!(p.can_commit, confirmed);
        assert_eq!(p.preview["candidate_known_total"], 85);
        assert_eq!(p.preview["stats"]["added"], 2);
        assert_eq!(p.preview["items"][1]["display_name"], "池 · 甲 · 25 抽");
        p.stamp("import_1", NOW, true);
        assert_eq!(p.events[0].created_at, NOW);
        let mut changed = catalog();
        changed.pools["one"].revision += 1;
        assert_ne!(
            digest::command(&json!(doc)).unwrap(),
            digest::command(&json!(i.resolve(&a, &changed).unwrap())).unwrap()
        );
    }
    v["document"]["events"][0]["pull_span"] = json!(41);
    assert!(
        import::Input::parse(v, false)
            .unwrap()
            .resolve(&a, &c)
            .is_err()
    );
}
#[test]
fn backup_requires_explicit_nullable_fields_and_rejects_internal_metadata() {
    let mut a = empty();
    let mut r = Records::default();
    run(&mut a,&mut r,"batch_create",json!({"pool_id":"catalog:one","mode":"historical","total_pull_count":60,"batch_id":"b","entries":[{"agent_id":"a","event_id":"e","pull_span":24}]})).unwrap();
    let doc = exchange::Backup::hub(
        a.clone(),
        r.events.into_values().collect(),
        r.batches.into_values().collect(),
    )
    .unwrap();
    let value = json!(doc);
    assert_eq!(exchange::Backup::read(value.clone()).unwrap(), doc);
    for (path, key) in [
        ("", "current_pool_id"),
        ("/pools/0", "progress"),
        ("/events/0", "pull_span"),
        ("/events/0/agent_snapshot", "rarity"),
    ] {
        let mut v = value.clone();
        v.pointer_mut(path)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .remove(key);
        assert!(exchange::Backup::read(v).is_err())
    }
    let mut v = value.clone();
    v["events"][0]["batch_count_deducted"] = json!(true);
    assert!(exchange::Backup::read(v).is_err());
    let i = import::Input::parse(json!({"account_id":"a","document":value}), false).unwrap();
    let p = import::plan(
        a,
        doc.clone(),
        &doc,
        &catalog(),
        &i,
        chrono::DateTime::UNIX_EPOCH,
    )
    .unwrap();
    assert!(p.events.is_empty() && p.batches.is_empty());
    assert_eq!(p.preview["stats"]["duplicates"], 3);
}
