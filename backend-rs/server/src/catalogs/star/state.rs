use super::*;
fn game(account: &Value) -> &str {
    account["game"].as_str().unwrap_or("代号鸢")
}
impl Work<'_> {
    async fn operators(&mut self, game: &str) -> Result<HashSet<String>> {
        let q = self.owner(doc! {"game":{"$in":["*","universal",game]}});
        let mut c = self
            .db
            .rows(operator::CURRENT)
            .find(q)
            .projection(doc! {"entries":1,"game":1})
            .session(&mut *self.tx)
            .await
            .map_err(mongo)?;
        let mut ids = HashSet::new();
        while c.advance(&mut *self.tx).await.map_err(mongo)? {
            let row: Document = c.deserialize_current().map_err(mongo)?;
            if !row
                .get_str("game")
                .is_ok_and(|g| g == game || matches!(g, "*" | "universal"))
            {
                return Err(storage());
            }
            if row.contains_key("entries") {
                ids.extend(
                    row.get_document("entries")
                        .map_err(|_| storage())?
                        .keys()
                        .cloned(),
                )
            }
        }
        Ok(ids)
    }
    async fn eligible(&mut self, game: &str, changes: &[Value]) -> Result<()> {
        let restricted: Vec<_> = changes.iter().filter(|a| wear::restricted(a)).collect();
        if restricted.is_empty() {
            return Ok(());
        }
        let ids: Vec<_> = restricted.iter().map(|x| s(&x["operator_id"])).collect();
        let mut cursor = self
            .db
            .rows("operator_catalog")
            .find(doc! {"operatorId":{"$in":ids},"games":game})
            .projection(doc! {"operatorId":1,"games":1,"name":1,"prof":1,"subProf":1})
            .session(&mut *self.tx)
            .await
            .map_err(mongo)?;
        let mut profiles = HashMap::new();
        while cursor.advance(&mut *self.tx).await.map_err(mongo)? {
            let row = read(cursor.deserialize_current().map_err(mongo)?)?;
            if array(&row["games"]).iter().any(|g| g == game) {
                profiles.insert(s(&row["operator_id"]).to_string(), row);
            }
        }
        for a in restricted {
            wear::eligibility(
                a,
                profiles.get(s(&a["operator_id"])).unwrap_or(&Value::Null),
            )?
        }
        Ok(())
    }
    pub(super) async fn put_loadout(
        &mut self,
        b: &Value,
        game: &str,
        state: &Value,
    ) -> Result<Value> {
        let next = wear::normalize(b)?;
        if state.is_null() {
            return Err(err(
                422,
                "star_loadout_inventory_required",
                "A current star state is required before saving loadout",
            ));
        }
        let g = epoch(state)?;
        if g != number(b, "expected_generation")? {
            return Err(wear::generation());
        }
        let old = self.get(WEAR, doc! {}).await?;
        if rev(&old)? != number(b, "expected_revision")? {
            return Err(wear::changed());
        }
        let prior = if old["generation"].as_i64().unwrap_or(0) == g {
            &old
        } else {
            &Value::Null
        };
        let assignments = wear::validate(&next, state, &self.operators(game).await?, prior)?;
        self.eligible(game, &assignments).await?;
        self.fence(state).await.map_err(|e| {
            if e.1["code"] == "star_state_revision_conflict" {
                wear::generation()
            } else {
                e
            }
        })?;
        let saved = self.save_wear(&old, g, &next, None).await.map_err(|e| {
            if e.1["code"] == "star_loadout_revision_conflict" {
                wear::changed()
            } else {
                e
            }
        })?;
        Ok(wear::response(self.a, &saved))
    }
    pub(super) async fn reconcile(
        &mut self,
        game: &str,
        wear: &Value,
        state: &Value,
        restore: &[Value],
        undo: Option<&[Value]>,
    ) -> Result<Value> {
        if wear.is_null() {
            return if restore.is_empty() {
                Ok(Value::Null)
            } else {
                Err(wear::conflict())
            };
        }
        let prior = wear::rows(wear);
        let (clean, _) = wear::filter(&prior, state, &self.operators(game).await?, restore, false)?;
        if prior == clean && undo.is_none_or(|u| u == array(&wear["removed_for_undo"])) {
            return Ok(wear.clone());
        }
        self.save_wear(wear, epoch(state)?, &clean, undo).await
    }
    pub(super) async fn patch(
        &mut self,
        b: &Value,
        account: &Value,
        state: &Value,
        ops: bool,
    ) -> Result<Value> {
        check(state, b)?;
        let wear = self.get(WEAR, doc! {}).await?;
        if let Some(r) = b["expected_loadout_revision"].as_i64()
            && r != rev(&wear)?
        {
            return Err(err(
                409,
                "star_loadout_conflict",
                "佩戴关系已变化，请重新核对",
            ));
        }
        let (next, added) = if ops {
            operations::apply(b, state)?
        } else {
            (normalize(b, state, false)?, vec![])
        };
        let restore = array(&b["restore_slots"]);
        let (check, undo) = wear::patch(state, &next, &wear, restore)?;
        self.eligible(game(account), &check).await?;
        let saved = if snapshot(state) == next
            && (!state.is_null() || account["game_changed_at"].is_null())
        {
            state.clone()
        } else {
            self.save(
                state,
                &next,
                epoch(state)?,
                &account["game_changed_at"],
                true,
            )
            .await?
        };
        let clean = self
            .reconcile(game(account), &wear, &saved, restore, Some(&undo))
            .await?;
        if ops {
            return Ok(
                json!({"generation":epoch(&saved)?,"revision":rev(&saved)?,"added_instance_ids":added}),
            );
        }
        Ok(response(self.a, &saved, &clean, &Value::Null, Value::Null))
    }
    pub(super) async fn rebuild(
        &mut self,
        b: &Value,
        account: &Value,
        state: &Value,
        restore: Option<&str>,
    ) -> Result<Value> {
        let reason = if restore.is_some() {
            "restore_safety"
        } else {
            s(&b["reason"])
        };
        let mut next = if restore.is_none() {
            if !matches!(
                reason,
                "pre_ocr_rebuild" | "restore_local" | "import_data_safety"
            ) {
                return Err(invalid("Unknown rebuild reason"));
            }
            let next = normalize(b, &Value::Null, true)?;
            if reason == "pre_ocr_rebuild" && b["plan_targets"] != json!({}) {
                return Err(invalid("OCR rebuild must clear plan targets"));
            }
            next
        } else {
            Value::Null
        };
        check(state, b)?;
        let pending = self.get(PENDING, doc! {}).await?;
        if !pending.is_null() && pending["resolution"].is_null() {
            return Err(err(
                409,
                "star_plan_inheritance_pending",
                "旧养成计划仍待继承，请先继承或明确放弃，再替换或恢复背包",
            ));
        }
        let wear = self.get(WEAR, doc! {}).await?;
        let mut target = Value::Null;
        if let Some(id) = restore {
            target = self.get(POINTS, doc! {"recoveryPointId":id}).await?;
            if target.is_null() {
                return Err(err(
                    404,
                    "star_recovery_point_not_found",
                    "Recovery point not found",
                ));
            }
            if !target["state"]["inventory"].is_array()
                || !target["state"]["plan_targets"].is_array()
            {
                return Err(storage());
            }
            next = snapshot(&target["state"]);
            next["plan_targets"] = json!(active(&next));
        }
        let ocr = reason == "pre_ocr_rebuild";
        if ocr {
            let ids: HashSet<_> = array(&state["inventory"])
                .iter()
                .map(|v| s(&v["instance_id"]))
                .collect();
            if array(&next["inventory"])
                .iter()
                .any(|v| ids.contains(s(&v["instance_id"])))
            {
                return Err(invalid("OCR rebuild requires new instance IDs"));
            }
        }
        let present = self.operators(game(account)).await?;
        let requested = if restore.is_none() {
            b["recovery_point_id"].as_str()
        } else {
            None
        };
        let checkpoint = self
            .checkpoint(
                state,
                &wear,
                &present,
                if reason == "restore_local" {
                    "restore_safety"
                } else {
                    reason
                },
                requested,
            )
            .await?;
        let g = epoch(state)?;
        let same = !state.is_null() && state["share_game_since"] == account["game_changed_at"];
        let (rows, summary) = if restore.is_some() || reason == "restore_local" {
            let historical = target["loadouts"].is_array();
            let source = if historical { &target } else { &wear };
            let (clean, summary) =
                wear::filter(array(&source["loadouts"]), &next, &present, &[], historical)?;
            if restore.is_none() {
                self.eligible(game(account), &wear::renamed(&clean, state, &next))
                    .await?
            }
            (clean, summary)
        } else {
            let (rows, worn) = if ocr
                && same
                && !wear.is_null()
                && wear["generation"].as_i64().unwrap_or(0) == g
            {
                wear::ocr(&wear, state, &next, array(&b["inventory"]), &present)?
            } else {
                Default::default()
            };
            if same {
                inherit(state, &mut next, b, &worn)?
            }
            (rows, Value::Null)
        };
        let since = if ocr {
            &account["game_changed_at"]
        } else {
            &target["state"]["share_game_since"]
        };
        let saved = self.save(state, &next, inc(g)?, since, true).await?;
        let updated = self.save_wear(&wear, inc(g)?, &rows, Some(&[])).await?;
        Ok(response(self.a, &saved, &updated, &checkpoint, summary))
    }
}
