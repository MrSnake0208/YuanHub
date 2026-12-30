use super::{Catalogs, inventory, mongo, operator, owner_filter, read, write};
use mongodb::{
    ClientSession as Tx,
    bson::{Bson, DateTime, Document, deserialize_from_document, doc},
    options::ReturnDocument,
};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;
use yuanhub_application::{
    inventory as inv,
    openapi::{Authorization, Policy},
    star::{Op::*, *},
};
mod complete;
mod rows;
mod scans;
mod state;
use rows::*;
pub(super) const STATE: &str = "star_state_current";
pub(super) const WEAR: &str = "star_loadout_current";
pub(super) const SYNCS: &str = "star_inventory_syncs";
pub(super) const PENDING: &str = "star_plan_inheritance_pending";
pub(super) const POINTS: &str = "star_recovery_points";
pub(super) const COMPLETION: &str = "star_completion";
const PRESETS: &str = "star_loadout_preset_current";
fn conflict() -> Error {
    err(
        409,
        "star_state_revision_conflict",
        "Star state changed; reload before saving",
    )
}
fn generation() -> Error {
    err(
        409,
        "star_generation_changed",
        "Star generation changed; reload before saving",
    )
}
fn preset_conflict() -> Error {
    err(
        409,
        "star_loadout_preset_revision_conflict",
        "Star loadout presets changed; reload before saving",
    )
}
fn unauthorized() -> Error {
    err(401, "unauthorized", "API token is invalid")
}
fn inc(n: i64) -> Result<i64> {
    n.checked_add(1).ok_or_else(storage)
}
fn rev(v: &Value) -> Result<i64> {
    if v.is_null() {
        Ok(0)
    } else {
        number(v, "revision")
    }
}
fn epoch(v: &Value) -> Result<i64> {
    if v.is_null() {
        Ok(0)
    } else {
        number(v, "generation")
    }
}
fn check(v: &Value, b: &Value) -> Result<()> {
    let g = version(b, "expected_generation")?;
    let r = version(b, "expected_revision")?;
    if epoch(v)? != g {
        return Err(generation());
    }
    if rev(v)? != r {
        return Err(conflict());
    }
    Ok(())
}
fn transient(e: &Error) -> bool {
    matches!(s(&e.1["code"]), "conflict" | "duplicate")
}
fn granted(d: &Document, scope: i32) -> bool {
    // BSON deserialization can coerce numeric widths. Keep the credential schema strict.
    if !matches!(
        d.get("authorizationVersion"),
        None | Some(Bson::Null | Bson::Int64(_))
    ) || ["scope", "grantedScopes"].iter().any(|k| {
        d.get_array(k)
            .is_ok_and(|a| a.iter().any(|c| !matches!(c, Bson::Int32(_))))
    }) {
        return false;
    }
    let policy = Policy {
        pause: true,
        write: false,
    };
    deserialize_from_document::<Authorization>(d.clone())
        .is_ok_and(|auth| auth.access(policy, &[]).effective.contains(&scope))
}
#[async_trait::async_trait]
impl AccountFence for Catalogs {
    type Tx = Tx;
    async fn fence_star(&self, u: &str, a: &str, g: &str, tx: &mut Tx) -> Result<()> {
        self.fence(&owner_filter(u, a), g, tx).await
    }
}
#[async_trait::async_trait]
impl Store for Catalogs {
    async fn connection(&self, secret: &str, scope: i32) -> Result<(String, String)> {
        if secret.is_empty() {
            return Err(err(401, "unauthorized", "API token is missing"));
        }
        if secret.starts_with("sha256:") || !matches!(scope, 30003..=30005) {
            return Err(unauthorized());
        }
        let hash = format!("sha256:{}", crate::integration::digest(secret));
        let collection = self.rows("open_api_token");
        let projection = doc! {"userId":1,"accountId":1,"scope":1,"presetKind":1,"presetRevision":1,"grantedScopes":1,"grantEvidence":1,"authorizationVersion":1};
        let find = |value: Bson| {
            collection
                .find_one(doc! {"token":value,"$expr":{"$eq":[{"$type":"$token"},"string"]}})
                .projection(projection.clone())
        };
        let d = match find(hash.clone().into()).await.map_err(mongo)? {
            Some(row) => row,
            None => find(doc! {"$in":[hash,secret]}.into())
                .await
                .map_err(mongo)?
                .ok_or_else(unauthorized)?,
        };
        if !matches!(d.get("_id"), Some(Bson::ObjectId(_) | Bson::String(_))) {
            return Err(unauthorized());
        }
        if !granted(&d, scope) {
            return Err(err(403, "forbidden", "API token lacks the required scope"));
        }
        let text = |k: &str| {
            d.get_str(k)
                .ok()
                .filter(|v| !v.trim().is_empty())
                .map(str::to_owned)
                .ok_or_else(unauthorized)
        };
        Ok((text("userId")?, text("accountId")?))
    }
    async fn bound(&self, u: &str, a: &str) -> Result<()> {
        self.account(u, a, None)
            .await
            .map(|_| ())
            .map_err(|e| if e.0 == 404 { unauthorized() } else { e })
    }
    async fn execute(&self, c: Command) -> Result<Value> {
        let (u, a) = (&c.user, &c.account);
        let q = owner_filter(u, a);
        if matches!(c.op, Presets | PutPresets) {
            return self.star_presets(&c).await;
        }
        let _guard = match c.op {
            Complete => Some(super::receipt_guard((COMPLETION, u, a, &c.body["operation_id"])).await),
            FullSync | Scoped | Import => {
                let doc = if c.op == Import { &c.body["document"] } else { &c.body };
                let id = doc.get("scan_id").unwrap_or(&doc["scanId"]);
                Some(super::receipt_guard((SYNCS, u, a, id)).await)
            }
            _ => None,
        };
        let game = self.account(u, a, None).await?;
        match c.op {
            Current | Read => Ok(current(a, &self.one(STATE, q).await?.unwrap_or_default())),
            Loadout => Ok(wear::response(
                a,
                &self.one(WEAR, q).await?.unwrap_or_default(),
            )),
            Points => self.star_points(q).await,
            Receipt => self.star_receipt(u, a, &c.id, None).await?.ok_or_else(|| {
                err(
                    404,
                    "star_completion_not_found",
                    "Completion receipt not found",
                )
            }),
            Complete => self.complete_star(&c).await,
            Status | Pending | Import | Preview | FullSync | Scoped => {
                self.star_scan(&c, &game).await
            }
            _ => {
                let mut tx = self.begin().await?;
                let mut work = Work::new(self, u, a, &mut tx);
                let result = async {
                    let account = work.get("sub_accounts", doc! {}).await?;
                    if account.is_null() {
                        return Err(err(404, "account_not_found", "Account not found"));
                    }
                    let actual = account["game"].as_str().unwrap_or("代号鸢");
                    let state = work.get(STATE, doc! {}).await?;
                    match c.op {
                        Context => work.context(actual, &state).await,
                        Confirm | Discard => work.resolve(&c, &state, &game).await,
                        PutLoadout => work.put_loadout(&c.body, actual, &state).await,
                        Patch | Ops => work.patch(&c.body, &account, &state, c.op == Ops).await,
                        Rebuild | Restore => {
                            work.rebuild(
                                &c.body,
                                &account,
                                &state,
                                (c.op == Restore).then_some(c.id.as_str()),
                            )
                            .await
                        }
                        _ => Err(storage()),
                    }
                }
                .await;
                let result = work.finish(result).await;
                match result {
                    Err(e) if transient(&e) => match c.op {
                        Confirm | Discard => Err(err(
                            409,
                            "star_plan_inheritance_conflict",
                            "账号、背包或待继承计划已变化，请重新读取",
                        )),
                        Context => Err(storage()),
                        _ => {
                            let now = self.one(STATE, q).await?.unwrap_or_default();
                            let changed = epoch(&now)? != version(&c.body, "expected_generation")?;
                            Err(if c.op == PutLoadout {
                                if changed || now.is_null() {
                                    wear::generation()
                                } else {
                                    wear::changed()
                                }
                            } else if changed {
                                generation()
                            } else {
                                conflict()
                            })
                        }
                    },
                    other => other,
                }
            }
        }
    }
}
struct Work<'a> {
    db: &'a Catalogs,
    u: &'a str,
    a: &'a str,
    tx: &'a mut Tx,
    now: DateTime,
    events: Vec<(&'static str, Value)>,
}
impl<'a> Work<'a> {
    fn new(db: &'a Catalogs, u: &'a str, a: &'a str, tx: &'a mut Tx) -> Self {
        Self {
            db,
            u,
            a,
            tx,
            now: DateTime::now(),
            events: vec![],
        }
    }
    fn key(&self) -> String {
        format!("{}:{}", self.u, self.a)
    }
    fn owner(&self, extra: Document) -> Document {
        let mut q = owner_filter(self.u, self.a);
        q.extend(extra);
        q
    }
    async fn get(&mut self, t: &str, extra: Document) -> Result<Value> {
        let q = self.owner(extra);
        let Some(row) = self.db.in_tx(t, q, self.tx).await? else {
            return Ok(Value::Null);
        };
        // A missing document can mean an empty workspace. A malformed one cannot.
        if row["user_id"] != self.u
            || row["account_id"] != self.a
            || t == STATE
                && (!row["inventory"].is_array()
                    || !row["plan_targets"].is_array()
                    || !row["experience"].is_object()
                    || !row["bag"].is_object())
            || t == WEAR && row.get("loadouts").is_some_and(|v| !v.is_array())
        {
            return Err(storage());
        }
        Ok(row)
    }
    async fn finish(self, result: Result<Value>) -> Result<Value> {
        let value = match result {
            Ok(v) => v,
            Err(e) => {
                let _ = self.tx.abort_transaction().await;
                return Err(e);
            }
        };
        self.tx.commit_transaction().await.map_err(|e| {
            if e.contains_label("UnknownTransactionCommitResult") {
                err(503, "commit_unknown", "结果尚未确认，请原样重试")
            } else {
                mongo(e)
            }
        })?;
        for (name, mut data) in self.events {
            data["account_id"] = json!(self.a);
            self.db
                .accounts
                .publish(self.u, self.a, name, &Uuid::new_v4().to_string(), data)
                .await;
        }
        Ok(value)
    }
    async fn lifecycle(&mut self, game: &str, code: &str, message: &str) -> Result<()> {
        self.db
            .fence_star(self.u, self.a, game, self.tx)
            .await
            .map_err(|e| {
                if e.0 == 409 && e.1["message"] == "账号正在修改" {
                    err(409, code, message)
                } else {
                    e
                }
            })
    }
    async fn fence(&mut self, state: &Value) -> Result<()> {
        let q =
            self.owner(doc! {"_id":self.key(),"generation":epoch(state)?,"revision":rev(state)?});
        if self
            .db
            .rows(STATE)
            .update_one(q, doc! {"$inc":{"loadoutFence":1}})
            .session(&mut *self.tx)
            .await
            .map_err(mongo)?
            .matched_count
            != 1
        {
            return Err(conflict());
        }
        Ok(())
    }
}
impl Catalogs {
    pub(super) async fn prune_star_in_session(&self, u: &str, a: &str, tx: &mut Tx) -> Result<()> {
        let mut w = Work::new(self, u, a, tx);
        let state = w.get(STATE, doc! {}).await?;
        if !state.is_null() {
            w.fence(&state).await?
        }
        let wear = w.get(WEAR, doc! {}).await?;
        if !wear.is_null() {
            let game = self.account(u, a, Some(w.tx)).await?;
            w.reconcile(&game, &wear, &state, &[], None).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn star_sync_inherits_only_from_unversioned_preset_writers() {
        let mut row = doc! {"scope":[10001,10002,20004],"presetKind":"YUANASSIST"};
        assert!(!granted(&row, 30003));
        assert!(!granted(&row, 30005));
        let old = doc! {"scope":[10001,10002,20004,30005],"presetKind":"YUANASSIST"};
        assert!(granted(&old, 30003));
        let remark = doc! {"scope":[10001,10002,20004,30005],"remark":"YuanAssist"};
        assert!(!granted(&remark, 30003));
        row.extend(doc!{"authorizationVersion":1_i64,"grantEvidence":"confirmed-v1","grantedScopes":[30005]});
        assert!(granted(&row, 30005));
        assert!(!granted(&row, 30004));
        assert!(granted(&row, 30003));
        row.insert("presetRevision", 1);
        assert!(!granted(&row, 30003));
        row.insert("grantedScopes", vec![30003, 30005]);
        assert!(granted(&row, 30003));
        row.remove("presetKind");
        row.insert("remark", "YuanAssist");
        assert!(!granted(&row, 30003));
        assert!(!granted(&row, 30005));
        assert!(granted(&doc! {"scope":[30003]}, 30003));
        assert!(!granted(
            &doc! {"scope":[30003],"authorizationVersion":1_i64},
            30003
        ));
    }
    #[test]
    fn snapshot_keeps_nullable_bson_quantities_and_target_arrays() {
        let v = json!({"inventory":[{"instance_id":"a","name":"x","kind":"main","level":10,"quality":"white","breakthrough_stage":null}],"plan_targets":[{"instance_id":"a","target_level":30}],"experience":{"purple":0},"bag":{},"share_game_since":"private"});
        let d = snapshot_doc(&v).unwrap();
        assert!(!d.contains_key("shareGameSince"));
        assert_eq!(
            d.get_document("experience").unwrap(),
            &doc! {"orange":null,"purple":0,"white":null}
        );
        let row = d.get_array("inventory").unwrap()[0].as_document().unwrap();
        assert!(!row.contains_key("breakthroughStage"));
        assert_eq!(row.get_i32("level").unwrap(), 10);
        assert_eq!(snapshot(&read(d).unwrap()), snapshot(&v));
    }
}
