use super::*;
use base64::{
    Engine,
    engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD},
};
use chrono::NaiveDate;
use yuanhub_application::yearreview::{Read, Scope, Unavailable};
pub(super) struct Page<'a> {
    batch: bool,
    pool: Option<&'a str>,
    cursor: Option<&'a str>,
    limit: i32,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    order: &'a str,
}
impl<'a> Page<'a> {
    pub(super) fn parse(c: &'a Request) -> Result<Option<Self>> {
        if c.op == Op::Archive {
            return Ok(None);
        }
        let batch = c.op == Op::Batches;
        let date = |key| {
            if batch {
                Ok(None)
            } else {
                c.param(key)
                    .filter(|x| !x.is_empty())
                    .map(|x| {
                        x.split(',')
                            .next()
                            .unwrap_or("")
                            .parse()
                            .map_err(|_| binding())
                    })
                    .transpose()
            }
        };
        Ok(Some(Self {
            batch,
            pool: c.param("pool_id"),
            cursor: c.param("cursor"),
            limit: c.int("limit", 50)?,
            from: date("date_from")?,
            to: date("date_to")?,
            order: if batch {
                "desc"
            } else {
                c.param("order").filter(|x| !x.is_empty()).unwrap_or("desc")
            },
        }))
    }
    fn filter(&self, user: &str, a: &Archive, scope: &str) -> Result<Document> {
        let mut q = owner(user, &a.account_id, doc! {"deletedAt":null});
        if let Some(id) = self.pool {
            q.insert("poolId", id);
        }
        let mut and = vec![];
        if self.from.is_some() || self.to.is_some() {
            let mut dates = doc! {"$ne":null};
            let mut old = doc! {"$type":"date"};
            if let Some(d) = self.from {
                dates.insert("$gte", d.to_string());
                old.insert("$gte", local_midnight(&d.to_string())?);
            }
            if let Some(d) = self.to {
                dates.insert("$lte", d.to_string());
                old.insert(
                    "$lt",
                    local_midnight(&d.succ_opt().ok_or_else(binding)?.to_string())?,
                );
            }
            and.push(doc! {"$or":[{"acquiredDate":dates},{"acquiredDate":old}]});
        }
        if let Some(t) = self.cursor {
            let bad = || invalid("分页游标不正确，请重新加载");
            if len(t) > 2048 {
                return Err(bad());
            }
            let bytes = URL_SAFE_NO_PAD
                .decode(t)
                .or_else(|_| URL_SAFE.decode(t))
                .map_err(|_| bad())?;
            let v: Value = serde_json::from_slice(&bytes).map_err(|_| bad())?;
            if v["scope"] != scope
                || !v["id"].is_string()
                || if self.batch {
                    !v["created"].is_string()
                } else {
                    !v["order"].is_i64()
                }
            {
                return Err(invalid("分页游标不属于当前账号或筛选，请重新加载"));
            }
            if v["revision"]
                .as_i64()
                .or_else(|| s(&v["revision"]).parse().ok())
                != Some(a.archive_revision)
            {
                return Err(conflict("档案已变化，请重新加载第一页"));
            }
            let id = s(&v["id"]);
            if self.batch {
                let stamp = s(&v["created"])
                    .parse::<chrono::DateTime<Utc>>()
                    .map_err(|_| invalid("分页游标日期不正确，请重新加载"))?;
                let date = DateTime::from_millis(stamp.timestamp_millis());
                and.push(doc!{"$or":[{"createdAt":{"$lt":date}},{"createdAt":date,"batchId":{"$lt":id}}]})
            } else {
                let n = v["order"].as_i64().ok_or_else(bad)?;
                let op = if self.order == "asc" { "$gt" } else { "$lt" };
                and.push(doc! {"$or":[{"sortOrder":{op:n}},{"sortOrder":n,"eventId":{op:id}}]})
            }
        }
        if !and.is_empty() {
            q.insert("$and", and);
        }
        Ok(q)
    }
}
impl Catalogs {
    pub(super) async fn page_recruitment(
        &self,
        p: Page<'_>,
        u: &str,
        g: &str,
        a: &Archive,
        c: &Catalog,
        tx: &mut Tx,
    ) -> Result<Value> {
        if !matches!(p.order, "asc" | "desc") {
            return Err(invalid("排序只允许asc或desc"));
        }
        if !(1..=100).contains(&p.limit) || p.from.zip(p.to).is_some_and(|(x, y)| x > y) {
            return Err(invalid(if p.batch {
                "分页数量须为1至100"
            } else {
                "分页数量或日期范围不正确"
            }));
        }
        if let Some(id) = p.pool
            && !c
                .project(a.pools.clone(), (a.game_snapshot == g).then_some(g))
                .iter()
                .any(|x| x.pool_id == id)
        {
            return Err(missing("pool"));
        }
        let scope = digest::command(&if p.batch {
            json!(["batches", u, a.account_id, p.pool])
        } else {
            json!([u, a.account_id, p.pool, p.from, p.to, p.order])
        })?;
        let dir = if p.order == "asc" { 1 } else { -1 };
        let (table, sort) = if p.batch {
            (BATCHES, doc! {"createdAt":-1,"batchId":-1})
        } else {
            (EVENTS, doc! {"sortOrder":dir,"eventId":dir})
        };
        let mut cursor = self
            .rows(table)
            .find(p.filter(u, a, &scope)?)
            .sort(sort)
            .limit(i64::from(p.limit) + 1)
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        let mut items = Vec::<Value>::new();
        let mut next = None;
        while let Some(d) = cursor.next(&mut *tx).await {
            let d = d.map_err(mongo)?;
            if items.len() == p.limit as usize {
                let last = items.last().ok_or_else(storage)?;
                let v = if p.batch {
                    json!({"scope":scope,"revision":a.archive_revision,"created":last["created_at"],"id":last["batch_id"]})
                } else {
                    json!({"scope":scope,"revision":a.archive_revision,"order":last["sort_order"],"id":last["event_id"]})
                };
                next = Some(URL_SAFE_NO_PAD.encode(v.to_string()));
                break;
            }
            items.push(if p.batch {
                json!(decode::<Batch>(d)?)
            } else {
                let mut e = decode::<Event>(d)?;
                c.event(&mut e, &a.temporary_agents);
                json!(e)
            })
        }
        Ok(json!({"items":items,"next_cursor":next,"archive_revision":a.archive_revision}))
    }
    pub(in crate::catalogs) async fn annual_draws(
        &self,
        s: &Scope<'_>,
    ) -> Read<(Value, Read<Value>)> {
        let fail = |_: Error| Unavailable;
        let row = self
            .rows(ARCHIVES)
            .find_one(owner(s.user, s.id, doc! {"gameSnapshot":s.game}))
            .await
            .map_err(|_| Unavailable)?;
        let mut pools = vec![];
        let mut temp = vec![];
        if let Some(row) = row {
            let a: Archive = decode(row).map_err(fail)?;
            temp = a.temporary_agents;
            pools = a
                .pools
                .into_iter()
                .filter(|p| p.view().game == s.game)
                .collect();
            if !pools.is_empty() {
                pools = self
                    .read_directory()
                    .await
                    .map_err(fail)?
                    .project(pools, None)
            }
        }
        let mut draws = annual::Draws::new(pools, &temp, &s.period);
        let ids = draws.ids();
        if !ids.is_empty() {
            let mut q = owner(s.user, s.id, doc! {"deletedAt":null,"poolId":{"$in":ids}});
            for t in [BATCHES, EVENTS] {
                if t == EVENTS {
                    q.insert("poolSnapshot.game", s.game);
                }
                let mut cursor = self
                    .rows(t)
                    .find(q.clone())
                    .batch_size(256)
                    .await
                    .map_err(|_| Unavailable)?;
                while cursor.advance().await.map_err(|_| Unavailable)? {
                    let d = cursor.deserialize_current().map_err(|_| Unavailable)?;
                    if t == BATCHES {
                        draws.batch(decode(d).map_err(fail)?)?
                    } else {
                        draws.event(decode(d).map_err(fail)?)?
                    }
                }
            }
        }
        Ok(draws.finish())
    }
}

impl Catalogs {
    pub(in crate::catalogs) async fn first_recruitment_in(
        &self,
        mut owner: Document,
        g: &str,
        id: &str,
        tx: &mut Tx,
    ) -> Result<Value> {
        let Some(row) = self
            .rows(ARCHIVES)
            .find_one(owner.clone())
            .session(&mut *tx)
            .await
            .map_err(mongo)?
        else {
            return Ok(Value::Null);
        };
        let a: Archive = decode(row)?;
        if a.game_snapshot != g {
            return Ok(Value::Null);
        }
        owner.extend(doc! {"deletedAt":null,"acquiredDate":{"$ne":null},"poolSnapshot.game":g});
        let mut cursor = self
            .rows(EVENTS)
            .find(owner)
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        let mut first: Option<(String, i64, String)> = None;
        let mut catalog = None;
        while let Some(d) = cursor.next(&mut *tx).await {
            let mut e: Event = decode(d.map_err(mongo)?)?;
            let day = e.acquired_date.take().ok_or_else(storage)?;
            if first
                .as_ref()
                .is_some_and(|(d, n, _)| (d, *n) <= (&day, e.sort_order))
            {
                continue;
            }
            let name = e.pool_snapshot.name.clone();
            if catalog.is_none() {
                catalog = Some(self.recruit_catalog(tx).await?)
            }
            catalog
                .as_ref()
                .ok_or_else(storage)?
                .event(&mut e, &a.temporary_agents);
            let agent = &e.agent_snapshot.agent_id;
            let resolved = e
                .pool_snapshot
                .up_agents
                .iter()
                .find(|x| &x.id == agent)
                .and_then(|x| x.operator_id.as_ref())
                .or_else(|| {
                    a.temporary_agents
                        .iter()
                        .rev()
                        .find(|t| &t.agent_id == agent)?
                        .mapped_agent_id
                        .as_ref()
                })
                .unwrap_or(agent);
            if resolved == id {
                first = Some((day, e.sort_order, name))
            }
        }
        Ok(first.map_or(
            Value::Null,
            |(date, _, name)| json!({"date":date,"pool_name":name}),
        ))
    }
}

impl Catalogs {
    pub(super) async fn export_recruitment(&self, u: &str, a: &str) -> Result<Value> {
        let mut tx = self.begin().await?;
        let game = self.account(u, a, Some(&mut tx)).await?;
        let (archive, _) = self.recruit_archive(u, a, &game, &mut tx).await?;
        let (events, batches) = self.recruit_history_rows(u, a, &mut tx).await?;
        let catalog = self.recruit_catalog(&mut tx).await?;
        let backup = exchange::Backup::export(archive, events, batches, &catalog, Utc::now())?;
        tx.commit_transaction().await.map_err(mongo)?;
        Ok(json!(backup))
    }
    pub(super) async fn recruit_history_rows(
        &self,
        u: &str,
        a: &str,
        tx: &mut Tx,
    ) -> Result<(Vec<Event>, Vec<Batch>)> {
        let mut events = vec![];
        let mut batches = vec![];
        for (table, sort) in [
            (EVENTS, doc! {"sortOrder":1,"eventId":1}),
            (BATCHES, doc! {"createdAt":1,"batchId":1}),
        ] {
            let mut cursor = self
                .rows(table)
                .find(owner_filter(u, a))
                .sort(sort)
                .limit(20001)
                .session(&mut *tx)
                .await
                .map_err(mongo)?;
            while let Some(row) = cursor.next(&mut *tx).await {
                let row = row.map_err(mongo)?;
                if table == EVENTS {
                    events.push(decode(row)?)
                } else {
                    batches.push(decode(row)?)
                }
                if events.len().max(batches.len()) > 20000 {
                    return Err(invalid(
                        "完整档案超过20000条记录上限，不能截断备份或部分导入",
                    ));
                }
            }
        }
        Ok((events, batches))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_checks_scope_revision_and_direction() {
        let a: Archive = serde_json::from_value(
            json!({"account_id":"a","game_snapshot":"如鸢","archive_revision":3}),
        )
        .unwrap();
        let cursor =
            URL_SAFE_NO_PAD.encode(r#"{"scope":"scope","revision":3,"order":4,"id":"event"}"#);
        let p = Page {
            batch: false,
            pool: None,
            cursor: Some(&cursor),
            limit: 5,
            from: None,
            to: None,
            order: "asc",
        };
        let q = p.filter("u", &a, "scope").unwrap();
        assert_eq!(q.get_str("userId").unwrap(), "u");
        assert_eq!(q.get_str("accountId").unwrap(), "a");
        assert_eq!(
            q.get_array("$and").unwrap()[0]
                .as_document()
                .unwrap()
                .get_array("$or")
                .unwrap()[0],
            Bson::Document(doc! {"sortOrder":{"$gt":4_i64}})
        );
        assert_eq!(p.filter("u", &a, "other").unwrap_err().0, 422);
        assert_eq!(
            p.filter(
                "u",
                &Archive {
                    archive_revision: 4,
                    ..a
                },
                "scope"
            )
            .unwrap_err()
            .0,
            409
        );
    }
}
