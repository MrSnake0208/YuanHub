use super::*;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Bonds { records: Vec<Bson>, battle_records: Vec<Bson> }

#[derive(Default, Deserialize)]
#[serde(default)]
struct Achievements { records: Vec<Achievement> }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Achievement {
    status: Option<String>,
    favorite: Option<bool>,
    note: Option<String>,
    progress: Option<Bson>,
    completed_on: Option<Bson>,
}

impl Achievement {
    fn substantive(&self) -> bool {
        self.status.as_deref().unwrap_or("pending") != "pending" || self.favorite.unwrap_or(false)
            || self.note.as_ref().is_some_and(|n| !n.is_empty()) || self.progress.is_some() || self.completed_on.is_some()
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Recruitment { baseline: i64, pools: Vec<Pool>, temporary_agents: Vec<Bson> }
#[derive(Deserialize)]
struct Pool { snapshot: Document, progress: Option<i64> }

impl Session {
    pub(super) async fn exists(&mut self, collection: &str, query: Document) -> Result<bool> {
        Ok(self.rows(collection).find_one(query).projection(doc!{"_id":1})
            .session(&mut self.session).await.map_err(write)?.is_some())
    }

    async fn archive<T: serde::de::DeserializeOwned + Default>(&mut self, name: &str, row: &Account) -> Result<T> {
        let mut cursor = self.rows(name).find(owner(row)).limit(2).session(&mut self.session).await.map_err(write)?;
        let Some(first) = cursor.next(&mut self.session).await else { return Ok(T::default()); };
        let first = first.map_err(write)?;
        if cursor.next(&mut self.session).await.is_some() || first.get_str("userId").ok() != Some(&row.user)
            || first.get_str("accountId").ok() != Some(&row.account) { return Err(STORAGE); }
        deserialize_from_document(first).map_err(storage)
    }

    pub(super) async fn archives(&mut self, row: &Account) -> Result<()> {
        if self.exists("hub_ledger_plan", owner(row)).await? {
            return Err(Error(409, "ledger_plan_game_locked", "已有广陵账房方案，不能修改所属游戏；请使用另一个游戏账号"));
        }
        if self.exists("hub_ledger_purchases", owner(row)).await? {
            return Err(Error(409, "ledger_purchase_game_locked", "已有礼包已购记录，不能修改所属游戏"));
        }
        let mut relationships = owner(row);
        relationships.insert("entriesJson", doc!{"$ne":"{}"});
        if self.exists("operator_relationships", relationships).await? {
            return Err(Error(409, "operator_relationship_game_locked", "已有信赖与传闻记录，不能修改所属游戏"));
        }
        let bonds: Bonds = self.archive("bond_archives", row).await?;
        if !bonds.records.is_empty() || !bonds.battle_records.is_empty() {
            return Err(Error(409, "bond_game_locked", "已有羁绊档案，不能修改所属游戏；请使用另一个游戏账号"));
        }
        let achievements: Achievements = self.archive("achievement_archives", row).await?;
        if achievements.records.iter().any(Achievement::substantive) {
            return Err(Error(409, "achievement_game_locked", "已有成就档案，不能修改所属游戏；请使用另一个游戏账号"));
        }
        if self.exists("activity_calendar_private_items", owner(row)).await? {
            return Err(Error(409, "calendar_private_game_locked", "已有私人日历事项，不能修改所属游戏；请使用另一个游戏账号"));
        }
        if self.exists("activity_calendar_subscriptions", owner(row)).await? {
            return Err(Error(409, "activity_calendar_game_locked", "已有活动订阅历史，不能修改所属游戏；请使用另一个游戏账号"));
        }
        let archive: Recruitment = self.archive("recruitment_archives", row).await?;
        if archive.baseline > 0 || !archive.temporary_agents.is_empty()
            || archive.pools.iter().any(|p| p.snapshot.get_str("catalogPoolId").is_err() || p.progress != Some(0))
            || self.exists("recruitment_events", owner(row)).await? || self.exists("recruitment_batches", owner(row)).await?
        { return Err(Error(409, "recruitment_game_locked", "已有招募档案，不能修改所属游戏；请使用另一个游戏账号")); }
        Ok(())
    }

    pub(super) async fn connections(&mut self, row: &Account) -> Result<()> {
        let reserve: Document = self.archive("operator_reserve_workspaces", row).await?;
        if let Some(run) = reserve.get("trainingRun").filter(|b| **b != Bson::Null) {
            let run = run.as_document().ok_or(STORAGE)?;
            if run.get("openBatch").is_some_and(|b| b != &Bson::Null) || run.get_str("status").map_err(storage)? == "active" {
                return Err(Error(409, "training_batch_active", "请先核对未完成的联动批次"));
            }
        }
        if self.exists("open_api_token", owner(row)).await? {
            return Err(Error(409, "account_connections_active", "请先在账号与连接码中停用该档案的连接码"));
        }
        Ok(())
    }

    // Only called inside the fenced transaction after rechecking every blocker.
    pub(super) async fn clear_empty(&mut self, row: &Account) -> Result<()> {
        let mut q = owner(row);
        q.insert("$expr", doc!{"$and":[{"$eq":["$userId",{"$literal":&row.user}]},
            {"$eq":["$accountId",{"$literal":&row.account}]}]});
        for name in ["operator_relationships", "recruitment_archives", "recruitment_requests"] {
            self.rows(name).delete_many(q.clone()).session(&mut self.session).await.map_err(write)?;
        }
        clear_recruitment_sync(&self.db, &mut self.session, q.clone()).await?;
        for name in ["achievement_archives", "bond_archives"] {
            self.rows(name).delete_many(q.clone()).session(&mut self.session).await.map_err(write)?;
            yuanhub_application::catalogs::journal::clear_previews(name, &row.user, &row.account);
        }
        Ok(())
    }
}

pub(crate) async fn clear_recruitment_sync(db: &Database, tx: &mut ClientSession, q: Document) -> Result<()> {
    let user = q.get_str("userId").ok().filter(|s| !s.trim().is_empty()).ok_or(STORAGE)?;
    let mut pairs = db.collection::<Document>("recruitment_sync_pairs").find(q.clone()).projection(doc!{"_id":1})
        .limit(33).session(&mut *tx).await.map_err(write)?;
    let mut ids = vec![];
    while let Some(pair) = pairs.next(&mut *tx).await {
        let pair = pair.map_err(write)?;
        let id = pair.get_str("_id").map_err(storage)?;
        if ids.len() >= 32 || id.trim().is_empty() || ObjectId::parse_str(id).is_ok() { return Err(STORAGE); }
        ids.push(id.to_owned());
    }
    if !ids.is_empty() {
        for name in ["recruitment_sync_bases", "recruitment_sync_results"] {
            // Legacy children only carry pairId. Bind them within this transaction before deleting.
            let rows = db.collection::<Document>(name);
            let pair = doc!{"$in":&ids,"$not":{"$type":"array"}};
            rows.update_many(doc!{"pairId":&pair,"userId":{"$exists":false}},doc!{"$set":{"userId":user}})
                .session(&mut *tx).await.map_err(write)?;
            let mut filter = crate::closure::owned("userId",user).map_err(storage)?;
            filter.insert("pairId",pair);
            rows.delete_many(filter).session(&mut *tx).await.map_err(write)?;
        }
    }
    for name in ["recruitment_sync_previews", "recruitment_sync_receipts", "recruitment_sync_batches",
        "recruitment_sync_pairs"] {
        db.collection::<Document>(name).delete_many(q.clone()).session(&mut *tx).await.map_err(write)?;
    }
    Ok(())
}
