use super::*;
fn pair() -> Pair {
    let replica = sync_id(&["replica"]);
    Pair {
        pair_id: sync_id(&["pair"]),
        user_id: "u".into(),
        account_id: "a".into(),
        connection_id: "c".into(),
        game: "如鸢".into(),
        archive_epoch: "epoch".into(),
        binding_epoch: sync_id(&["epoch", &replica, "archive"]),
        local_archive_id: "archive".into(),
        replica_id: replica,
        request_id: sync_id(&["request"]),
        request_hash: "hash".into(),
        slot: 0,
        base_generation: 0,
        pending_request_id: None,
        confirmed_revision: None,
        confirmed_digest: None,
        preview_version: 0,
    }
}
fn archive() -> Archive {
    serde_json::from_value(json!({"account_id":"a","game_snapshot":"如鸢","archive_revision":1,"pools":[{"pool_id":"p","snapshot":{"name":"池","game":"如鸢","catalog_pool_id":"catalog"},"progress":10}]})).unwrap()
}
fn directory() -> Catalog {
    Catalog::new(
        vec![
            serde_json::from_value(json!({"pool_id":"catalog","game":"如鸢","name":"池"})).unwrap(),
        ],
        vec![
            serde_json::from_value(
                json!({"operator_id":"a","games":["如鸢"],"name":"甲","rarity":5}),
            )
            .unwrap(),
        ],
    )
}
fn docs() -> (Backup, Backup) {
    let before = Backup::hub(archive(), vec![], vec![]).unwrap();
    let mut after = before.clone();
    after.pools[0].progress = Some(3);
    after.events.push(serde_json::from_value(json!({"event_id":"e","pool_id":"p","pool_snapshot":after.pools[0].snapshot,"agent_snapshot":{"agent_id":"a","name":"甲"},"pull_span":25,"sort_order":1,"created_at":epoch(),"updated_at":epoch()})).unwrap());
    (before, after)
}
fn phone(p: &Pair, doc: &Backup, dir: &str, ids: Vec<String>) -> Phone {
    let text = digest::string(doc).unwrap();
    let i = SyncInput {
        protocol: PROTOCOL.into(),
        request_id: sync_id(&["preview"]),
        expected_account_id: p.account_id.clone(),
        game: p.game.clone(),
        local_archive_id: p.local_archive_id.clone(),
        replica_id: p.replica_id.clone(),
        local_revision: 1,
        local_digest: digest::raw(&text),
        format: SCHEMA.into(),
        document: Some(text),
        legacy_payload: None,
        pair_id: Some(p.pair_id.clone()),
        binding_epoch: Some(p.binding_epoch.clone()),
        direction: Some(dir.into()),
        selection_ids: ids,
        preview_id: Some(sync_id(&["old"])),
    };
    Phone::read(i, false).unwrap()
}
fn bases(p: &Pair, doc: &Backup) -> Vec<Base> {
    Facts::simple(doc)
        .unwrap()
        .values
        .into_iter()
        .map(|((kind, k), f)| Base {
            id: sync_id(&[&p.pair_id, &kind, &k]),
            pair_id: p.pair_id.clone(),
            object_type: kind,
            object_key: k.clone(),
            local_key: k,
            common_json: digest::string(&f).unwrap(),
            alias_only: false,
            local_tombstone: None,
            hub_tombstone: None,
            deducted: None,
        })
        .collect()
}
fn calculate(
    p: &Pair,
    input: &Phone,
    hub: &Backup,
    b: &[Base],
    actions_list: &str,
) -> Result<Calculation> {
    Context {
        pair: p,
        phone: input,
        hub,
        bases: b,
        enabled: &actions(actions_list).unwrap(),
        archive: &archive(),
    }
    .calculate(directory(), None)
}
fn commit(p: &Pair, input: &Phone, calc: &Calculation) -> Commit {
    Commit {
        protocol: PROTOCOL.into(),
        request_id: sync_id(&["commit"]),
        pair_id: p.pair_id.clone(),
        binding_epoch: p.binding_epoch.clone(),
        preview_id: sync_id(&["stored"]),
        plan_hash: calc.hash.clone(),
        expected_base_generation: p.base_generation,
        expected_hub_revision: 1,
        local_revision: 1,
        local_digest: input.input.local_digest.clone(),
    }
}
#[test]
fn gold_order_progress_replay_and_both_history_formats() {
    let (hub, local) = docs();
    let p = pair();
    let b = bases(&p, &hub);
    for mode in [ACTIONS, "none"] {
        let input = phone(&p, &local, "upload", vec![]);
        let calc = calculate(&p, &input, &hub, &b, mode).unwrap();
        assert_eq!(calc.plan.groups.len(), 1);
        let g = &calc.plan.groups[0];
        assert_eq!(g.delta, Some(18));
        assert_eq!(g.status, "proposed");
        let selected = sync_id(&[&g.group_id, "apply"]);
        let input = phone(&p, &local, "upload", vec![selected]);
        let calc = calculate(&p, &input, &hub, &b, mode).unwrap();
        assert_eq!(calc.plan.after, 28);
        let request = commit(&p, &input, &calc);
        let mut v = json!(calc.plan);
        v.as_object_mut().unwrap().append(json!({"direction":"upload","local_digest":input.input.local_digest,"local_revision":1,"plan_hash":calc.hash,"base_generation":0,"hub_revision":1,"can_commit":true}).as_object_mut().unwrap());
        let stored = Preview {
            preview_id: request.preview_id.clone(),
            user_id: "u".into(),
            account_id: "a".into(),
            pair_id: p.pair_id.clone(),
            request_id: input.input.request_id.clone(),
            request_hash: digest::sync(&input.input).unwrap(),
            slot: 0,
            frozen_input: input.raw().into(),
            response_json: digest::string(&v).unwrap(),
            expires_at: DateTime::UNIX_EPOCH + chrono::Duration::seconds(600),
        };
        let replay = request.rebuild(&p, &stored, &v).unwrap();
        assert_eq!(
            calc.hash,
            calculate(&p, &replay, &hub, &b, mode).unwrap().hash
        );
        let t = DateTime::UNIX_EPOCH + chrono::Duration::seconds(500);
        let applied = calc.apply(&p, &request, t).unwrap();
        assert_eq!(applied.ticket.status, "COMMITTED");
        assert_eq!(applied.ticket.base_generation, 1);
        assert_eq!(
            applied.history.after_digest,
            digest::raw(&digest::string(&applied.after).unwrap())
        );
        let undo = applied.history.prepare(&applied.after, 2, t).unwrap();
        assert_eq!(undo.after.total(), 10);
        assert!(undo.after.events[0].deleted_at.is_some());
        assert_eq!(undo.groups[0].delta, Some(-18));
        let mut tampered = applied.after.clone();
        tampered.events[0].note = Some("修改".into());
        assert!(applied.history.prepare(&tampered, 2, t).is_err());
        assert!(
            applied
                .history
                .window(t + chrono::Duration::days(7))
                .is_err()
        );
    }
}
#[test]
fn pending_candidate_ack_and_stale_binding() {
    let (local, hub) = docs();
    let mut p = pair();
    let b = bases(&p, &local);
    let id = sync_id(&[&p.pair_id, "catalog", "history"]);
    let input = phone(&p, &local, "download", vec![sync_id(&[&id, "apply"])]);
    let calc = calculate(&p, &input, &hub, &b, ACTIONS).unwrap();
    let request = commit(&p, &input, &calc);
    let c = calc.candidate.unwrap();
    let mut r = Ticket::new(&p, &request, "download", &calc.plan, c.ids.clone()).unwrap();
    let mut frozen = r.freeze(c, DateTime::UNIX_EPOCH).unwrap();
    r.verify(&frozen).unwrap();
    let delta: Vec<Base> = serde_json::from_str(&frozen.base_delta_json).unwrap();
    assert!(delta.iter().all(|x| x.pair_id == p.pair_id));
    assert!(
        r.check_result(&frozen.result_id, frozen.expires_at)
            .is_err()
    );
    frozen.document.push(' ');
    assert!(r.verify(&frozen).is_err());
    p.pending_request_id = Some(r.request_id.clone());
    let mut ack = Ack {
        protocol: PROTOCOL.into(),
        request_id: r.request_id.clone(),
        pair_id: p.pair_id.clone(),
        binding_epoch: p.binding_epoch.clone(),
        result_id: frozen.result_id,
        result_digest: r.result_digest.clone().unwrap(),
        outcome: "applied".into(),
        applied_local_revision: Some(2),
    };
    assert!(!r.retry_ack(&p, &ack).unwrap());
    r.acknowledge(&ack, &delta).unwrap();
    assert!(r.retry_ack(&p, &ack).unwrap());
    assert_eq!(r.base_generation, 1);
    ack.applied_local_revision = Some(3);
    assert!(r.retry_ack(&p, &ack).is_err());
    p.confirmed_revision = Some(1);
    p.confirmed_digest = Some("changed".into());
    assert!(calculate(&p, &input, &hub, &b, ACTIONS).is_err());
}
#[test]
fn strict_sync_bodies_and_plan_bytes() {
    assert!(tree(br#"{"id":1,"id":2}"#).is_err());
    assert!(tree(b"{}{}").is_err());
    let fact = Fact {
        catalog_pool_id: Some("p".into()),
        agent_id: Some("a".into()),
        rarity: Some(5),
        deleted: Some(false),
        ..Default::default()
    };
    assert_eq!(
        digest::string(&fact).unwrap(),
        r#"{"catalog_pool_id":"p","agent_id":"a","rarity":5,"deleted":false}"#
    );
    let g = Group {
        group_id: "g".into(),
        status: "pending",
        ..Default::default()
    };
    let plan = Plan {
        before: 0,
        after: 0,
        local_total: 0,
        hub_total: 0,
        pending_counts: IndexMap::from([("pending".into(), 1)]),
        groups: vec![g],
        normalized_document: None,
        legacy_hints: vec![],
    };
    let expected = r#"["binding",{"before":0,"after":0,"local_total":0,"hub_total":0,"pending_counts":{"pending":1},"groups":[{"group_id":"g","catalog_pool_id":null,"pool_name":null,"local_pool_id":null,"hub_pool_id":null,"status":"pending","risks":[],"rows":[],"options":[],"selected_id":null,"delta":null,"actions":[],"result_order":null,"result_progress":null}],"normalized_document":null,"legacy_hints":[]},null,null]"#;
    assert_eq!(
        digest::plan("binding", &plan, None, None::<&Value>).unwrap(),
        digest::raw(expected)
    );
}

#[test]
fn alias_confirmation_preserves_revision_and_next_edit_uses_hub_id() {
    let (_, hub) = docs();
    let p = pair();
    let mut local = hub.clone();
    local.events[0].event_id = "phone".into();
    let id = sync_id(&[&p.pair_id, "catalog", "history"]);
    let input = phone(&p, &local, "upload", vec![sync_id(&[&id, "same"])]);
    let calc = calculate(&p, &input, &hub, &[], ACTIONS).unwrap();
    let request = commit(&p, &input, &calc);
    let applied = calc.apply(&p, &request, DateTime::UNIX_EPOCH).unwrap();
    assert_eq!(applied.after, hub);
    assert_eq!(applied.bases.len(), 1);
    assert_eq!(applied.bases[0].local_key, "phone");
    assert_eq!(applied.bases[0].object_key, "e");
    local.events[0].note = Some("更新".into());
    let edit = sync_id(&[&p.pair_id, "catalog", "event:e"]);
    let input = phone(&p, &local, "upload", vec![sync_id(&[&edit, "apply"])]);
    let result = calculate(&p, &input, &hub, &applied.bases, ACTIONS)
        .unwrap()
        .merged
        .unwrap();
    assert_eq!(result.after.events.len(), 1);
    assert_eq!(result.after.events[0].event_id, "e");
    assert_eq!(result.after.events[0].note, local.events[0].note);
}
#[test]
fn batch_delete_restore_binds_tombstone_and_deduction() {
    let (_, mut hub) = docs();
    let p = pair();
    hub.events[0].batch_id = Some("b".into());
    hub.batches.push(
        serde_json::from_value(
            json!({"batch_id":"b","pool_id":"p","total_pull_count":40,"created_at":epoch()}),
        )
        .unwrap(),
    );
    let mut local = hub.clone();
    local.events[0].deleted_at = Some(epoch());
    local.events[0].deleted_revision = Some(1);
    local.batches[0].total_pull_count = 15;
    let id = sync_id(&[&p.pair_id, "catalog", "history"]);
    let choice = sync_id(&[&id, "apply"]);
    let input = phone(&p, &local, "upload", vec![choice.clone()]);
    let calc = calculate(&p, &input, &hub, &bases(&p, &hub), ACTIONS).unwrap();
    let request = commit(&p, &input, &calc);
    let applied = calc
        .apply(
            &p,
            &request,
            DateTime::UNIX_EPOCH + chrono::Duration::seconds(10),
        )
        .unwrap();
    assert!(applied.after.events[0].batch_count_deducted);
    let restored = applied
        .history
        .prepare(
            &applied.after,
            2,
            DateTime::UNIX_EPOCH + chrono::Duration::seconds(12),
        )
        .unwrap();
    assert_eq!(restored.after.batches, hub.batches);
    assert_eq!(restored.after.events, hub.events);
    let input = phone(&p, &hub, "upload", vec![choice]);
    let calc = calculate(&p, &input, &applied.after, &applied.bases, ACTIONS).unwrap();
    assert_eq!(calc.merged.unwrap().after.batches, hub.batches);
    let mut changed = applied.after;
    changed.events[0].deleted_at = Some(epoch());
    assert!(
        calculate(&p, &input, &changed, &applied.bases, ACTIONS)
            .unwrap()
            .merged
            .is_none()
    );
    changed.events[0].batch_count_deducted = false;
    assert!(
        applied
            .history
            .prepare(&changed, 2, DateTime::UNIX_EPOCH)
            .is_err()
    );
}
