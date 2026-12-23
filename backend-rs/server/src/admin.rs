use crate::{auth::{account, user_id}, cache::Cache, evidence::date, store::Stores};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use mongodb::{
    ClientSession, Collection, Database,
    bson::{Bson, Document, deserialize_from_document, doc},
};
use tokio::sync::Mutex;
use yuanhub_application::admin::*;

const BINDINGS: &str = "admin_role_bindings";
pub(crate) const LOGS: &str = "admin_audit_logs";

pub struct MongoAdmin {
    pub(crate) db: Database,
    users: Collection<Document>,
    roles: Cache<Option<Binding>>,
    grants: Cache<Grant>,
    updates: Mutex<()>,
}

fn storage<E>(_: E) -> Error { Error::Storage }

fn id(row: &Document) -> Result<String> {
    match row.get("_id") {
        Some(Bson::ObjectId(v)) => Ok(v.to_hex()),
        Some(Bson::String(v)) if !v.is_empty() => Ok(v.clone()),
        _ => Err(Error::Storage),
    }
}

fn time(row: &Document, key: &str) -> Result<DateTime<Utc>> {
    DateTime::from_timestamp_millis(row.get_datetime(key).map_err(storage)?.timestamp_millis()).ok_or(Error::Storage)
}

fn binding(row: Document) -> Result<Binding> {
    let key = id(&row)?;
    // Ambiguous string/ObjectId aliases must not count as two usable super administrators.
    if row.get("_id") != Some(&user_id(&key)) { return Err(Error::Storage); }
    let values: Vec<_> = row.get_array("roles").map_err(storage)?.iter()
        .map(|v| v.as_str().map(String::from).ok_or(Error::Storage)).collect::<Result<_>>()?;
    let roles = parse_roles(&values).map_err(storage)?;
    if values.iter().any(|v| !roles.contains(v)) { return Err(Error::Storage); }
    Ok(Binding {
        id: key, roles, granted_by: row.get_str("grantedBy").map_err(storage)?.into(),
        granted_at: time(&row, "grantedAt")?, updated_by: row.get_str("updatedBy").map_err(storage)?.into(),
        updated_at: time(&row, "updatedAt")?,
        version: match row.get("version") {
            None | Some(Bson::Null) => None,
            Some(Bson::Int64(n)) => Some(*n),
            Some(Bson::Int32(n)) => Some(i64::from(*n)),
            _ => return Err(Error::Storage),
        },
    })
}

fn role_row(b: &Binding) -> Document {
    doc! {
        "_id": user_id(&b.id), "roles": b.roles.iter().cloned().collect::<Vec<_>>(),
        "grantedBy": &b.granted_by, "grantedAt": date(b.granted_at),
        "updatedBy": &b.updated_by, "updatedAt": date(b.updated_at), "version": b.version,
        "_class": "com.lhs.share.hub.repository.entity.AdminRoleBinding",
    }
}

pub(crate) fn audit(actor: &str, action: &str, resource: &str, before: Document, after: Document, now: DateTime<Utc>) -> Document {
    doc! {
        "actorUserId": actor, "action": action, "targetResource": resource,
        "before": before, "after": after, "occurredAt": date(now),
        "_class": "com.lhs.share.hub.repository.entity.AdminAuditLog",
    }
}

fn log(row: Document) -> Result<AuditLog> {
    let text = |k: &str| match row.get(k) {
        Some(Bson::String(s)) => Ok(Some(s.clone())),
        None | Some(Bson::Null) => Ok(None),
        _ => Err(Error::Storage),
    };
    let snapshot = |k: &str| match row.get(k) {
        Some(Bson::Document(d)) => deserialize_from_document(d.clone()).map(Some).map_err(storage),
        None | Some(Bson::Null) => Ok(None),
        _ => Err(Error::Storage),
    };
    Ok(AuditLog {
        id: id(&row)?, actor_user_id: row.get_str("actorUserId").map_err(storage)?.into(),
        action: row.get_str("action").map_err(storage)?.into(), target_user_id: text("targetUserId")?,
        target_resource: text("targetResource")?, before: snapshot("before")?, after: snapshot("after")?,
        occurred_at: time(&row, "occurredAt")?, request_id: text("requestId")?,
    })
}

impl MongoAdmin {
    pub fn new(stores: &Stores, ttl: i64) -> Self {
        Self {
            db: stores.hub.clone(), users: stores.maa.collection("maa_user"),
            roles: Cache::new(ttl, 10_000), grants: Cache::new(ttl, 10_000), updates: Mutex::new(()),
        }
    }

    pub(crate) fn collection(&self, name: &str) -> Collection<Document> { self.db.collection(name) }

    // Queue allocation must not withdraw a waiting player just because they are cooling.
    pub(crate) async fn queue_eligible(&self, key: &str) -> Result<bool> {
        let Some(row) = self.users.find_one(doc!{"_id":user_id(key)}).await.map_err(storage)? else { return Ok(false); };
        let user = account(&row).map_err(storage)?;
        Ok(user.id == key && user.status > 0 && user.closure_deadline.is_none_or(|at| at > Utc::now()))
    }

    async fn user(&self, key: &str) -> Result<Option<(String, bool)>> {
        let Some(row) = self.users.find_one(doc! { "_id": user_id(key) }).await.map_err(storage)?
            else { return Ok(None); };
        let user = account(&row).map_err(storage)?;
        if user.id != key { return Err(Error::Storage); }
        Ok(Some((user.name, user.status > 0 && user.closure_deadline.is_none())))
    }

    pub(crate) async fn transaction_roles(&self, session: &mut ClientSession, user: &str)
        -> mongodb::error::Result<Option<Document>>
    {
        self.collection(BINDINGS).find_one(doc! { "_id": user_id(user) }).session(session).await
    }

    pub(crate) fn management_roles(row: Option<Document>) -> Result<bool> {
        Ok(row.map(binding).transpose()?.is_some_and(|b| management(&b.roles)))
    }

    pub(crate) async fn transaction_grant(&self, session: &mut ClientSession, user: &str)
        -> mongodb::error::Result<Option<Document>>
    {
        self.collection("feedback_access_grants").find_one(doc! { "_id": user_id(user) }).session(session).await
    }

    pub(crate) async fn active_transaction_roles(&self, session: &mut ClientSession, actor: &str) -> Result<Names> {
        Ok(if self.active(actor).await? {
            self.transaction_roles(session, actor).await.map_err(storage)?.map(binding).transpose()?
                .map(|b| b.roles).unwrap_or_default()
        } else { Names::new() })
    }

    async fn replace_in(&self, session: &mut ClientSession, actor: &str, target: &str, values: &[String]) -> Result<RoleUser> {
        let actor_roles = self.active_transaction_roles(session, actor).await?;
        Permission::Roles.require(&actor_roles)?;
        let roles = parse_roles(values)?;
        if !roles.is_empty() {
            crate::closure::guard_access(&self.db, session, target).await.map_err(storage)?;
        }
        let (name, active) = self.user(target).await?
            .ok_or_else(|| Error::Business(404, format!("用户不存在: {target}")))?;
        if !active && !roles.is_empty() {
            return Err(Error::Business(400, "只能为已激活用户配置管理员角色".into()));
        }
        let collection = self.collection(BINDINGS);
        let current = self.transaction_roles(session, target).await.map_err(storage)?.map(binding).transpose()?;
        let before = current.as_ref().map(|b| b.roles.clone()).unwrap_or_default();
        if active && before.contains(SUPER) && !roles.contains(SUPER) {
            let mut cursor = collection.find(doc! { "roles": SUPER }).session(&mut *session).await.map_err(storage)?;
            let mut count = 0;
            while cursor.advance(session).await.map_err(storage)? {
                let b = binding(cursor.deserialize_current().map_err(storage)?)?;
                if self.active(&b.id).await? { count += 1; }
            }
            if count <= 1 { return Err(Error::Business(409, "不能降级最后一名可用超级管理员".into())); }
        }
        let now = Utc::now();
        let version = current.as_ref().and_then(|b| b.version);
        let next = Binding {
            id: target.into(), roles, granted_by: current.as_ref().map_or_else(|| actor.into(), |b| b.granted_by.clone()),
            granted_at: current.as_ref().map_or(now, |b| b.granted_at), updated_by: actor.into(), updated_at: now,
            version: Some(version.unwrap_or(-1).checked_add(1).ok_or(Error::Storage)?),
        };
        let mut filter = doc! { "_id": user_id(target) };
        if let Some(v) = version { filter.insert("version", v); }
        if next.roles.is_empty() {
            if current.is_some() && collection.delete_one(filter).session(&mut *session).await.map_err(storage)?.deleted_count != 1 {
                return Err(Error::Storage);
            }
        } else if version.is_none() {
            collection.insert_one(role_row(&next)).session(&mut *session).await.map_err(storage)?;
        } else if collection.replace_one(filter, role_row(&next)).session(&mut *session).await.map_err(storage)?.matched_count != 1 {
            return Err(Error::Storage);
        }
        let snapshot = |roles: &Names| {
            let mut sorted: Vec<_> = roles.iter().cloned().collect();
            sorted.sort();
            doc! { "roles": sorted }
        };
        let mut record = audit(actor, role_action(&before, &next.roles), &format!("{BINDINGS}/{target}"),
            snapshot(&before), snapshot(&next.roles), now);
        record.insert("targetUserId", target);
        self.collection(LOGS).insert_one(record).session(session).await.map_err(storage)?;
        Ok(RoleUser::new(next, name, active))
    }
}

struct Invalidate<'a>(&'a MongoAdmin, &'a str);
impl Drop for Invalidate<'_> {
    fn drop(&mut self) { self.0.invalidate_roles(self.1); }
}

#[async_trait]
impl Store for MongoAdmin {
    async fn active(&self, user: &str) -> Result<bool> {
        Ok(self.user(user).await?.is_some_and(|(_, active)| active))
    }

    async fn roles(&self, user: &str) -> Result<Names> {
        let current = self.roles.get(user, async {
            self.collection(BINDINGS).find_one(doc! { "_id": user_id(user) }).await.map_err(storage)?
                .map(binding).transpose()
        }).await?;
        Ok(current.map(|b| b.roles).unwrap_or_default())
    }

    async fn grant(&self, user: &str, fresh: bool) -> Result<Grant> {
        let load = async {
            let row = self.collection("feedback_access_grants").find_one(doc! { "_id": user_id(user) }).await.map_err(storage)?;
            row.map(deserialize_from_document).transpose().map(Option::unwrap_or_default).map_err(storage)
        };
        if fresh { load.await } else { self.grants.get(user, load).await }
    }

    fn invalidate_roles(&self, user: &str) { self.roles.invalidate(Some(user)); }
    fn invalidate_grant(&self, user: &str) { self.grants.invalidate(Some(user)); }

    async fn categories(&self) -> Result<Names> {
        let Some(row) = self.collection("feedback_category_catalog").find_one(doc! { "_id": "feedback" }).await.map_err(storage)?
        else {
            return Ok(["INVENTORY", "OPERATOR", "LEDGER", "PLAZA", "CALENDAR", "ACCOUNT",
                "UI", "STAR", "MAAYUAN", "YUANASSIST", "OTHER"].map(String::from).into());
        };
        let mut keys = Names::new();
        let mut calendar = false;
        for item in row.get_array("categories").map_err(storage)? {
            let category = item.as_document().ok_or(Error::Storage)?;
            let key = category.get_str("key").map_err(storage)?;
            calendar |= key == "CALENDAR" || category.get_str("builtinKey").ok() == Some("CALENDAR")
                || category.get_str("label").map_err(storage)?.trim() == "活动日历";
            keys.insert(key.into());
        }
        keys.insert("YUANASSIST".into());
        if !calendar { keys.insert("CALENDAR".into()); }
        Ok(keys)
    }

    async fn users(&self) -> Result<Vec<RoleUser>> {
        let mut users = Vec::new();
        let mut cursor = self.collection(BINDINGS).find(doc! {}).await.map_err(storage)?;
        while cursor.advance().await.map_err(storage)? {
            let b = binding(cursor.deserialize_current().map_err(storage)?)?;
            if b.roles.is_empty() { continue; }
            let (name, active) = self.user(&b.id).await?.unwrap_or_else(|| ("未知用户".into(), false));
            users.push(RoleUser::new(b, name, active));
        }
        Ok(users)
    }

    async fn recipients(&self, area: Option<&str>) -> Result<Names> {
        let mut ids = Names::new();
        if let Some(area) = area {
            let mut grants = self.collection("feedback_access_grants").find(doc! { "manageAreas": area })
                .await.map_err(storage)?;
            while grants.advance().await.map_err(storage)? {
                let row = grants.deserialize_current().map_err(storage)?;
                let key = id(&row)?;
                if row.get("_id") != Some(&user_id(&key)) { return Err(Error::Storage); }
                let grant: Grant = deserialize_from_document(row).map_err(storage)?;
                if grant.manage_areas.contains(area) && self.active(&key).await? { ids.insert(key); }
            }
        }
        let mut roles = self.collection(BINDINGS).find(doc! { "roles": SUPER }).await.map_err(storage)?;
        while roles.advance().await.map_err(storage)? {
            let b = binding(roles.deserialize_current().map_err(storage)?)?;
            if self.active(&b.id).await? { ids.insert(b.id); }
        }
        Ok(ids)
    }

    async fn replace(&self, actor: &str, target: &str, values: &[String]) -> Result<RoleUser> {
        let _lock = self.updates.lock().await;
        let _invalidate = Invalidate(self, target);
        let mut session = self.db.client().start_session().await.map_err(storage)?;
        session.start_transaction().await.map_err(storage)?;
        match self.replace_in(&mut session, actor, target, values).await {
            Ok(user) => {
                session.commit_transaction().await.map_err(storage)?;
                Ok(user)
            }
            Err(e) => {
                let _ = session.abort_transaction().await;
                Err(e)
            }
        }
    }

    async fn logs(&self, page: i32, size: i32) -> Result<Page> {
        let collection = self.collection(LOGS);
        let skip = (page - 1) as u64 * size as u64;
        let mut cursor = collection.find(doc! {}).sort(doc! { "occurredAt": -1 }).skip(skip)
            .limit(i64::from(size)).await.map_err(storage)?;
        let mut data = Vec::new();
        while cursor.advance().await.map_err(storage)? {
            data.push(log(cursor.deserialize_current().map_err(storage)?)?);
        }
        let total = collection.count_documents(doc! {}).await.map_err(storage)?;
        Ok(Page { has_next: skip + (size as u64) < total, page, total, data })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binding_and_audit_use_spring_ids_and_dates() {
        let now = DateTime::UNIX_EPOCH;
        let user = mongodb::bson::oid::ObjectId::new().to_hex();
        let b = Binding { id: user.clone(), roles: [SUPER.into()].into(), granted_by: user.clone(),
            granted_at: now, updated_by: user.clone(), updated_at: now, version: Some(0) };
        let row = role_row(&b);
        assert!(row.get_object_id("_id").is_ok() && row.get_datetime("grantedAt").is_ok());
        assert_eq!(binding(row).unwrap().version, Some(0));
        let mut row = audit(&user, "ROLE_GRANTED", "roles", doc! {}, doc! { "roles": [SUPER] }, now);
        row.insert("_id", user_id(&user));
        let response = serde_json::to_value(log(row).unwrap()).unwrap();
        assert_eq!(response["after"]["roles"][0], SUPER);
        assert!(response["after"].get("owner_areas").unwrap().is_null());
    }
}
