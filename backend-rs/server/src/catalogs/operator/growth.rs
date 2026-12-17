use super::super::inventory;
use super::*;
use chrono::{Duration, Utc};
use indexmap::IndexMap;
use yuanhub_application::inventory::{self as inv, Stock, Time};
use yuanhub_application::operator::growth::{self as rules, Amounts, reset, upgrade};
mod receipts;
mod resets;
mod upgrades;
mod writes;
use receipts::*;

#[derive(Clone)]
struct ResetBinding {
    operator: String,
    before: reset::Group,
    refunds: Amounts,
    baselines: reset::Baselines,
    undo_id: Option<String>,
}
#[derive(Clone)]
struct Preview {
    user: String,
    account: String,
    game: String,
    revision: i64,
    expires: Time,
    request: Value,
    reset: Option<ResetBinding>,
}
#[derive(Default)]
pub(super) struct Previews {
    upgrades: Mutex<IndexMap<String, Preview>>,
    resets: Mutex<IndexMap<String, Preview>>,
}
fn reserve(map: &mut IndexMap<String, Preview>, now: Time, blocked: bool) {
    map.retain(|_, v| v.expires > now);
    if !blocked && map.len() >= 4096 {
        map.shift_remove_index(0);
    }
}
impl Preview {
    fn matches(&self, c: &Command, now: Time) -> bool {
        if self.user != c.user
            || self.account != c.account
            || self.game != c.body["game"]
            || self.expires <= now
        {
            return false;
        }
        match &self.reset {
            Some(r) => {
                c.op.reset() && r.undo_id.as_deref() == (c.op == ResetUndo).then_some(c.id.as_str())
            }
            None => {
                !c.op.reset()
                    && self.request == upgrade::request(&c.body)
                    && c.body["expected_inventory_revision"] == self.revision
            }
        }
    }
}
impl Previews {
    fn cache(&self, reset: bool) -> &Mutex<IndexMap<String, Preview>> {
        if reset { &self.resets } else { &self.upgrades }
    }
    async fn store(
        &self,
        c: &Command,
        token: String,
        revision: i64,
        now: Time,
        reset: Option<ResetBinding>,
        blocked: bool,
    ) -> Time {
        let mut map = self.cache(c.op.reset()).lock().await;
        reserve(&mut map, now, blocked);
        let expires = now + Duration::seconds(if c.op.reset() { 300 } else { 60 });
        if !blocked {
            map.insert(
                token,
                Preview {
                    user: c.user.clone(),
                    account: c.account.clone(),
                    game: s(&c.body["game"]).into(),
                    revision,
                    expires,
                    request: if c.op.reset() {
                        Value::Null
                    } else {
                        upgrade::request(&c.body)
                    },
                    reset,
                },
            );
        }
        expires
    }
    async fn find(&self, c: &Command) -> Result<Preview> {
        let map = self.cache(c.op.reset()).lock().await;
        let v = map.get(s(&c.body["preview_token"]));
        if let Some(v) = v
            && v.matches(c, Utc::now())
        {
            return Ok(v.clone());
        }
        Err(if !c.op.reset() {
            err(
                422,
                "preview_expired",
                "Preview token is expired or does not match this request",
            )
        } else if v.is_none() {
            reset::expired()
        } else {
            err(
                409,
                "reset_preview_expired",
                "预览已失效或账号已变更，请重新核对",
            )
        })
    }
    async fn remove(&self, c: &Command) {
        if let Some(token) = c.body["preview_token"].as_str() {
            let mut map = self.cache(c.op.reset()).lock().await;
            if map.get(token).is_some_and(|p| p.matches(c, Utc::now())) {
                map.shift_remove(token);
            }
        }
    }
}
fn time() -> Time {
    Time::from_timestamp_millis(Utc::now().timestamp_millis()).expect("current time")
}
fn date(t: Time) -> DateTime {
    DateTime::from_millis(t.timestamp_millis())
}
fn owner(c: &Command) -> Document {
    owner_filter(&c.user, &c.account)
}
fn scoped(c: &Command, game: &str) -> Document {
    let mut q = owner(c);
    q.insert("game", game);
    q
}
fn account_error(c: &Command, e: Error) -> Error {
    if e.0 == 404 {
        if matches!(c.op, UpgradeUndo | UpgradeUndoPreview) {
            return upgrade_missing();
        }
        if c.op.reset() {
            return err(404, "account_not_found", "找不到游戏账号");
        }
    }
    e
}
fn inventory_error(e: inv::Error) -> Error {
    if e.status == 409 {
        err(409, "conflict", "库存正在更新")
    } else {
        storage()
    }
}
fn upgrade_missing() -> Error {
    err(404, "upgrade_not_found", "找不到这个账号的升级记录")
}
fn key(c: &Command) -> Result<&str> {
    c.idempotency_key.as_deref().ok_or_else(storage)
}
fn identity(c: &Command) -> String {
    if c.op.reset() {
        format!("{}:{}", s(&c.body["game"]), s(&c.body["preview_token"]))
    } else {
        upgrade::identity(&c.body)
    }
}
struct StateView {
    subject: Value,
    base: Value,
    members: Vec<String>,
    raw: Document,
    entries: Value,
    full: Option<Time>,
}
impl Catalogs {
    pub(super) async fn growth_command(&self, c: &Command) -> Result<Value> {
        if c.op == ResetHistory && len(s(&c.body["cursor"])) > 128 {
            return Err(rules::bad_reset());
        }
        if c.op == UpgradeExecute && (key(c)?.trim().is_empty() || len(key(c)?) > 128) {
            return Err(upgrade::target_error(
                "Idempotency-Key must contain 1..128 characters",
            ));
        }
        let writing = matches!(
            c.op,
            UpgradeExecute | ResetExecute | UpgradeUndo | ResetUndo
        );
        let _guard = if writing {
            let id = c.idempotency_key.as_deref().unwrap_or(&c.id);
            Some(super::super::receipt_guard(("growth", &c.user, &c.account, id)).await)
        } else {
            None
        };
        if !self.operators_ready() {
            // A durable retry must survive process restart, even before directory initialization.
            let mut tx = self.begin().await?;
            let game = self
                .account(&c.user, &c.account, Some(&mut tx))
                .await
                .map_err(|e| account_error(c, e))?;
            check_game(c, &game)?;
            if writing && let Some(v) = self.committed(c, &game, &mut tx).await? {
                return Ok(v);
            }
            drop(tx);
            self.ensure_operators().await?
        }
        let result = self.run_growth(c, writing).await;
        let out = match result {
            Err(e)
                if writing
                    && matches!(
                        s(&e.1["code"]),
                        "duplicate"
                            | "conflict"
                            | "commit_unknown"
                            | "preview_expired"
                            | "reset_preview_expired"
                    ) =>
            {
                let mut tx = self.begin().await?;
                let g = self
                    .account(&c.user, &c.account, Some(&mut tx))
                    .await
                    .map_err(|e| account_error(c, e))?;
                check_game(c, &g)?;
                if let Some(v) = self.committed(c, &g, &mut tx).await? {
                    GrowthResult::read(v)
                } else {
                    return Err(match s(&e.1["code"]) {
                        "preview_expired" | "reset_preview_expired" => e,
                        "commit_unknown" if c.op.reset() => {
                            err(503, "reset_result_unknown", "操作结果尚未确认，请原样重试")
                        }
                        "commit_unknown" if c.op == UpgradeExecute => storage(),
                        _ if c.op.reset() => {
                            err(409, "reset_state_conflict", "数据已变化，请重新预览")
                        }
                        _ if c.op == UpgradeUndo => {
                            upgrade::undo_conflict("撤销结果尚未确认，请重新核对后重试")
                        }
                        _ => upgrade::stale_stock(),
                    });
                }
            }
            other => other?,
        };
        if matches!(c.op, UpgradeExecute | ResetExecute | ResetUndo) {
            self.operators.previews.remove(c).await;
        }
        if let Some((kind, payload)) = out.event {
            if kind == "operator-upgrade" {
                self.accounts
                    .publish(
                        &c.user,
                        &c.account,
                        kind,
                        s(&out.data["transaction_id"]),
                        payload,
                    )
                    .await;
            } else {
                self.operator_event(c, kind, payload).await;
            }
        }
        Ok(out.data)
    }
    async fn run_growth(&self, c: &Command, writing: bool) -> Result<GrowthResult> {
        let mut tx = self.begin().await?;
        let game = self
            .account(&c.user, &c.account, Some(&mut tx))
            .await
            .map_err(|e| account_error(c, e))?;
        check_game(c, &game)?;
        if writing && let Some(v) = self.committed(c, &game, &mut tx).await? {
            return Ok(GrowthResult::read(v));
        }
        let result = if c.op.reset() {
            self.reset(c, &mut tx).await?
        } else {
            self.upgrade(c, &mut tx).await?
        };
        tx.commit_transaction().await.map_err(|e| {
            if e.contains_label("UnknownTransactionCommitResult") {
                err(503, "commit_unknown", "操作结果尚未确认")
            } else {
                mongo(e)
            }
        })?;
        Ok(result)
    }
    async fn committed(&self, c: &Command, game: &str, tx: &mut Tx) -> Result<Option<Value>> {
        let mut q = owner(c);
        let undo = matches!(c.op, UpgradeUndo | ResetUndo);
        if undo {
            q.insert("_id", &c.id);
        } else {
            q.insert("idempotencyKey", key(c)?);
        }
        let Some(row) = self
            .rows(if c.op.reset() { RESETS } else { UPGRADES })
            .find_one(q)
            .session(&mut *tx)
            .await
            .map_err(mongo)?
        else {
            return if undo {
                Err(if c.op.reset() {
                    reset::missing()
                } else {
                    upgrade_missing()
                })
            } else {
                Ok(None)
            };
        };
        if !replay_receipt(c, &row, game)? {
            return Ok(None);
        }
        Ok(Some(if c.op.reset() {
            reset_response(&row)?
        } else if undo {
            self.undo_response(&row, tx).await?
        } else {
            upgrade_response(&row)?
        }))
    }
    async fn growth_state(
        &self,
        c: &Command,
        game: &str,
        id: &str,
        tx: &mut Tx,
    ) -> Result<StateView> {
        let mut cache = directory::RecordCatalog::default();
        cache.load(self, tx, &[id.into()]).await?;
        let subject = cache.entries.get(id).cloned().unwrap_or_default();
        let members = if subject.is_null() {
            vec![id.into()]
        } else {
            cache.members(self, tx, id).await?
        };
        let base_id = members.first().ok_or_else(storage)?;
        cache.load(self, tx, std::slice::from_ref(base_id)).await?;
        let base = cache.entries.get(base_id).cloned().unwrap_or_default();
        let row = self
            .rows(CURRENT)
            .find_one(scoped(c, game))
            .session(tx)
            .await
            .map_err(mongo)?
            .unwrap_or_default();
        let full = optional_time(&row, "fullBaselineAt")?;
        let mut raw = Document::new();
        let mut entries = json!({});
        if row.contains_key("entries") {
            let all = row.get_document("entries").map_err(discard)?;
            for member in &members {
                records::path(member)?;
                if all.contains_key(member) {
                    let mut d = all.get_document(member).map_err(discard)?.clone();
                    // Spring adds this type hint on a dynamic path update, but not
                    // inside the typed undo snapshot. Keep every other BSON field.
                    if matches!(d.get_str("_class"), Ok(records::ENTRY_CLASS)) {
                        d.remove("_class");
                    }
                    raw.insert(member, d.clone());
                    entries[member] = read(d)?;
                }
            }
        }
        Ok(StateView {
            subject,
            base,
            members,
            raw,
            entries,
            full,
        })
    }
}
fn replay_receipt(c: &Command, row: &Document, game: &str) -> Result<bool> {
    if matches!(c.op, UpgradeUndo | ResetUndo) {
        verify_game(row, c.op.reset(), game)?;
        return undone(row);
    }
    if row.get_str("requestIdentity").map_err(discard)? != identity(c) {
        return Err(err(
            409,
            "idempotency_conflict",
            if c.op.reset() {
                "操作编号已用于另一笔重置，请重新核对"
            } else {
                "Idempotency-Key was used for another request"
            },
        ));
    }
    Ok(true)
}
fn check_game(c: &Command, game: &str) -> Result<()> {
    if c.op.reset() {
        if !game_ok(game) || c.game.as_deref() != Some(game) {
            return Err(err(
                409,
                "account_state_stale",
                "游戏版本已变化，请重新读取",
            ));
        }
        if c.op == ResetExecute
            && (!reset::valid_key(key(c)?) || c.body["confirmed_game_preview"] != true)
        {
            return Err(rules::reset_invalid("请先核对游戏内重置结果及返还清单"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn command() -> Command {
        Command {
            user: "u".into(),
            account: "a".into(),
            game: Some("如鸢".into()),
            op: UpgradeExecute,
            id: String::new(),
            user_agent: None,
            idempotency_key: Some("k".into()),
            file: None,
            body: json!({"account_id":"a","operator_id":"char_A","game":"如鸢","dimension":"elite","target":3,"expected_operator_revision":1,"expected_inventory_revision":2,"preview_token":"t","skip_breakthrough_materials":false}),
        }
    }
    fn preview(now: Time) -> Preview {
        Preview {
            user: "u".into(),
            account: "a".into(),
            game: "如鸢".into(),
            revision: 2,
            expires: now + Duration::seconds(60),
            request: upgrade::request(&command().body),
            reset: None,
        }
    }
    #[test]
    fn replay_needs_identical_execution_or_completed_undo() {
        let mut c = command();
        let mut row = doc! {"requestIdentity":identity(&c),"undoSnapshot":{"game":"如鸢"}};
        assert!(replay_receipt(&c, &row, "如鸢").unwrap());
        c.body["target"] = json!(4);
        assert_eq!(
            replay_receipt(&c, &row, "如鸢").unwrap_err().1["code"],
            "idempotency_conflict"
        );
        for op in [UpgradeUndo, ResetUndo] {
            c.op = op;
            row.insert("game", "如鸢");
            row.remove("undoneAt");
            assert!(!replay_receipt(&c, &row, "如鸢").unwrap());
            row.insert("undoneAt", date(time()));
            assert!(replay_receipt(&c, &row, "如鸢").unwrap());
            assert!(replay_receipt(&c, &row, "代号鸢").is_err());
        }
    }
    #[test]
    fn preview_capacity_and_expiry() {
        let now = time();
        let p = preview(now);
        let mut cache = (0..4096)
            .map(|i| (i.to_string(), p.clone()))
            .collect::<IndexMap<_, _>>();
        reserve(&mut cache, now, true);
        assert_eq!(cache.len(), 4096);
        reserve(&mut cache, now, false);
        assert_eq!(cache.len(), 4095);
        assert_eq!(cache.first().unwrap().0, "1");
        reserve(&mut cache, p.expires, false);
        assert!(cache.is_empty());
    }
    #[test]
    fn binding_scopes_and_identity() {
        let now = time();
        let mut c = command();
        let p = preview(now);
        assert!(p.matches(&c, now));
        assert!(!p.matches(&c, p.expires));
        assert_eq!(identity(&c), "a|如鸢|char_A|elite|3|1|2|t");
        c.user = "other".into();
        assert!(!p.matches(&c, now));
        c.user = "u".into();
        c.body["skip_breakthrough_materials"] = json!(true);
        assert!(!p.matches(&c, now));
        assert!(identity(&c).ends_with("|skip_breakthrough_materials"));
        c.op = ResetUndo;
        c.id = "r".into();
        let r = Preview {
            reset: Some(ResetBinding {
                undo_id: Some("r".into()),
                operator: "char_A".into(),
                before: Default::default(),
                refunds: Default::default(),
                baselines: Default::default(),
            }),
            ..p
        };
        assert!(r.matches(&c, now));
        c.id = "other".into();
        assert!(!r.matches(&c, now));
    }
}
