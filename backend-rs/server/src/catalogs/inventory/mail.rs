use super::*;
use chrono::NaiveDate;
use exchange::Change;
use mailbox::{
    Claim, KINDS, Kind, MONTHLY, Mail, Reserve, Save, Schedule, business_day, conflict, day,
    stale_reserve, start,
};
use std::{collections::BTreeMap, time::Duration};
mod codec;
mod history;
use codec::{embedded, reserve, snapshot};

fn mail_time() -> Result<Time> {
    #[cfg(feature = "parity-clock")]
    if let Some(at) = yuanhub_application::parity_time().map_err(|_| storage())? {
        return Ok(at);
    }
    Ok(super::now())
}

// Kotlin retries sync only for duplicate keys and explicitly transient transactions.
fn sync_failure(e: MongoError) -> Error {
    let transient = e.contains_label("TransientTransactionError");
    let mapped = failure(e);
    if mapped.code == "inventory_busy" && !transient {
        storage()
    } else {
        mapped
    }
}

/// Every query is scoped to the same authenticated owner and uses the caller's Hub session.
pub(super) struct Mailbox<'a> {
    store: &'a Catalogs,
    user: &'a str,
    account: &'a str,
    tx: &'a mut Tx,
    map_error: fn(MongoError) -> Error,
}
impl Catalogs {
    pub(super) async fn mailbox(&self, c: &Command) -> Result<Value> {
        let result = self.mailbox_attempt(c).await;
        if let Err(e) = &result
            && c.op == MailClaim
            && matches!(e.code, "inventory_busy" | "duplicate" | "mailbox_claim_conflict")
        {
            let claim = Claim::parse(&c.body)?;
            for ms in [0, 10, 30, 60] {
                if ms > 0 { tokio::time::sleep(Duration::from_millis(ms)).await; }
                let mut tx = self.begin().await.map_err(discard)?;
                let mut m = Mailbox::new(self, &c.user, c.account()?, &mut tx);
                // The ID binds the operation, expected version and selected quantities.
                // Require both sides of the committed claim. Do not settle or re-import.
                if m.exists(LOG, doc! {"recordId":&claim.id}).await?
                    && m.exists(MAIL_HISTORY, doc! {"recordId":&claim.id,"kind":"claim"}).await?
                {
                    return Ok(m.load(true).await?.response(c.account()?, None));
                }
            }
        }
        result
    }

    async fn mailbox_attempt(&self, c: &Command) -> Result<Value> {
        let u = &c.user;
        let a = c.account()?;
        if c.op == MailDaily {
            let day = c.require("day")?;
            let mut session = self.db.client().start_session().await.map_err(failure)?;
            return Mailbox::new(self, u, a, &mut session).daily(day).await;
        }
        if c.op == MailSync {
            for attempt in 0..5 {
                match self.sync_mail(u, a).await {
                    Ok(()) => break,
                    Err(e) if matches!(e.code, "duplicate" | "inventory_busy") => {
                        if attempt == 4 {
                            return Err(conflict("邮件正在更新，请重新读取"));
                        }
                        let ms = (10_u64 << attempt) + rand::random_range(0..=15_u64);
                        tokio::time::sleep(Duration::from_millis(ms)).await;
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        let mut tx = self.begin().await.map_err(discard)?;
        let mut m = Mailbox::new(self, u, a, &mut tx);
        let mut events = vec![];
        let mut seed = None;
        let result = match c.op {
            MailCurrent | MailSync => {
                let r = m.load(false).await?;
                r.response(a, Some(m.markers().await?))
            }
            MailHistory => m.history(c).await?,
            MailSave => {
                let initial = m.load(false).await?;
                let save = Save::parse(&c.body)?;
                let before = m.settle(initial).await?;
                let at = mail_time()?;
                if let Some(mut after) = save.replacement(&before, at)? {
                    m.manual(&mut after, &save.included, business_day(at))
                        .await?;
                    after.validate_capacity()?;
                    m.replace(&before, &after, stale_reserve()).await?;
                    m.reduce(&before, &after, "adjusted").await?;
                    let kind = if before.updated.is_none() {
                        "baseline"
                    } else {
                        "adjustment"
                    };
                    m.record_history(&before, &after, kind, None).await?;
                    let saved = m.settle(after).await?;
                    events.push(Change::Mailbox(a.into(), saved.version));
                    saved.response(a, None)
                } else {
                    before.response(a, None)
                }
            }
            MailClaim => {
                let claim = Claim::parse(&c.body)?;
                let initial = m.load(true).await?;
                let version = initial.version;
                let before = m.settle(initial).await?;
                if m.exists(LOG, doc! {"recordId":&claim.id}).await? {
                    if before.version != version {
                        events.push(Change::Mailbox(a.into(), before.version));
                    }
                    before.response(a, None)
                } else {
                    if m.exists(TRASH, doc! {"recordId":&claim.id}).await? {
                        return Err(conflict("领取记录已删除，请到最近记录恢复，不要重新领取"));
                    }
                    let (after, batch) = claim.apply(a, &before, mail_time()?)?;
                    m.replace(
                        &before,
                        &after,
                        conflict("邮件储备已变更或账号已删除，请重新读取"),
                    )
                    .await?;
                    m.reduce(&before, &after, "claimed").await?;
                    let game = self.game(u, a, Some(m.tx)).await?;
                    seed = self.seed_for_claim(m.tx).await?;
                    let games = BTreeMap::from([(a.to_owned(), game)]);
                    let receipt = self
                        .import_in_session(u, &batch, Mode::Import, &games, m.tx, &mut events)
                        .await?;
                    if receipt["accepted"] != 1 {
                        return Err(storage());
                    }
                    m.record_history(&before, &after, "claim", Some(&claim.id))
                        .await?;
                    events.push(Change::Mailbox(a.into(), after.version));
                    after.response(a, None)
                }
            }
            _ => return Err(storage()),
        };
        tx.commit_transaction().await.map_err(failure)?;
        if let Some(seed) = seed {
            self.claim_seed_committed(seed);
        }
        self.publish_changes(u, events).await;
        Ok(result)
    }
    async fn sync_mail(&self, u: &str, a: &str) -> Result<()> {
        let mut tx = self
            .db
            .client()
            .start_session()
            .await
            .map_err(sync_failure)?;
        tx.start_transaction().await.map_err(sync_failure)?;
        let mut m = Mailbox::new(self, u, a, &mut tx);
        m.map_error = sync_failure;
        let initial = m.load(true).await?;
        let version = initial.version;
        let after = m.settle(initial).await?;
        tx.commit_transaction().await.map_err(sync_failure)?;
        if after.version != version {
            self.publish_changes(u, vec![Change::Mailbox(a.into(), after.version)])
                .await;
        }
        Ok(())
    }
}
impl<'a> Mailbox<'a> {
    pub(super) fn new(
        store: &'a Catalogs,
        user: &'a str,
        account: &'a str,
        tx: &'a mut Tx,
    ) -> Self {
        Self {
            store,
            user,
            account,
            tx,
            map_error: failure,
        }
    }
    fn query(&self, extra: Document) -> Document {
        scoped(self.user, self.account, extra)
    }
    pub(super) async fn exists(&mut self, table: &str, extra: Document) -> Result<bool> {
        Ok(self
            .store
            .rows(table)
            .find_one(self.query(extra))
            .projection(doc! {"_id":1})
            .session(&mut *self.tx)
            .await
            .map_err(self.map_error)?
            .is_some())
    }
    async fn load(&mut self, localized: bool) -> Result<Reserve> {
        let d = self
            .store
            .rows("sub_accounts")
            .find_one(self.query(doc! {}))
            .projection(doc! {"mailboxReserve":1})
            .session(&mut *self.tx)
            .await
            .map_err(self.map_error)?
            .ok_or_else(|| {
                if localized {
                    err(404, "account_not_found", "游戏账号不存在")
                } else {
                    missing()
                }
            })?;
        reserve(&d)
    }
    async fn replace(&mut self, old: &Reserve, after: &Reserve, on_conflict: Error) -> Result<()> {
        let filter = if old.version == 0 {
            doc! {"$or":[{"mailboxReserve":null},{"mailboxReserve.version":0_i64}]}
        } else {
            doc! {"mailboxReserve.version":old.version}
        };
        let result = self
            .store
            .rows("sub_accounts")
            .update_one(
                self.query(filter),
                doc! {"$set":{"mailboxReserve":embedded(after)?}},
            )
            .session(&mut *self.tx)
            .await
            .map_err(self.map_error)?;
        if result.matched_count != 1 {
            return Err(on_conflict);
        }
        Ok(())
    }
    async fn persist(
        &mut self,
        before: &Reserve,
        after: &Reserve,
        kind: &str,
        id: Option<&str>,
    ) -> Result<()> {
        self.replace(before, after, conflict("邮件储备已变更，请重新读取"))
            .await?;
        self.record_history(before, after, kind, id).await
    }
    async fn deliver(&mut self, kind: Kind, amount: i32, date: NaiveDate) -> Result<bool> {
        let day = date.to_string();
        if self
            .exists(DELIVERIES, doc! {"type":kind.key(),"day":&day})
            .await?
        {
            return Ok(false);
        }
        let key = format!("{MONTHLY}{day}");
        let claimed = kind == Kind::Coins
            && (self.exists(LOG, doc! {"recordId":&key}).await?
                || self.exists(TRASH, doc! {"recordId":&key}).await?);
        let state = if claimed { "claimed" } else { "pending" };
        self.store.rows(DELIVERIES).insert_one(doc!{"userId":self.user,"accountId":self.account,
            "type":kind.key(),"day":day,"coinsPerMail":amount,"state":state,"_class":class("MailboxDelivery")})
            .session(&mut *self.tx).await.map_err(self.map_error)?;
        Ok(!claimed)
    }
    async fn manual(
        &mut self,
        r: &mut Reserve,
        included: &HashSet<Kind>,
        today: NaiveDate,
    ) -> Result<()> {
        for kind in KINDS {
            if !included.contains(&kind) {
                continue;
            }
            let s = r
                .schedule(kind)
                .filter(|s| r.count(kind, s.coins_per_mail) > 0)
                .ok_or_else(|| schema("今天已计入封数须有对应月卡和正数封数"))?;
            if s.next() == Some(today) {
                self.deliver(kind, s.coins_per_mail, today).await?;
                r.advance(kind, today, false)?;
            }
        }
        Ok(())
    }
    async fn settle(&mut self, mut r: Reserve) -> Result<Reserve> {
        while let Some(date) = r.due(business_day(mail_time()?)) {
            let before = r.clone();
            for kind in KINDS {
                if let Some(s) = r.schedule(kind).filter(|s| s.next() == Some(date)) {
                    let add = self.deliver(kind, s.coins_per_mail, date).await?;
                    r.advance(kind, date, add)?;
                }
            }
            r.stamp(start(date)?)?;
            self.persist(&before, &r, "accrual", None).await?;
        }
        Ok(r)
    }
    async fn delivery(&mut self, date: NaiveDate) -> Result<Option<Document>> {
        self.store
            .rows(DELIVERIES)
            .find_one(self.query(doc! {"type":"coins","day":date.to_string()}))
            .session(&mut *self.tx)
            .await
            .map_err(self.map_error)
    }
    async fn mark(&mut self, id: &Bson, state: &str) -> Result<()> {
        let res = self
            .store
            .rows(DELIVERIES)
            .update_one(
                self.query(doc! {"_id":id,"state":"pending"}),
                doc! {"$set":{"state":state}},
            )
            .session(&mut *self.tx)
            .await
            .map_err(self.map_error)?;
        if res.matched_count != 1 {
            return Err(conflict("邮件封数已变化，请重新读取"));
        }
        Ok(())
    }
    pub(super) async fn consume(&mut self, r: &Record, date: NaiveDate) -> Result<Option<i64>> {
        let initial = self.load(true).await?;
        let before = self.settle(initial).await?;
        let Some(d) = self.delivery(date).await? else {
            return Ok(None);
        };
        if text(&d, "state")? != "pending" {
            return Err(conflict("该日月卡邮件已领取或已校正，请核对邮件与操作历史"));
        }
        let amount = i32::try_from(number(&d, "coinsPerMail")?).map_err(discard)?;
        let after = before.deduct_daily(r, amount, mail_time()?)?;
        self.mark(d.get("_id").ok_or_else(storage)?, "claimed")
            .await?;
        self.persist(&before, &after, "claim", Some(&r.record_id))
            .await?;
        Ok(Some(after.version))
    }
    async fn reduce(&mut self, before: &Reserve, after: &Reserve, state: &str) -> Result<()> {
        let mut pending = indexmap::IndexMap::<(Kind, i32), Vec<Bson>>::new();
        let mut cursor = self
            .store
            .rows(DELIVERIES)
            .find(self.query(doc! {"state":"pending"}))
            .sort(doc! {"day":1})
            .session(&mut *self.tx)
            .await
            .map_err(self.map_error)?;
        while let Some(row) = cursor.next(&mut *self.tx).await {
            let mut d = row.map_err(self.map_error)?;
            let kind = match text(&d, "type")? {
                "coins" => Kind::Coins,
                "tickets" => Kind::Tickets,
                _ => return Err(storage()),
            };
            let amount = i32::try_from(opt(&d, "coinsPerMail", number)?.unwrap_or_default())
                .map_err(discard)?;
            pending
                .entry((kind, amount))
                .or_default()
                .push(d.remove("_id").ok_or_else(storage)?);
        }
        for ((kind, amount), ids) in pending {
            let n = before.tracked_reductions(after, kind, amount, ids.len());
            for id in ids.iter().take(n) {
                self.mark(id, state).await?;
            }
        }
        Ok(())
    }
    async fn daily(&mut self, s: &str) -> Result<Value> {
        let reserve = self.load(true).await?;
        let date = day(s)?;
        let keys = [
            (
                format!("yuanhub:daily-reward:daily-zhuyu:{s}"),
                "daily-zhuyu",
            ),
            (
                format!("yuanhub:daily-whitecoin:agent-daily:{s}"),
                "agent-daily",
            ),
            (format!("{MONTHLY}{s}"), "monthly-card"),
        ];
        let q=self.query(doc!{"recordId":{"$in":keys.iter().map(|(k,_)|k).collect::<Vec<_>>()},"entityType":"item",
            "effectiveAt":{"$gte":rows::date(start(date)?),"$lt":rows::date(start(date.succ_opt().ok_or_else(storage)?)?)}});
        let mut cur = self
            .store
            .rows(LOG)
            .find(q)
            .projection(doc! {"recordId":1,"_id":0})
            .session(&mut *self.tx)
            .await
            .map_err(self.map_error)?;
        let mut presets = vec![];
        while let Some(row) = cur.next(&mut *self.tx).await {
            let d = row.map_err(self.map_error)?;
            let id = text(&d, "recordId")?;
            presets.push(keys.iter().find(|(k, _)| k == id).ok_or_else(storage)?.1);
        }
        let (claimed, amount) = if let Some(d) = self.delivery(date).await? {
            (
                text(&d, "state")? != "pending",
                Some(number(&d, "coinsPerMail")?),
            )
        } else {
            let today = business_day(mail_time()?);
            (
                false,
                reserve
                    .coins_schedule
                    .filter(|v| {
                        date >= v.start_date && date <= v.end_date && date <= today
                    })
                    .map(|v| i64::from(v.coins_per_mail)),
            )
        };
        Ok(json!({"monthly_claimed":claimed,"monthly_coins":amount,"recorded_presets":presets}))
    }
}
