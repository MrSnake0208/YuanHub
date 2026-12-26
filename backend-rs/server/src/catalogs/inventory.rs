use super::{Catalogs, owner_filter};
use chrono::{SubsecRound, Utc};
use mongodb::{
    ClientSession as Tx,
    bson::{Bson, DateTime, Document, doc},
    error::Error as MongoError,
};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;
use yuanhub_application::inventory::{Op::*, *};
mod catalog;
pub(super) mod exchange;
mod history;
mod mail;
mod reports;
mod resources;
mod rows;
pub(super) use catalog::Items;
pub(super) use rows::record_doc;
use rows::*;
const STOCK: &str = "inventory_current";
pub(super) const LOG: &str = "inventory_records";
const TRASH: &str = "inventory_deleted_records";
const FAV: &str = "inventory_agent_favorites";
pub(super) const REV: &str = "inventory_revision";
const ITEMS: &str = "entity_catalog";
const MAIL_HISTORY: &str = "mailbox_reserve_history";
const DELIVERIES: &str = "mailbox_deliveries";
pub(super) const MAIL_OWNED: &[&str] = &[MAIL_HISTORY, DELIVERIES];
pub(super) const OWNED: &[&str] = &[STOCK, LOG, TRASH, FAV];
fn failure(e: MongoError) -> Error {
    if e.contains_label("UnknownTransactionCommitResult") {
        return err(503, "commit_unknown", "结果尚未确认，请原样重试");
    }
    match super::mongo(e).1["code"].as_str().unwrap_or_default() {
        "duplicate" => err(409, "duplicate", "记录重复"),
        "conflict" => busy(),
        _ => storage(),
    }
}
fn busy() -> Error {
    err(409, "inventory_busy", "库存正在更新，请稍后重试")
}
fn missing() -> Error {
    err(404, "account_not_found", "Account not found")
}
fn scoped(user: &str, account: &str, extra: Document) -> Document {
    let mut q = owner_filter(user, account);
    q.extend(extra);
    q
}
fn discard<T>(_: T) -> Error {
    storage()
}
fn now() -> Time {
    Utc::now().trunc_subsecs(3)
}
#[async_trait::async_trait]
impl Store for Catalogs {
    async fn execute(&self, mut c: Command) -> Result<Value> {
        match c.op {
            Import | Preview | Annotate => {
                let mode = match c.op {
                    Preview => Mode::Preview,
                    Annotate => Mode::Annotate(
                        c.body["expected_inventory_revision"]
                            .as_i64()
                            .filter(|n| (0..=9007199254740990).contains(n))
                            .ok_or_else(invalid)?,
                    ),
                    _ => Mode::Import,
                };
                let body = if c.op == Annotate {
                    c.body["document"].take()
                } else {
                    c.body
                };
                self.inventory_exchange(&c.user, Exchange::parse(body, mode)?, mode)
                    .await
            }
            ImageHosts => Ok(json!(self.images.hosts)),
            Create | Update | Admin | Catalog => self.item_catalog(&c).await,
            Export => self.inventory_export(&c).await,
            Delete | Restore | Correct | CorrectRewards | Undo => self.edit_history(&c).await,
            Draw | DrawContext => self.resources(&c).await,
            op if op.mailbox() => self.mailbox(&c).await,
            _ => {
                let a = c.account()?;
                self.game(&c.user, a, None).await?;
                match c.op {
                    Current | Summary => self.current_stock(&c, a).await,
                    Records => self.page(&c, a).await,
                    Acquired | ByDay => self.acquired(&c, a).await,
                    Favorites | AddFavorite | RemoveFavorite => self.favorite(&c, a).await,
                    _ => Err(storage()),
                }
            }
        }
    }
    async fn icon(&self, id: &str, revision: &str) -> Result<Option<Vec<u8>>> {
        let d = self
            .rows(ITEMS)
            .find_one(doc! {"entityType":"item","entityId":id,"iconRevision":revision})
            .await
            .map_err(failure)?;
        Ok(d.and_then(|v| v.get_binary_generic("iconBytes").ok().cloned()))
    }
}
#[async_trait::async_trait]
impl LinkedWrites for Catalogs {
    type Tx = Tx;
    async fn consume_daily(&self, user: &str, record: &Record, tx: &mut Tx) -> Result<Option<i64>> {
        let Some(day) = mailbox::monthly_day(record)? else {
            return Ok(None);
        };
        mail::Mailbox::new(self, user, &record.account_id, tx)
            .consume(record, day)
            .await
    }
    async fn operator(&self, _: &str, _: &str, _: &mut Tx) -> Result<()> {
        Err(unavailable())
    }
    async fn star(&self, user: &str, account: &str, tx: &mut Tx) -> Result<()> {
        self.prune_star_in_session(user, account, tx)
            .await
            .map_err(|e| if e.0 == 409 { busy() } else { storage() })
    }
}
impl Catalogs {
    async fn game(&self, u: &str, a: &str, tx: Option<&mut Tx>) -> Result<String> {
        self.account(u, a, tx)
            .await
            .map_err(|e| if e.0 == 404 { missing() } else { storage() })
    }
    async fn changed(&self, u: &str, a: &str, name: &str) {
        self.accounts
            .publish(
                u,
                a,
                name,
                &Uuid::new_v4().to_string(),
                json!({"account_id":a}),
            )
            .await;
    }
    pub(super) async fn load_stock(&self, u: &str, a: &str, t: &str, tx: &mut Tx) -> Result<Stock> {
        self.rows(STOCK)
            .find_one(scoped(u, a, doc! {"entityType":t}))
            .session(tx)
            .await
            .map_err(failure)?
            .as_ref()
            .map(stock)
            .transpose()
            .map(Option::unwrap_or_default)
    }
    pub(super) async fn save_stock(
        &self,
        u: &str,
        a: &str,
        t: &str,
        s: &Stock,
        tx: &mut Tx,
    ) -> Result<()> {
        let q = scoped(u, a, doc! {"entityType":t});
        let mut d = stock_doc(u, a, t, s)?;
        let id = d.remove("_id").ok_or_else(storage)?;
        let rows = self.rows(STOCK);
        if rows
            .replace_one(q, d.clone())
            .session(&mut *tx)
            .await
            .map_err(failure)?
            .matched_count
            == 0
        {
            d.insert("_id", id);
            rows.insert_one(d).session(tx).await.map_err(failure)?;
        }
        Ok(())
    }
    pub(super) async fn revision(&self, u: &str, a: &str, tx: &mut Tx) -> Result<i64> {
        self.rows(REV)
            .find_one(owner_filter(u, a))
            .session(tx)
            .await
            .map_err(failure)?
            .as_ref()
            .map(|d| number(d, "revision"))
            .transpose()
            .map(Option::unwrap_or_default)
    }
    pub(super) async fn bump(
        &self,
        u: &str,
        a: &str,
        expected: Option<i64>,
        tx: &mut Tx,
    ) -> Result<i64> {
        self.bump_at(u, a, expected, DateTime::now(), tx).await
    }
    pub(super) async fn bump_at(
        &self,
        u: &str,
        a: &str,
        expected: Option<i64>,
        at: DateTime,
        tx: &mut Tx,
    ) -> Result<i64> {
        let old = self.revision(u, a, tx).await?;
        if expected.is_some_and(|n| n != old) {
            return Err(busy());
        }
        let next = old.checked_add(1).ok_or_else(storage)?;
        let key = format!("{u}:{a}");
        let q = scoped(u, a, doc! {"_id":&key,"revision":old});
        let mut d = doc! {"userId":u,"accountId":a,"revision":next,"updatedAt":at};
        if expected.is_none() {
            d.insert("_class", class("InventoryRevision"));
        }
        if self
            .rows(REV)
            .update_one(q, doc! {"$set":&d})
            .session(&mut *tx)
            .await
            .map_err(failure)?
            .matched_count
            == 0
        {
            if old != 0 {
                return Err(busy());
            }
            d.insert("_id", key);
            self.rows(REV)
                .insert_one(d)
                .session(tx)
                .await
                .map_err(failure)?;
        }
        Ok(next)
    }
    async fn current_stock(&self, c: &Command, a: &str) -> Result<Value> {
        let mut q = owner_filter(&c.user, a);
        if let Some(t) = if c.op == Summary {
            Some("item")
        } else {
            c.entity()?
        } {
            q.insert("entityType", t);
        }
        let mut cursor = self
            .rows(STOCK)
            .find(q)
            .sort(doc! {"updatedAt":-1})
            .await
            .map_err(failure)?;
        let mut out = vec![];
        while cursor.advance().await.map_err(failure)? {
            let row: Document = cursor.deserialize_current().map_err(discard)?;
            let s = stock(&row)?;
            if c.op == Summary {
                let full = s.full.is_some();
                let mut key_resources = HashMap::new();
                for id in ["baijinbi", "fuchuan", "tianjifuchuan", "zhuyu"] {
                    if let Some(entry) = s.entries.get(id).filter(|b| b.count >= 0) {
                        key_resources.insert(id, entry.count);
                    }
                }
                return Ok(json!({
                    "inventory_kind_count": s.entries.values().filter(|b| b.count > 0).count(),
                    "inventory_recorded": (full || s.entries.values().any(|b| b.count >= 0)).then_some(true),
                    "inventory_has_full_baseline": full,
                    "key_resources": key_resources
                }));
            }
            out.push(json!({"user_id":c.user,"account_id":a,"entity_type":text(&row,"entityType")?,"full_baseline_at":s.full,"entries":s.entries,"updated_at":s.updated}));
        }
        if c.op == Summary {
            return Ok(
                json!({"inventory_kind_count":0,"inventory_recorded":false,"inventory_has_full_baseline":false,"key_resources":{}}),
            );
        }
        Ok(Value::Array(out))
    }
}
