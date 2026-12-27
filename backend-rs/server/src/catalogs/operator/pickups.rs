use super::super::inventory::LOG;
use super::*;
use heart_pickup::{Facts, Level, Observation, Scan, Settings, business_day, conflict};
use mongodb::bson::{deserialize_from_document, serialize_to_document};
use std::collections::BTreeMap;
use yuanhub_application::{
    catalogs::instant,
    inventory::{Stock, Time},
};

type Batch = BTreeMap<String, Facts>;
type Changes = BTreeMap<String, AfterScan>;

#[derive(serde::Serialize)]
struct AfterScan {
    date: chrono::NaiveDate,
    holding: i64,
    gains: BTreeMap<chrono::NaiveDate, i64>,
}

impl Catalogs {
    pub(super) async fn heart_pickups(&self, c: &Command) -> Result<Value> {
        let (user, account) = (&c.user, &c.account);
        let saving = c.op == PutHeartPickup;
        let mut tx = if saving {
            self.begin().await?
        } else {
            self.db
                .client()
                .start_session()
                .snapshot(true)
                .await
                .map_err(mongo)?
        };
        let game = self.account(user, account, Some(&mut tx)).await?;
        if !game_ok(&game) || c.game.as_ref() != Some(&game) {
            return Err(err(
                422,
                "account_game_mismatch",
                "game must match the account game",
            ));
        }
        // 与子账号一起备份和清理。游戏名只取经过校验的所属游戏。
        let key = format!("heartPickup.{game}");
        let mut owner = owner_filter(user, account);
        let row = self
            .rows("sub_accounts")
            .find_one(owner.clone())
            .projection(doc! {&key:1})
            .session(&mut tx)
            .await
            .map_err(mongo)?
            .ok_or_else(storage)?;
        let mut settings: Settings = match row
            .get_document("heartPickup")
            .ok()
            .and_then(|d| d.get(&game))
        {
            None => Settings::default(),
            Some(Bson::Document(d)) => deserialize_from_document(d.clone()).map_err(discard)?,
            _ => return Err(storage()),
        };
        let now = chrono::Utc::now();
        let today = business_day(now);
        let (mut facts, after_scan) = self.pickup_facts(c, &game, now, &mut tx).await?;
        let (catalog, archive, events, batches) = self
            .pickup_recruitment(user, account, &game, &mut tx)
            .await?;
        let choices = heart_pickup::project(&mut facts, &game, &catalog, &archive, events, batches, today);
        let basis = |id: &str, f: &Facts| -> Result<String> {
            let bytes =
                serde_json::to_vec(&(user, account, &game, id, archive.archive_revision, f))
                    .map_err(discard)?;
            Ok(files::digest(&bytes))
        };
        if saving {
            let revision = settings.revision;
            settings.change(&c.body, &facts, today, basis)?;
            owner.insert(
                format!("{key}.revision"),
                if revision == 0 {
                    Bson::Null
                } else {
                    Bson::Int64(revision)
                },
            );
            owner.insert(
                "game",
                if game == "代号鸢" {
                    Bson::Document(doc! {"$in":[&game,null]})
                } else {
                    Bson::String(game.clone())
                },
            );
            let update = doc! {"$set":{&key:serialize_to_document(&settings).map_err(discard)?}};
            let write = async {
                if self
                    .rows("sub_accounts")
                    .update_one(owner, update)
                    .session(&mut tx)
                    .await
                    .map_err(mongo)?
                    .matched_count
                    != 1
                {
                    return Err(conflict());
                }
                tx.commit_transaction().await.map_err(mongo)
            }
            .await;
            write.map_err(|e| if e.0 == 409 { conflict() } else { e })?;
            self.operator_event(
                c,
                "operator_heart_pickup",
                json!({"revision":settings.revision,"game":game}),
            )
            .await;
        }
        let mut items = json!({});
        for (id, f) in &facts {
            let review = settings.reviews.get(id);
            // 暂时没有盘点的已领记录也要随全量名单送回。
            let skip = f.scans.is_empty()
                || (f.current.is_none()
                    && f.levels.is_empty()
                    && f.gains.is_empty()
                    && (!f.unowned || f.rewards.is_empty())
                    && !f.scans.iter().any(|s| s.explicit));
            if skip && !review.is_some_and(|r| r.rumor) {
                continue;
            }
            let mut summary = f.summary(review, settings.join_date, today);
            summary["basis"] = json!(basis(id, f)?);
            items[id] = summary;
        }
        Ok(
            json!({"account_id":account,"game":game,"today":today,"revision":settings.revision,
            "join_date":settings.join_date,"rumor_set":settings.rumor_set,"items":items,
            "after_scan":after_scan,"unclaimed_choices":choices}),
        )
    }

    async fn pickup_facts(&self, c: &Command, game: &str, now: Time, tx: &mut Tx) -> Result<(Batch, Changes)> {
        let (user, account) = (&c.user, &c.account);
        let scoped = |extra: Document| {
            let mut q = owner_filter(user, account);
            q.extend(extra);
            q
        };
        let mut facts = Batch::new();
        let mut catalog = HashMap::new();
        let current = records::select(
            self.current_rows(user, account, Some(game), tx).await?,
            Some(game),
        )?;
        let mut cursor = self
            .rows(CATALOG)
            .find(doc! {"games":game,"rarity":5,"spOf":null})
            .projection(doc! {"operatorId":1,"rarity":1,"spOf":1})
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        while let Some(d) = cursor.next(&mut *tx).await {
            let cat = read(d.map_err(mongo)?)?;
            let id = s(&cat["operator_id"]).to_owned();
            if !safe_id(&id) || !awakening(&cat) || !cat["sp_of"].is_null() {
                continue;
            }
            let level = current
                .first()
                .and_then(|r| Level::read(&r["entries"][&id], &cat));
            facts.insert(
                id.clone(),
                Facts {
                    current: level,
                    ..Facts::default()
                },
            );
            catalog.insert(id, cat);
        }
        if let Some(row) = current.first() {
            heart_pickup::mark_unowned(&mut facts, &row["entries"]);
        }
        let mut rows = self
            .rows(HEARTS)
            .find(scoped(doc! {}))
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        while let Some(d) = rows.next(&mut *tx).await {
            let v = read(d.map_err(mongo)?)?;
            if let Some(f) = facts.get_mut(s(&v["operator_id"])) {
                f.target = Level::new(
                    v["target_stage"].as_i64().ok_or_else(storage)?,
                    Some(v["awakening"] == true),
                );
            }
        }
        let stock = self
            .load_stock(user, account, "agent", tx)
            .await
            .map_err(discard)?;
        let mut movements = HashMap::new();
        let mut after_scan = Changes::new();
        let earliest = stock.full.or_else(|| {
            stock.entries.values().filter_map(|b| b.listed_baseline_at).min()
        }).unwrap_or(now);
        let mut latest = None;
        let mut rows = self.rows(LOG).find(scoped(doc!{
            "entityType":"agent","stockEffect":{"$in":["applied",null]},"effectiveAt":{"$lte":DateTime::from_millis(now.timestamp_millis())},
            "$or":[{"recordType":{"$in":["stock_snapshot","consumption_delta","resource_delta"]}},
                {"recordType":"reward_delta","effectiveAt":{"$gt":DateTime::from_millis(earliest.timestamp_millis())}}]
        })).projection(doc!{"recordType":1,"recordId":1,"effectiveAt":1,"snapshotScope":1,"transactionId":1,
            "acquisitionChannel":1,"entries.id":1,"entries.count":1})
            .sort(doc!{"effectiveAt":1,"resourceRevision":1,"_id":1}).session(&mut *tx).await.map_err(mongo)?;
        while let Some(d) = rows.next(&mut *tx).await {
            let v = read(d.map_err(mongo)?)?;
            let at = instant(&v["effective_at"])?;
            if v["record_type"] == "stock_snapshot" {
                add_scan(&mut facts, &stock, &v, at)?;
                // 单独补填心纸不代表其余密探漏扫。
                if v["snapshot_scope"] != "listed" || v["acquisition_channel"] != "手动调整" {
                    latest = Some(at);
                }
            } else {
                add_change(&mut after_scan, &mut facts, &stock, &v, at)?;
                if v["record_type"] != "reward_delta" && let Some(id) = v["transaction_id"].as_str() {
                    movements.insert((id.to_owned(), v["record_type"] == "resource_delta"), v);
                }
            }
        }
        for (id, f) in &mut facts {
            if let Some(last) = f.scans.last()
                && let Some(t) = latest.filter(|t| *t > last.at)
            {
                f.missed = Some(business_day(t));
            }
            if f.scans.last().map(|s| s.at) != stock.baseline("agent", id) {
                f.scans.clear();
            }
        }
        let games = doc! {"$in":[game,"universal","*"]};
        let mut rows = self
            .rows(RECORDS)
            .find(scoped(doc! {
                "game":&games,"snapshotEffect":{"$in":["applied",null]}
            }))
            .projection(doc! {"effectiveAt":1,"entries.id":1,"entries.starLevel":1})
            .sort(doc! {"effectiveAt":1,"_id":1})
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        while let Some(d) = rows.next(&mut *tx).await {
            let v = read(d.map_err(mongo)?)?;
            let at = instant(&v["effective_at"])?;
            if at > now {
                continue;
            }
            for entry in array(&v["entries"]) {
                let id = s(&entry["id"]);
                if let Some(f) = facts.get_mut(id)
                    && let Some(level) = Level::read(entry, &catalog[id])
                {
                    f.levels.push(Observation {
                        at,
                        level,
                        paired_from: None,
                        verified: true,
                        manual: false,
                    });
                }
            }
        }
        let mut rows = self.rows(CORRECTIONS).find(scoped(doc!{
            "game":games,"fields":{"$in":["huaji","star_level"]},"reason":{"$ne":"quick_upgrade"}
        })).projection(doc!{"operatorId":1,"starLevel":1,"huaji":1,"reason":1,"createdAt":1})
            .sort(doc!{"createdAt":1,"_id":1}).session(&mut *tx).await.map_err(mongo)?;
        while let Some(d) = rows.next(&mut *tx).await {
            let v = read(d.map_err(mongo)?)?;
            let id = s(&v["operator_id"]);
            let at = instant(&v["created_at"])?;
            if at <= now
                && let Some(f) = facts.get_mut(id)
                && let Some(level) = Level::read(&v, &catalog[id])
            {
                let manual = v["reason"] == "manual_correction";
                f.levels.push(Observation {
                    at,
                    level,
                    paired_from: None,
                    verified: manual,
                    manual,
                });
            }
        }
        let mut rows = self.rows(UPGRADES).find(scoped(doc!{
            "dimension":{"$in":["huaji","awakening"]},"undoSnapshot.game":game
        })).projection(doc!{"operatorId":1,"dimension":1,"from":1,"to":1,"consumed":1,"createdAt":1,"undoneAt":1})
            .session(&mut *tx).await.map_err(mongo)?;
        while let Some(d) = rows.next(&mut *tx).await {
            let v = read(d.map_err(mongo)?)?;
            let id = s(&v["operator_id"]);
            let Some(f) = facts.get_mut(id) else {
                continue;
            };
            if let Some(ops) = paired(&v, &movements) {
                f.levels.extend(ops.into_iter().filter(|op| op.at <= now));
            } else {
                let at = instant(&v["created_at"])?;
                let last = if v["undone_at"].is_null() {
                    at
                } else {
                    instant(&v["undone_at"])?
                };
                if last <= now {
                    f.unpaired = f.unpaired.max(Some(last));
                }
            }
        }
        for f in facts.values_mut() {
            f.levels.sort_by_key(|l| l.at);
            f.levels
                .dedup_by(|a, b| !a.verified && a.paired_from.is_none() && a.level == b.level);
        }
        Ok((facts, after_scan))
    }
}

fn add_change(changes: &mut Changes, facts: &mut Batch, stock: &Stock, row: &Value, at: Time) -> Result<()> {
    for entry in array(&row["entries"]) {
        let id = s(&entry["id"]);
        let Some(base) = stock.baseline("agent", id).filter(|&base| base < at) else {
            continue;
        };
        let change = changes.entry(id.to_owned()).or_insert_with(|| AfterScan {
            date: business_day(base),
            holding: stock.entries.get(id).map_or(0, |b| b.count),
            gains: BTreeMap::new(),
        });
        if row["record_type"] == "reward_delta" {
            let count = entry["count"].as_i64().filter(|&n| n > 0).ok_or_else(storage)?;
            *change.gains.entry(business_day(at)).or_default() += count;
            if let Some(f) = facts.get_mut(id) {
                f.rewards.push((at, count));
            }
        }
    }
    Ok(())
}

fn add_scan(facts: &mut Batch, stock: &Stock, row: &Value, at: Time) -> Result<()> {
    let counts: HashMap<_, _> = array(&row["entries"])
        .iter()
        .map(|e| (s(&e["id"]), &e["count"]))
        .collect();
    for (id, f) in facts {
        let count = counts.get(id.as_str());
        if count.is_none() && row["snapshot_scope"] != "full" {
            continue;
        }
        if stock.baseline("agent", id).is_none_or(|base| at > base) {
            continue;
        }
        let holding = match count {
            Some(v) => v
                .as_i64()
                .filter(|n| (0..=i32::MAX as i64).contains(n))
                .ok_or_else(storage)?,
            None => 0,
        };
        if f.scans.last().is_some_and(|s| s.at == at) {
            f.scans.pop();
        }
        f.scans.push(Scan {
            id: s(&row["record_id"]).into(),
            at,
            holding,
            explicit: count.is_some(),
        });
    }
    Ok(())
}

fn paired(v: &Value, movements: &HashMap<(String, bool), Value>) -> Option<Vec<Observation>> {
    let id = s(&v["operator_id"]);
    let transaction = s(&v["id"]).to_owned();
    let (from, level) = if v["dimension"] == "awakening" {
        (Level::new(25, Some(false))?, Level::new(25, Some(true))?)
    } else {
        (
            Level::new(v["from"].as_i64()?, Some(false))?,
            Level::new(v["to"].as_i64()?, Some(false))?,
        )
    };
    let cost = level.spent()? - from.spent()?;
    let matches = |row: &Value, date: &Value| {
        row["effective_at"] == *date
            && array(&row["entries"])
                .iter()
                .any(|e| e["id"] == id && e["count"] == cost)
    };
    if cost <= 0
        || !array(&v["consumed"])
            .iter()
            .any(|e| e["entity_type"] == "agent" && e["id"] == id && e["count"] == cost)
        || !matches(
            movements.get(&(transaction.clone(), false))?,
            &v["created_at"],
        )
    {
        return None;
    }
    let at = instant(&v["created_at"]).ok()?;
    let mut ops = vec![Observation {
        at,
        level,
        paired_from: Some(from),
        verified: true,
        manual: false,
    }];
    if !v["undone_at"].is_null() {
        if !matches(movements.get(&(transaction, true))?, &v["undone_at"]) {
            return None;
        }
        let undo = instant(&v["undone_at"]).ok()?;
        if undo < at {
            return None;
        }
        ops.push(Observation {
            at: undo,
            level: from,
            paired_from: Some(level),
            verified: true,
            manual: false,
        });
    }
    Some(ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_use_each_stock_baseline_and_only_rewards_count_as_gains() -> Result<()> {
        let at = Time::UNIX_EPOCH;
        let mut stock = Stock::default();
        let balance = stock.entries.entry("char_a".into()).or_default();
        balance.listed_baseline_at = Some(at);
        balance.count = 7;
        let mut facts = Batch::new();
        let mut changes = Changes::new();
        let mut row = json!({"record_type":"reward_delta","entries":[
            {"id":"char_a","count":1},{"id":"char_b","count":1}]});
        for minutes in [-1, 0, 1, 2] {
            add_change(&mut changes, &mut facts, &stock, &row, at + chrono::Duration::minutes(minutes))?;
        }
        row["record_type"] = json!("resource_delta");
        add_change(&mut changes, &mut facts, &stock, &row, at + chrono::Duration::minutes(3))?;
        assert_eq!(changes.len(), 1);
        assert_eq!(changes["char_a"].holding, 7);
        assert_eq!(changes["char_a"].gains[&business_day(at)], 2);
        Ok(())
    }

    #[test]
    fn listed_skips_missing_full_clears_and_review_round_trips() -> Result<()> {
        let at = Time::UNIX_EPOCH;
        let next = at + chrono::Duration::days(1);
        let stock = Stock {
            full: Some(next),
            ..Stock::default()
        };
        let mut facts = Batch::from([(
            "char_a".into(),
            Facts {
                current: Level::new(13, Some(false)),
                ..Facts::default()
            },
        )]);
        let first = json!({"record_id":"x","snapshot_scope":"listed","entries":[{"id":"char_a","count":20}]});
        add_scan(&mut facts, &stock, &first, at)?;
        let mut row = json!({"record_id":"y","snapshot_scope":"listed","entries":[]});
        add_scan(&mut facts, &stock, &row, next)?;
        assert_eq!(facts["char_a"].scans.len(), 1);
        row["snapshot_scope"] = json!("full");
        add_scan(&mut facts, &stock, &row, next)?;
        assert_eq!(facts["char_a"].scans[1].holding, 0);
        assert!(!facts["char_a"].scans[1].explicit);

        let today = business_day(next);
        let mut saved = Settings::default();
        let request = json!({"expected_revision":0,"action":"draws","operator_id":"char_a",
            "basis":"abc","total":0,"included":false});
        let basis = |_: &str, _: &Facts| Ok("abc".to_owned());
        saved.change(&request, &facts, today, basis)?;
        let mut doc = serialize_to_document(&saved).map_err(discard)?;
        doc.remove("rumor_set");
        doc.get_document_mut("reviews").map_err(discard)?
            .get_document_mut("char_a").map_err(discard)?.remove("rumor");
        let mut restored: Settings = deserialize_from_document(doc).map_err(discard)?;
        assert!(!restored.rumor_set);
        assert_eq!(restored.revision, 1);
        assert_eq!(restored.change(&request, &facts, today, basis).unwrap_err().0, 409);
        let result = facts["char_a"].summary(restored.reviews.get("char_a"), None, today);
        assert_eq!(result["rumor"], false);
        assert_eq!(result["duplicates"], 0);
        assert_eq!(result["record_id"], "x");
        Ok(())
    }

    #[test]
    fn listed_zero_after_three_stars_resolves_missed_scan() -> Result<()> {
        let at = Time::UNIX_EPOCH;
        let upgrade = at + chrono::Duration::days(1);
        let next = at + chrono::Duration::days(2);
        let today = business_day(next);
        let mut stock = Stock::default();
        stock.entries.entry("a".into()).or_default().listed_baseline_at = Some(next);
        let mut f = Facts {
            current: Level::new(13, Some(false)),
            missed: Some(today),
            ..Facts::default()
        };
        for (time, stage) in [(at, 7), (upgrade, 13)] {
            f.levels.push(Observation {
                at: time,
                level: Level::new(stage, Some(false)).ok_or_else(storage)?,
                paired_from: None,
                verified: true,
                manual: false,
            });
        }
        let mut facts = Batch::from([("a".into(), f)]);
        let row = |id, count| json!({"record_id":id,"snapshot_scope":"listed","entries":[{"id":"a","count":count}]});
        add_scan(&mut facts, &stock, &row("before", 20), at)?;
        assert_eq!(facts["a"].summary(None, None, today)["issue"], "bag");
        add_scan(&mut facts, &stock, &row("now", 0), next)?;
        facts.get_mut("a").ok_or_else(storage)?.missed = None;
        let result = facts["a"].summary(None, None, today);
        assert_eq!(result["issue"], "");
        assert_eq!(result["holding"], 0);
        assert_eq!(result["latest"]["explicit"], true);
        Ok(())
    }

    #[test]
    fn moves_and_refunds_must_match_the_same_upgrade() -> Result<()> {
        let t = Time::UNIX_EPOCH;
        let upgrade = t + chrono::Duration::hours(1);
        let undo = t + chrono::Duration::hours(2);
        let mut transaction = read(doc! {
            "_id":"txn","operatorId":"char_a","dimension":"huaji","from":13,"to":19,
            "consumed":[{"_id":"char_a","entityType":"agent","count":150}],
            "createdAt": DateTime::from_millis(upgrade.timestamp_millis())
        })?;
        let movement =
            |at: Time| json!({"effective_at":at,"entries":[{"id":"char_a","count":150}]});
        let mut rows = HashMap::from([(("txn".into(), false), movement(upgrade))]);
        let mut facts = Facts {
            scans: vec![Scan {
                id: "x".into(),
                at: t,
                holding: 170,
                explicit: true,
            }],
            current: Level::new(19, Some(false)),
            levels: paired(&transaction, &rows).ok_or_else(storage)?,
            ..Facts::default()
        };
        let today = business_day(undo);
        assert_eq!(facts.summary(None, None, today)["holding"], 20);
        transaction["undone_at"] = json!(undo);
        assert!(paired(&transaction, &rows).is_none());
        rows.insert(("txn".into(), true), movement(undo));
        facts.levels = paired(&transaction, &rows).ok_or_else(storage)?;
        facts.current = Level::new(13, Some(false));
        let result = facts.summary(None, None, today);
        assert_eq!(result["holding"], 170);
        assert_eq!(result["total"], 300);
        assert_eq!(result["target"]["target"], 19);
        Ok(())
    }
}
