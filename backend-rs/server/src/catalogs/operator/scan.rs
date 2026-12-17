use super::*;
impl Catalogs {
    pub(super) async fn queue_scan(
        &self,
        c: &Command,
        connection: &str,
        document: &Value,
        record: &Value,
        items: &[Value],
        tx: &mut Tx,
    ) -> Result<()> {
        let reviews = self.rows(REVIEWS);
        for item in items {
            let mut q = owner_filter(&c.user, &c.account);
            let id = s(&item["operator_id"]);
            q.insert("operatorId", id);
            let rid = s(&record["record_id"]);
            let mut exact = q.clone();
            exact.insert("recordId", rid);
            match s(&item["status"]) {
                "review" | "rejected" => {
                    let Some(entry) = array(&record["entries"])
                        .iter()
                        .find(|e| e["operator_id"] == id)
                    else {
                        continue;
                    };
                    let mut entry = entry.clone();
                    if array(&item["warnings"])
                        .iter()
                        .any(|w| w["code"] == "disc_alignment_requires_review")
                    {
                        entry["section_status"]["disc_loadouts"] = json!("review")
                    }
                    let mut single = record.clone();
                    single["entries"] = json!([entry]);
                    let mut data = document.clone();
                    data["records"] = json!([single]);
                    let mut row = write(
                        &fields(item, "status warnings blocking_errors"),
                        "OperatorScanReview",
                    )?;
                    row.extend(doc!{"userId":&c.user,"accountId":&c.account,"operatorId":id,"recordId":rid,"document":data.to_string(),"updatedAt":DateTime::now(),"channel":"openapi","connectionId":connection});
                    if let Some(ua) = &c.user_agent {
                        row.insert("userAgent", ua);
                    }
                    for (from, to) in [("platform", "producerName"), ("version", "producerVersion")]
                    {
                        if let Some(v) = document["producer"][from].as_str() {
                            row.insert(to, v.trim().chars().take(64).collect::<String>());
                        }
                    }
                    // Replace only the selected operator within this transaction's snapshot.
                    if let Some(old) = reviews
                        .find_one(exact.clone())
                        .session(&mut *tx)
                        .await
                        .map_err(mongo)?
                    {
                        exact.insert("_id", old.get("_id").ok_or_else(storage)?.clone());
                        if reviews
                            .replace_one(exact, row)
                            .session(&mut *tx)
                            .await
                            .map_err(mongo)?
                            .matched_count
                            != 1
                        {
                            return Err(storage());
                        }
                    } else {
                        reviews
                            .insert_one(row)
                            .session(&mut *tx)
                            .await
                            .map_err(mongo)?;
                    }
                    q.insert("recordId", doc! {"$ne":rid});
                    reviews
                        .delete_many(q)
                        .session(&mut *tx)
                        .await
                        .map_err(mongo)?;
                }
                "accepted" | "partial" => {
                    reviews
                        .delete_many(exact)
                        .session(&mut *tx)
                        .await
                        .map_err(mongo)?;
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub(super) async fn scan_events(&self, c: &Command, items: &[Value]) {
        for v in items {
            let id = Uuid::new_v4().to_string();
            let event = json!({"event_id":id,"account_id":c.account,"operator_id":v["operator_id"],"record_id":v["record_id"],"status":v["status"],"revision":v["revision"],"stale":v["stale"],"observed_status":v["observed_status"],"warnings":v["warnings"],"blocking_errors":v["blocking_errors"],"occurred_at":chrono::Utc::now()});
            self.accounts
                .publish(&c.user, &c.account, "operator_scan_import", &id, event)
                .await;
        }
    }
}
