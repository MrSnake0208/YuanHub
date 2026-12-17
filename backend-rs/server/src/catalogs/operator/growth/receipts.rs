use super::*;
pub(super) fn optional_time(row: &Document, k: &str) -> Result<Option<Time>> {
    match row.get(k) {
        Some(Bson::DateTime(t)) => Ok(Some(
            Time::from_timestamp_millis(t.timestamp_millis()).ok_or_else(storage)?,
        )),
        None | Some(Bson::Null) => Ok(None),
        _ => Err(storage()),
    }
}
pub(super) fn undone(row: &Document) -> Result<bool> {
    Ok(optional_time(row, "undoneAt")?.is_some())
}
pub(super) fn verify_game(row: &Document, reset: bool, game: &str) -> Result<()> {
    if reset {
        if row.get_str("game").map_err(discard)? != game {
            return Err(reset::missing());
        }
    } else if let Some(value) = row.get("undoSnapshot").filter(|v| !matches!(v, Bson::Null))
        && value.as_document().and_then(|d| d.get_str("game").ok()) != Some(game)
    {
        return Err(upgrade_missing());
    }
    Ok(())
}
pub(super) fn amounts(row: &Document) -> Result<Amounts> {
    row.get_document("refunds")
        .map_err(discard)?
        .iter()
        .map(|(k, v)| {
            records::path(k)?;
            Ok((
                k.clone(),
                v.as_i64()
                    .or_else(|| v.as_i32().map(i64::from))
                    .ok_or_else(storage)?,
            ))
        })
        .collect()
}
pub(super) fn read_group(row: &Document, key: &str) -> Result<reset::Group> {
    let mut out = reset::Group::new();
    for (id, g) in row.get_document(key).map_err(discard)? {
        records::path(id)?;
        let value = read(g.as_document().ok_or_else(storage)?.clone())?;
        out.insert(id.clone(), serde_json::from_value(value).map_err(discard)?);
    }
    Ok(out)
}
pub(super) fn group_doc(group: &reset::Group) -> Result<Document> {
    let mut doc = Document::new();
    for (id, g) in group {
        records::path(id)?;
        let mut d = write(&json!(g), "ResetGrowth")?;
        d.remove("_class");
        doc.insert(id, d);
    }
    Ok(doc)
}
pub(super) fn reset_response(row: &Document) -> Result<Value> {
    Ok(
        json!({"id":row.get_str("_id").map_err(discard)?,"account_id":row.get_str("accountId").map_err(discard)?,
        "game":row.get_str("game").map_err(discard)?,"operator_id":row.get_str("operatorId").map_err(discard)?,
        "before":read_group(row,"before")?,"after":read_group(row,"after")?,"refunds":amounts(row)?,
        "created_at":optional_time(row,"createdAt")?.ok_or_else(storage)?,"undone_at":optional_time(row,"undoneAt")?}),
    )
}
pub(super) fn consumed(row: &Document) -> Result<Vec<upgrade::Consumed>> {
    let mut seen = HashSet::new();
    let mut rows = vec![];
    for value in row.get_array("consumed").map_err(discard)? {
        let d = value.as_document().ok_or_else(storage)?;
        let v: upgrade::Consumed = serde_json::from_value(read(d.clone())?).map_err(discard)?;
        if !matches!(v.entity_type.as_str(), "item" | "agent")
            || v.count <= 0
            || v.balance_after < 0
            || !seen.insert((v.entity_type.clone(), v.id.clone()))
        {
            return Err(storage());
        }
        rows.push(v)
    }
    Ok(rows)
}
pub(super) fn upgrade_response(row: &Document) -> Result<Value> {
    let mut copy = row.clone();
    copy.remove("undoSnapshot");
    let v = read(copy)?;
    let mut op = json!({"id":v["operator_id"],"level":v["operator_level"],"elite":v["operator_elite"],"star_level":v["operator_star_level"],"revision":v["operator_revision"],"huaji":rules::huaji(&v["operator_huaji"]),"level_breakthrough_stage":v["operator_level_breakthrough_stage"]});
    op["level_breakthrough_stage"] = current::stage(&op);
    Ok(
        json!({"transaction_id":v["id"],"operator":op,"consumed":consumed(row)?,"inventory_revision":v["inventory_revision"],"created_at":v["created_at"]}),
    )
}
impl Catalogs {
    pub(super) async fn undo_response(&self, row: &Document, tx: &mut Tx) -> Result<Value> {
        let id = row.get_str("operatorId").map_err(discard)?;
        let cat = self
            .in_tx(CATALOG, doc! {"operatorId":id}, tx)
            .await?
            .unwrap_or_default();
        Ok(
            json!({"transaction_id":row.get_str("_id").map_err(discard)?,"operator_id":id,"operator_name":cat["name"],"consumed":consumed(row)?,"undone_at":optional_time(row,"undoneAt")?}),
        )
    }
    pub(super) async fn mark_undone(
        &self,
        c: &Command,
        now: Time,
        tx: &mut Tx,
    ) -> Result<Document> {
        let mut q = owner(c);
        q.extend(doc! {"_id":&c.id,"undoneAt":Bson::Null});
        self.rows(if c.op.reset() { RESETS } else { UPGRADES })
            .find_one_and_update(q, doc! {"$set":{"undoneAt":date(now)}})
            .return_document(ReturnDocument::After)
            .session(tx)
            .await
            .map_err(mongo)?
            .ok_or_else(|| err(409, "conflict", "数据已变化"))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reset_wire_hides_private_fields_and_preserves_ids() {
        let now = time();
        let group = reset::group(
            &json!({"char_A_b":{"level":60,"elite":3,"revision":7}}),
            Some(now),
        )
        .unwrap();
        let d = group_doc(&group).unwrap();
        assert_eq!(
            d.get_document("char_A_b")
                .unwrap()
                .get_i64("revision")
                .unwrap(),
            7
        );
        let mut row = doc! {"_id":"r","operatorId":"char_A_b","userId":"u","accountId":"a","game":"如鸢","idempotencyKey":"k","before":&d,"after":&d,"refunds":{"x":1_i64},"inventoryBaselines":{"x":date(now)},"createdAt":date(now)};
        let v = reset_response(&row).unwrap();
        assert_eq!(v["before"]["char_A_b"]["baseline_at"], json!(now));
        assert!(
            v.get("user_id").is_none()
                && v.get("inventory_baselines").is_none()
                && v.get("idempotency_key").is_none()
        );
        assert!(!undone(&row).unwrap());
        row.insert("undoneAt", date(now));
        assert!(undone(&row).unwrap());
        assert_eq!(reset_response(&row).unwrap()["undone_at"], json!(now));
        assert!(verify_game(&row, true, "代号鸢").is_err());
    }
    #[test]
    fn nested_consumption_id_and_legacy_stage() {
        let row = doc! {"_id":"upgrade_a","operatorId":"a","operatorLevel":41,"operatorElite":5,"operatorStarLevel":3,"operatorRevision":4_i64,"inventoryRevision":7_i64,"createdAt":date(time()),"consumed":[{"entityType":"agent","_id":"char_A","count":2_i64,"balanceAfter":0_i64}]};
        let v = upgrade_response(&row).unwrap();
        assert_eq!(v["operator"]["level_breakthrough_stage"], 4);
        assert_eq!(v["consumed"][0]["id"], "char_A");
        assert!(v.get("undo_snapshot").is_none());
    }
}
