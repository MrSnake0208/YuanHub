use super::*;
use base64::{
    Engine,
    engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD},
};
use chrono::SecondsFormat;

fn invalid_query() -> Error {
    err(422, "invalid_mailbox_history_query", "邮件历史查询参数无效")
}
fn stamp(t: Time) -> String {
    t.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}
type Position = (Time, i64);
struct Range {
    from: Time,
    to: Time,
    context: String,
}
impl Range {
    fn new(user: &str, account: &str, from: Time, to: Time) -> Result<Self> {
        if from >= to {
            return Err(invalid_query());
        }
        let context = format!("{user}\n{account}\n{}\n{}", stamp(from), stamp(to));
        Ok(Self { from, to, context })
    }
    fn decode(&self, cursor: &str) -> Result<Position> {
        if cursor.len() > 2048 {
            return Err(invalid_query());
        }
        let bytes = URL_SAFE_NO_PAD
            .decode(cursor)
            .or_else(|_| URL_SAFE.decode(cursor))
            .map_err(|_| invalid_query())?;
        let value = std::str::from_utf8(&bytes).map_err(|_| invalid_query())?;
        let parts = value.split('\n').collect::<Vec<_>>();
        if parts.len() != 6 || parts[..4].join("\n") != self.context {
            return Err(invalid_query());
        }
        let at = instant(parts[4], "effective_at").map_err(|_| invalid_query())?;
        let version = parts[5].parse::<i64>().map_err(|_| invalid_query())?;
        if at < self.from || at >= self.to || version < 0 {
            return Err(invalid_query());
        }
        Ok((at, version))
    }
    fn encode(&self, (at, v): Position) -> String {
        URL_SAFE_NO_PAD.encode(format!("{}\n{}\n{v}", self.context, stamp(at)))
    }
}
impl Mailbox<'_> {
    pub(super) async fn markers(&mut self) -> Result<(i64, i64)> {
        let revision = self
            .store
            .revision(self.user, self.account, self.tx)
            .await?;
        let n = self
            .store
            .rows(LOG)
            .count_documents(self.query(doc! {}))
            .session(&mut *self.tx)
            .await
            .map_err(self.map_error)?;
        Ok((revision, i64::try_from(n).map_err(discard)?))
    }
    async fn missing_history(&mut self, version: i64) -> Result<bool> {
        Ok(!self.exists(MAIL_HISTORY, doc! {"version":version}).await?)
    }
    pub(super) async fn record_history(
        &mut self,
        before: &Reserve,
        after: &Reserve,
        kind: &str,
        id: Option<&str>,
    ) -> Result<()> {
        let rows = self.store.rows(MAIL_HISTORY);
        if before.updated.is_some()
            && before.version > 0
            && self.missing_history(before.version).await?
        {
            rows.insert_one(snapshot(self.user, self.account, before, "baseline", None)?)
                .session(&mut *self.tx)
                .await
                .map_err(self.map_error)?;
        }
        rows.insert_one(snapshot(self.user, self.account, after, kind, id)?)
            .session(&mut *self.tx)
            .await
            .map_err(self.map_error)?;
        Ok(())
    }
    pub(super) async fn history(&mut self, c: &Command) -> Result<Value> {
        let from = instant(c.require("from")?, "from")?;
        let to = instant(c.require("to")?, "to")?;
        let limit = c
            .param("limit")
            .filter(|v| !v.is_empty())
            .unwrap_or("100")
            .trim()
            .parse::<i32>()
            .map_err(|_| schema("Invalid request parameter"))?;
        if !(1..=100).contains(&limit) {
            return Err(invalid_query());
        }
        let range = Range::new(self.user, self.account, from, to)?;
        let after = c.param("cursor").map(|s| range.decode(s)).transpose()?;
        let r = self.load(false).await?;
        let (rev, count) = self.markers().await?;
        let mut q = self.query(doc! {"effectiveAt":{"$gte":date(from),"$lt":date(to)}});
        if let Some((at, v)) = after {
            q.extend(doc!{"$or":[{"effectiveAt":{"$gt":date(at)}},{"effectiveAt":date(at),"version":{"$gt":v}}]});
        }
        let mut cur = self
            .store
            .rows(MAIL_HISTORY)
            .find(q)
            .sort(doc! {"effectiveAt":1,"version":1})
            .limit(i64::from(limit) + 1)
            .session(&mut *self.tx)
            .await
            .map_err(self.map_error)?;
        let mut rows = vec![];
        while let Some(row) = cur.next(&mut *self.tx).await {
            let d = row.map_err(self.map_error)?;
            rows.push(((time(&d, "effectiveAt")?, number(&d, "version")?), d));
        }
        if let Some(t) = r.updated
            && r.version > 0
            && (from..to).contains(&t)
            && after.is_none_or(|p| (t, r.version) > p)
            && self.missing_history(r.version).await?
        {
            rows.push((
                (t, r.version),
                snapshot(self.user, self.account, &r, "baseline", None)?,
            ));
            rows.sort_by_key(|(p, _)| *p);
        }
        let next = (rows.len() > limit as usize).then(|| range.encode(rows[limit as usize - 1].0));
        rows.truncate(limit as usize);
        let ids = rows
            .iter()
            .filter_map(|(_, d)| d.get_str("recordId").ok())
            .collect::<Vec<_>>();
        let mut deleted = HashSet::new();
        if !ids.is_empty() {
            let q = self.query(doc! {"recordId":{"$in":ids}});
            let mut cur = self
                .store
                .rows(TRASH)
                .find(q)
                .projection(doc! {"recordId":1,"_id":0})
                .session(&mut *self.tx)
                .await
                .map_err(self.map_error)?;
            while let Some(row) = cur.next(&mut *self.tx).await {
                deleted.insert(text(&row.map_err(self.map_error)?, "recordId")?.to_owned());
            }
        }
        let mut entries = vec![];
        for ((at, version), d) in rows {
            let id = string(&d, "recordId")?;
            entries.push(json!({"version":version,"effective_at":at,"kind":text(&d,"kind")?,
                "white_coin_mails":codec::mails(&d)?,"fu_chuan_mail_count":number(&d,"fuChuanMailCount")?,
                "record_id":id,"claim_deleted":id.as_ref().is_some_and(|s|deleted.contains(s))}));
        }
        Ok(
            json!({"account_id":self.account,"entries":entries,"next_cursor":next,"version":r.version,
            "inventory_revision":rev,"inventory_record_count":count}),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_binds_owner_account_window_and_position() {
        let from = Time::from_timestamp_millis(0).unwrap();
        let to = Time::from_timestamp_millis(900).unwrap();
        let r = Range::new("u", "a", from, to).unwrap();
        let s = r.encode((from, 1));
        assert_eq!(r.decode(&s).unwrap(), (from, 1));
        for other in [
            Range::new("v", "a", from, to),
            Range::new("u", "b", from, to),
            Range::new("u", "a", from, to + chrono::Duration::seconds(1)),
        ] {
            assert!(other.unwrap().decode(&s).is_err());
        }
        assert!(r.decode(&r.encode((to, 2))).is_err());
        assert!(r.decode(&r.encode((from, -1))).is_err());
    }
}
