use super::*;

fn scan_catalog(data: &Value) -> Value {
    let categories: Vec<_> = array(&data["categories"])
        .iter()
        .map(|row| fields(row, "category_id name"))
        .collect();
    let entries: Vec<_> = array(&data["entries"])
        .iter()
        .filter(|row| categories.iter().any(|c| c["category_id"] == row["category_id"]))
        .map(|row| fields(row, "achievement_id category_id name condition target"))
        .collect();
    json!({
        "game":data["game"], "catalog_version":data["catalog_version"],
        "categories":categories, "entries":entries
    })
}

impl Catalogs {
    pub(in crate::catalogs) async fn public_scan_catalog(&self, game: &str) -> Result<Value> {
        Ok(scan_catalog(&self.player(game, false).await?))
    }

    // The connection determines the owner. The supplied account is only a guard
    // against a changed binding, never the selector for a write.
    pub(in crate::catalogs) async fn merge_achievement_scan(
        &self,
        user: &str,
        account: &str,
        body: Value,
    ) -> Result<Value> {
        only(&body, "account_id game records")?;
        let rows = body["records"]
            .as_array()
            .filter(|rows| (1..=5000).contains(&rows.len()))
            .ok_or_else(|| invalid("成就数量无效"))?;
        let mut tx = self.begin().await?;
        let owner = owner_filter(user, account);
        let bound = self
            .in_tx("sub_accounts", owner.clone(), &mut tx)
            .await?
            .ok_or_else(|| err(404, "account_not_found", "游戏账号不存在"))?;
        let game = match &bound["game"] {
            Value::Null => "代号鸢",
            Value::String(name) => name.as_str(),
            _ => return Err(storage()),
        };
        validate_game(game)?;
        if body["account_id"] != account || body["game"] != game {
            return Err(invalid("连接账号或游戏与扫描结果不一致"));
        }
        let mut current = self.archive_row(ACH, &owner, game, &mut tx).await?;
        let revision = rev(&current)?;
        let data = self.publication(game, false, true, &mut tx).await?;
        let entries = record_map(&data["entries"], "achievement_id");
        let mut records = record_map(&current["records"], "achievement_id");
        let receipt = merge_rows(
            rows,
            &entries,
            &mut records,
            revision.checked_add(1).ok_or_else(storage)?,
        )?;
        if receipt["updated"] != 0 {
            current["records"] = json!(records.into_values().collect::<Vec<_>>());
            current["version"] = json!(revision);
            if array(&current["records"]).len() > 5000 || tree_bytes(&current).len() > 15728640 {
                return Err(invalid("个人档案超过安全上限"));
            }
            self.fence(&owner, game, &mut tx).await?;
            self.versioned(ACH, "AchievementArchive", &current, owner, &mut tx)
                .await?;
        }
        tx.commit_transaction().await.map_err(mongo)?;
        let mut response = receipt;
        response["account_id"] = json!(account);
        Ok(response)
    }
}

fn merge_rows(
    rows: &[Value],
    entries: &IndexMap<String, Value>,
    records: &mut IndexMap<String, Value>,
    revision: i64,
) -> Result<Value> {
    let mut seen = HashSet::new();
    let mut conflicts = serde_json::Map::new();
    let mut revisions = serde_json::Map::new();
    let mut updated = 0usize;
    for input in rows {
        only(input, "achievement_id status progress review_status review_revision")?;
        let id = s(&input["achievement_id"]);
        let status = s(&input["status"]);
        if !valid_id(id, 100)
            || !seen.insert(id)
            || !matches!(status, "pending" | "incomplete" | "completed")
        {
            return Err(invalid("扫描编号或状态无效，或包含重复条目"));
        }
        let mut row = input.clone();
        let review = input.get("review_status").is_some() || input.get("review_revision").is_some();
        if review {
            if status != "incomplete"
                || input.get("progress").is_some()
                || !matches!(s(&input["review_status"]), "completed" | "abandoned")
                || input["review_revision"].as_i64().is_none_or(|n| n < 0)
            {
                return Err(invalid("核对状态或版本无效"));
            }
            row = json!({"achievement_id":id,"status":status});
        }
        let progress = input
            .get("progress")
            .map(|value| {
                value
                    .as_f64()
                    .filter(|n| (0.0..=9007199254740991.0).contains(n) && n.fract() == 0.0)
                    .ok_or_else(|| invalid("进度必须是非负安全整数"))
            })
            .transpose()?;
        // Old clients may still include gold-frame rows. Ignore status and progress.
        if status == "pending" {
            continue;
        }
        let Some(entry) = entries.get(id) else {
            conflicts.insert(id.to_owned(), json!("unknown"));
            continue;
        };
        let old = records.get(id);
        let saved = old.unwrap_or(&Value::Null);
        let invalid_target =
            progress.is_some_and(|n| entry["target"].as_f64().is_none_or(|target| n > target));
        if status != "completed" && invalid_target {
            conflicts.insert(id.to_owned(), json!("invalid_progress"));
            continue;
        }
        if review {
            if saved["status"] != input["review_status"]
                || saved["revision"] != input["review_revision"]
            {
                conflicts.insert(id.to_owned(), json!("review_changed"));
                continue;
            }
        } else if status != "completed"
            && old.is_some()
            && saved["status"] != status
            && (saved["status"] != "pending" || !saved["state_source"].is_null())
        {
            if matches!(s(&saved["status"]), "completed" | "abandoned")
                && saved["revision"].as_i64().is_some_and(|n| n >= 0)
            {
                revisions.insert(id.to_owned(), saved["revision"].clone());
            }
            conflicts.insert(id.to_owned(), saved["status"].clone());
            continue;
        }
        let regression = progress
            .zip(saved["progress"].as_f64())
            .is_some_and(|(n, previous)| n < previous);
        if invalid_target || regression {
            if status != "completed" {
                conflicts.insert(id.to_owned(), json!("progress_regression"));
                continue;
            }
            row.as_object_mut().ok_or_else(storage)?.remove("progress");
        }
        let (outcome, mut next) = patch(&row, old, entry, false, revision)?;
        if outcome != "same" {
            next["source"] = json!("maayuan");
            if saved["status"].as_str().unwrap_or("pending") != status {
                next["state_source"] = json!("maayuan");
            }
            if saved["progress"] != next["progress"] {
                next["progress_source"] = json!("maayuan");
            }
            records.insert(id.to_owned(), next);
            updated += 1;
        }
    }
    let mut result = json!({"updated":updated,"unchanged":rows.len()-updated-conflicts.len(),"conflicts":conflicts});
    if !revisions.is_empty() {
        result["review_revisions"] = Value::Object(revisions);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_catalog_excludes_extra_fields_and_disabled_categories() {
        let entry = json!({"achievement_id":"a","category_id":"c","name":"n","condition":"r","target":1});
        let mut extra = entry.clone();
        extra["rewards"] = json!([1]);
        let input = json!({"game":"如鸢","catalog_version":"v","legacy_rewards":{},
            "categories":[{"category_id":"c","name":"section","extra":true}],
            "entries":[extra,{"category_id":"disabled"}]});
        assert_eq!(scan_catalog(&input), json!({"game":"如鸢","catalog_version":"v",
            "categories":[{"category_id":"c","name":"section"}],"entries":[entry]}));
    }

    #[test]
    fn review_requires_matching_revision_and_status() {
        let entries = record_map(&json!([{"achievement_id":"x","target":10}]), "achievement_id");
        let mut saved = record_map(
            &json!([{"achievement_id":"x","status":"completed","completed_on":"2025-01-02",
                "favorite":true,"note":"keep","progress":8.0,"revision":2}]),
            "achievement_id",
        );
        let mut row = json!({"achievement_id":"x","status":"incomplete"});
        let mut submit = |input| merge_rows(&[input], &entries, &mut saved, 3);
        assert_eq!(submit(row.clone()).unwrap()["review_revisions"]["x"], 2);
        row["review_status"] = json!("completed");
        assert!(submit(row.clone()).is_err());
        row["review_revision"] = json!(1);
        assert_eq!(submit(row.clone()).unwrap()["conflicts"]["x"], "review_changed");
        row["review_revision"] = json!(2);
        assert_eq!(submit(row).unwrap()["updated"], 1);
        assert_eq!(saved["x"]["status"], "incomplete");
        assert!(saved["x"]["completed_on"].is_null());
        assert_eq!(saved["x"]["progress"], 8.0);
        assert_eq!(saved["x"]["note"], "keep");
        assert_eq!(saved["x"]["favorite"], true);
    }

    #[test]
    fn gold_frame_preserves_status_date_and_progress() {
        let entries = record_map(&json!([{"achievement_id":"x","target":10}]), "achievement_id");
        let mut saved = record_map(
            &json!([{"achievement_id":"x","status":"completed","completed_on":"2025-01-02",
                "favorite":true,"note":"keep","progress":8.0}]),
            "achievement_id",
        );
        let before = saved.clone();
        let rows = [json!({"achievement_id":"x","status":"pending","progress":10})];
        let result = merge_rows(&rows, &entries, &mut saved, 2).unwrap();
        assert_eq!(result, json!({"updated":0,"unchanged":1,"conflicts":{}}));
        assert_eq!(saved, before);
    }

    #[test]
    fn partial_scan_counts_each_id_and_preserves_omitted_records() {
        let entries = record_map(
            &json!([{"achievement_id":"x","target":10},{"achievement_id":"y"}]),
            "achievement_id",
        );
        let untouched =
            json!({"achievement_id":"z","status":"completed","completed_on":"2025-01-02"});
        let mut saved = record_map(&json!([untouched]), "achievement_id");
        let rows = [
            json!({"achievement_id":"x","status":"incomplete","progress":3}),
            json!({"achievement_id":"y","status":"pending"}),
            json!({"achievement_id":"unknown","status":"completed"}),
        ];
        let receipt = merge_rows(&rows, &entries, &mut saved, 1).unwrap();
        assert_eq!(
            receipt,
            json!({"updated":1,"unchanged":1,"conflicts":{"unknown":"unknown"}})
        );
        assert_eq!(saved["z"], untouched);
        assert_eq!(saved["x"]["progress_source"], "maayuan");
        assert_eq!(
            merge_rows(&rows, &entries, &mut saved, 2).unwrap()["updated"],
            0
        );
    }

    #[test]
    fn rejects_duplicate_ids_abandonment_and_personal_fields() {
        let entries = record_map(&json!([{"achievement_id":"x"}]), "achievement_id");
        let row = json!({"achievement_id":"x","status":"completed"});
        let duplicate = [row.clone(), row.clone()];
        assert!(merge_rows(&duplicate, &entries, &mut IndexMap::new(), 1).is_err());
        for (key, value) in [
            ("status", json!("abandoned")),
            ("unclaimed", json!("true")),
            ("progress", Value::Null),
            ("favorite", json!(true)),
            ("completed_on", json!("2025-01-02")),
            ("note", json!("text")),
        ] {
            let mut invalid = row.clone();
            invalid[key] = value;
            assert!(merge_rows(&[invalid], &entries, &mut IndexMap::new(), 1).is_err());
        }
    }

    #[test]
    fn progress_conflicts_and_completion_follow_the_same_precedence_as_kotlin() {
        let entries = record_map(
            &json!([{"achievement_id":"x","target":10}]),
            "achievement_id",
        );
        let mut saved = record_map(
            &json!([{"achievement_id":"x","status":"incomplete","progress":8.0,"favorite":false,"note":""}]),
            "achievement_id",
        );
        for (status, progress, reason) in [
            ("incomplete", 11, "invalid_progress"),
            ("incomplete", 5, "progress_regression"),
        ] {
            let rows = [json!({"achievement_id":"x","status":status,"progress":progress})];
            let result = merge_rows(&rows, &entries, &mut saved, 2).unwrap();
            assert_eq!(result["conflicts"]["x"], reason);
            assert_eq!(result["updated"], 0);
        }
        let rows = [json!({"achievement_id":"x","status":"completed","progress":11})];
        assert_eq!(
            merge_rows(&rows, &entries, &mut saved, 2).unwrap()["updated"],
            1
        );
        assert_eq!(saved["x"]["progress"], 8.0);
        assert_eq!(saved["x"]["state_source"], "maayuan");
    }

    #[test]
    fn protect_personal_fields_and_repeat_safely() {
        let entries = record_map(
            &json!([{"achievement_id":"x","target":10}]),
            "achievement_id",
        );
        let mut saved = record_map(
            &json!([{"achievement_id":"x","status":"abandoned","note":"keep","favorite":true}]),
            "achievement_id",
        );
        let mut rows = [json!({"achievement_id":"x","status":"incomplete"})];
        let first = merge_rows(&rows, &entries, &mut saved, 2).unwrap();
        assert_eq!(first["conflicts"]["x"], "abandoned");
        rows[0]["status"] = json!("completed");
        assert_eq!(
            merge_rows(&rows, &entries, &mut saved, 2).unwrap()["updated"],
            1
        );
        assert_eq!(saved["x"]["status"], "completed");
        assert_eq!(saved["x"]["note"], "keep");
        assert_eq!(saved["x"]["favorite"], true);
        assert_eq!(
            merge_rows(&rows, &entries, &mut saved, 3).unwrap()["updated"],
            0
        );
        rows[0]["note"] = json!("");
        assert!(merge_rows(&rows, &entries, &mut saved, 3).is_err());
    }
}
