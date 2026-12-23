use super::*;
use crate::{
    admin::{LOGS, audit},
    auth::user_id,
};
const CONFIG: &str = "recruitment_access_config";
const GRANTS: &str = "recruitment_access_grants";
fn bad(msg: &str) -> Error {
    err(400, "recruitment_access_invalid", msg)
}
fn changed() -> Error {
    err(
        409,
        "recruitment_access_conflict",
        "招募档案访问配置已变化，请刷新后重试",
    )
}
fn mode(d: &Document) -> Result<&str> {
    match d.get("accessMode") {
        None => Ok("LIMITED"),
        Some(Bson::String(v)) if matches!(v.as_str(), "LIMITED" | "PUBLIC") => Ok(v),
        _ => Err(storage()),
    }
}
fn key(d: &Document) -> Result<String> {
    match d.get("_id") {
        Some(Bson::String(s)) => Ok(s.clone()),
        Some(Bson::ObjectId(id)) => Ok(id.to_hex()),
        _ => Err(storage()),
    }
}
fn active(d: &Document) -> Result<bool> {
    match d.get("status") {
        Some(Bson::Int32(n)) => Ok(*n > 0),
        Some(Bson::Int64(n)) => Ok(*n > 0),
        _ => Err(storage()),
    }
}
fn candidate(d: Document) -> Result<Value> {
    Ok(
        json!({"id":key(&d)?,"user_name":d.get_str("userName").map_err(|_|storage())?,"email":d.get_str("email").map_err(|_|storage())?,"activated":active(&d)?}),
    )
}
impl Catalogs {
    async fn recruit_user(&self, id: &str) -> Result<Option<Document>> {
        self.contributions
            .directory
            .users
            .find_one(doc! {"_id":user_id(id),"closure":{"$exists":false}})
            .projection(doc! {"userName":1,"status":1})
            .await
            .map_err(mongo)
    }
    async fn grant_view(&self, d: &Document) -> Result<Value> {
        let id = key(d)?;
        let u = self.recruit_user(&id).await?;
        let row = read(d.clone())?;
        Ok(
            json!({"user_id":id,"user_name":u.as_ref().and_then(|x|x.get_str("userName").ok()).unwrap_or("未知用户"),"activated":u.as_ref().map(active).transpose()?.unwrap_or(false),"granted_by":row["granted_by"],"granted_at":row["granted_at"]}),
        )
    }
    async fn recruit_candidates(&self, c: &Request) -> Result<Value> {
        let q = c.required("q")?.trim();
        let page = c.int("page", 1)?;
        let size = c.int("size", 10)?;
        if q.is_empty() {
            return Err(bad("搜索关键词不能为空"));
        }
        if page < 1 {
            return Err(bad("page 必须大于等于 1"));
        }
        if !(1..=10).contains(&size) {
            return Err(bad("size 必须在 1..10 之间"));
        }
        let users = &self.contributions.directory.users;
        let fields = doc! {"userName":1,"status":1,"email":1};
        let pattern = regex::escape(q);
        if page==1&&q.contains('@')&&let Some(d)=users.find_one(doc!{"closure":{"$exists":false},"status":{"$gt":0},"email":{"$regex":format!("^{pattern}$"),"$options":"i"}}).projection(fields.clone()).await.map_err(mongo)?{return Ok(json!([candidate(d)?]))}
        let pat = doc! {"$regex":pattern,"$options":"i"};
        let mut cur = users
            .find(doc! {"closure":{"$exists":false},"status":{"$gte":1},"$or":[{"userName":pat.clone()},{"email":pat}]})
            .projection(fields)
            .skip((page - 1) as u64 * size as u64)
            .limit(i64::from(size))
            .await
            .map_err(mongo)?;
        let mut out = vec![];
        while cur.advance().await.map_err(mongo)? {
            out.push(candidate(cur.deserialize_current().map_err(mongo)?)?)
        }
        Ok(Value::Array(out))
    }
    async fn change_grant(&self, c: Request) -> Result<Value> {
        let grant = c.op == Op::Grant;
        let q = doc! {"_id":user_id(&c.id)};
        let now = Utc::now();
        let (action, before, after, result) = if grant {
            let u = self
                .recruit_user(&c.id)
                .await?
                .ok_or_else(|| err(404, "recruitment_user_not_found", "用户不存在"))?;
            if !active(&u)? {
                return Err(bad("只能为已激活用户开放招募档案"));
            }
            if let Some(d) = self.rows(GRANTS).find_one(q.clone()).await.map_err(mongo)? {
                return self.grant_view(&d).await;
            }
            let mut d = q.clone();
            d.extend(doc!{"grantedBy":&c.actor,"grantedAt":crate::evidence::date(now),"_class":"com.lhs.share.hub.repository.entity.RecruitmentAccessGrant"});
            if let Err(e) = self.rows(GRANTS).insert_one(d.clone()).await.map_err(mongo) {
                if e.1["code"] != "duplicate" {
                    return Err(e);
                }
                d = self
                    .rows(GRANTS)
                    .find_one(q)
                    .await
                    .map_err(mongo)?
                    .ok_or_else(changed)?;
            }
            (
                "RECRUITMENT_ACCESS_GRANTED",
                doc! {},
                doc! {"recruitmentAccess":{"granted":"true"}},
                Some(d),
            )
        } else {
            if self
                .rows(GRANTS)
                .delete_one(q)
                .await
                .map_err(mongo)?
                .deleted_count
                == 0
            {
                return Ok(json!({}));
            }
            (
                "RECRUITMENT_ACCESS_REVOKED",
                doc! {"recruitmentAccess":{"granted":"true"}},
                doc! {"recruitmentAccess":{"granted":"false"}},
                None,
            )
        };
        let mut log = audit(
            &c.actor,
            action,
            &format!("{GRANTS}/{}", c.id),
            before,
            after,
            now,
        );
        log.insert("targetUserId", &c.id);
        if grant {
            log.remove("before");
        }
        self.rows(LOGS).insert_one(log).await.map_err(mongo)?;
        match result {
            Some(d) => self.grant_view(&d).await,
            None => Ok(json!({})),
        }
    }
    pub(super) async fn recruit_access(&self, c: Request) -> Result<Value> {
        match c.op {
            Op::Users => return self.recruit_candidates(&c).await,
            Op::Grant | Op::Revoke => return self.change_grant(c).await,
            _ => {}
        }
        let q = doc! {"_id":"recruitment"};
        let d = self
            .rows(CONFIG)
            .find_one(q.clone())
            .await
            .map_err(mongo)?
            .unwrap_or_default();
        let mut current = mode(&d)?;
        let mut version = match d.get("version") {
            None | Some(Bson::Null) => 0,
            Some(Bson::Int64(v)) => v.checked_add(1).ok_or_else(storage)?,
            Some(Bson::Int32(v)) => i64::from(*v) + 1,
            _ => return Err(storage()),
        };
        if c.op == Op::Me {
            let granted = self
                .rows(GRANTS)
                .find_one(doc! {"_id":user_id(&c.actor)})
                .await
                .map_err(mongo)?
                .is_some();
            return Ok(
                json!({"access_mode":current,"granted":granted,"can_access":current=="PUBLIC"||granted}),
            );
        }
        if c.op == Op::Mode {
            let next = s(&c.body["access_mode"]);
            if !matches!(next, "LIMITED" | "PUBLIC") {
                return Err(binding());
            }
            let expected = match &c.body["expected_version"] {
                Value::Null => 0,
                Value::String(t) => t.parse().map_err(|_| binding())?,
                n => n.as_i64().ok_or_else(binding)?,
            };
            if expected < 0 {
                return Err(bad("expected_version 必须是非负整数"));
            }
            if expected != version {
                return Err(changed());
            }
            let now = Utc::now();
            let row = doc! {"_id":"recruitment","accessMode":next,"updatedBy":&c.actor,"updatedAt":crate::evidence::date(now),"version":version,"_class":"com.lhs.share.hub.repository.entity.RecruitmentAccessConfig"};
            if version == 0 {
                if let Err(e) = self.rows(CONFIG).insert_one(row).await.map_err(mongo) {
                    return Err(if e.1["code"] == "duplicate" {
                        changed()
                    } else {
                        e
                    });
                }
            } else if self
                .rows(CONFIG)
                .replace_one(doc! {"_id":"recruitment","version":version-1}, row)
                .await
                .map_err(mongo)?
                .matched_count
                != 1
            {
                return Err(changed());
            }
            let snap = |m: &str| doc! {"recruitmentAccess":{"access_mode":m}};
            self.rows(LOGS)
                .insert_one(audit(
                    &c.actor,
                    "RECRUITMENT_ACCESS_MODE_UPDATED",
                    "recruitment_access_config/recruitment",
                    snap(current),
                    snap(next),
                    now,
                ))
                .await
                .map_err(mongo)?;
            current = next;
            version += 1;
        }
        let mut cur = self.rows(GRANTS).find(doc! {}).await.map_err(mongo)?;
        let mut grants = vec![];
        while cur.advance().await.map_err(mongo)? {
            grants.push(
                self.grant_view(&cur.deserialize_current().map_err(mongo)?)
                    .await?,
            )
        }
        grants.sort_by(|a, b| {
            s(&a["user_name"])
                .encode_utf16()
                .cmp(s(&b["user_name"]).encode_utf16())
                .then(s(&a["user_id"]).cmp(s(&b["user_id"])))
        });
        Ok(json!({"access_mode":current,"version":version,"grants":grants}))
    }
}
