use crate::{auth::user_id, evidence::date};
use async_trait::async_trait;
use mongodb::{
    ClientSession, Collection, Database, IndexModel,
    bson::{Bson, DateTime, Document, deserialize_from_document, doc, serialize_to_document, oid::ObjectId},
    error::{Error as MongoError, ErrorKind, WriteFailure},
    options::{IndexOptions, ReturnDocument},
};
use serde::Deserialize;
use std::collections::BTreeMap;
use tokio::sync::OnceCell;
use yuanhub_application::{account::*, sharing::Target};

mod game;
pub(crate) use game::clear_recruitment_sync;
mod today;
const ROWS: &str = "sub_accounts";
const RETIRED: &str = "retired_share_codes";
pub(crate) const FLOWS: &str = "share_revocations";

pub struct Hub {
    pub(crate) db: Database,
    pub(crate) revocation_indexes: OnceCell<()>,
}

impl Hub {
    pub async fn new(db: &Database, auto: bool) -> std::result::Result<Self, &'static str> {
        let mut indexes = vec![];
        let mut unique = |name: &str, keys, sparse| {
            let mut options = IndexOptions::builder().name(name.to_string()).unique(true).build();
            if sparse { options.sparse = Some(true); }
            indexes.push(IndexModel::builder().keys(keys).options(options).build());
        };
        unique("idx_sub_user_game_account_name_unique", doc!{"userId":1,"game":1,"name":1}, false);
        if auto {
            unique("idx_sub_user_account_unique", doc!{"userId":1,"accountId":1}, false);
            unique("idx_sub_share_token_unique", doc!{"shareToken":1}, true);
        }
        db.collection::<Document>(ROWS).create_indexes(indexes).await.map_err(|_| "sub-account indexes unavailable")?;
        Ok(Self { db: db.clone(), revocation_indexes: OnceCell::new() })
    }

    pub(crate) fn rows(&self, name: &str) -> Collection<Document> { self.db.collection(name) }
}

pub struct PendingCascade;
#[async_trait]
impl Cascade for PendingCascade {
    async fn delete_all(&self, _: &str, _: &str) -> Result<()> { Err(STORAGE) }
}

pub(crate) fn storage<E>(_: E) -> Error { STORAGE }

fn write(e: MongoError) -> Error {
    let code = match e.kind.as_ref() {
        ErrorKind::Write(WriteFailure::WriteError(w)) => Some(w.code),
        ErrorKind::Command(c) => Some(c.code),
        _ => None,
    };
    if e.contains_label("UnknownTransactionCommitResult") { STORAGE }
    else if matches!(code, Some(11000 | 11001 | 12582)) { DUPLICATE }
    else if e.contains_label("TransientTransactionError") || matches!(code, Some(112 | 251)) { CONFLICT }
    else { STORAGE }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    #[serde(rename = "_id")]
    id: Bson,
    user_id: String,
    account_id: String,
    name: String,
    game: Option<String>,
    created_at: DateTime,
    updated_at: DateTime,
    operator_panel_auto_fill: Option<bool>,
    daily_zhuyu_preference: Option<String>,
    daily_zhuyu_preferences_by_game: Option<BTreeMap<String, String>>,
    game_changed_at: Option<DateTime>,
    share_token: Option<String>,
    share_scopes: Option<Vec<String>>,
    share_revision: Option<i64>,
    share_game: Option<String>,
    share_view_grants: Option<indexmap::IndexMap<String, i64>>,
    share_content: Option<Approval>,
}

pub(crate) fn time(date: DateTime) -> Result<Time> {
    Time::from_timestamp_millis(date.timestamp_millis()).ok_or(STORAGE)
}

fn decode(document: Document) -> Result<Account> {
    let row: Row = deserialize_from_document(document).map_err(storage)?;
    let id = match row.id {
        Bson::String(s) if ObjectId::parse_str(&s).is_err() => s,
        Bson::ObjectId(id) => id.to_hex(),
        _ => return Err(STORAGE),
    };
    Ok(Account {
        id, user: row.user_id, account: row.account_id, name: row.name,
        game: row.game.unwrap_or_else(|| DEFAULT_GAME.into()),
        created: time(row.created_at)?, updated: time(row.updated_at)?,
        auto: row.operator_panel_auto_fill.unwrap_or(true), preference: row.daily_zhuyu_preference,
        preferences: row.daily_zhuyu_preferences_by_game.unwrap_or_default(),
        game_changed: row.game_changed_at.map(time).transpose()?,
        grant: Grant { token: row.share_token, scopes: row.share_scopes,
            revision: row.share_revision.unwrap_or(0), game: row.share_game,
            views: row.share_view_grants.unwrap_or_default(), content: row.share_content },
    })
}

fn insert(row: &Account) -> Document {
    doc! { "userId": &row.user, "accountId": &row.account, "name": &row.name, "game": &row.game,
        "createdAt":date(row.created), "updatedAt":date(row.updated), "recruitmentFence":0_i64,
        "operatorPanelAutoFill":true, "dailyZhuyuPreferencesByGame":{}, "shareRevision":0_i64,
        "shareViewGrants":{}, "_class":"com.lhs.share.hub.repository.entity.SubAccount" }
}

fn owner(row: &Account) -> Document { doc! { "userId":&row.user, "accountId":&row.account } }

fn scoped(row: &Account, game: &str) -> Document {
    let mut query = owner(row);
    query.insert("_id", user_id(&row.id));
    query.insert("game", if game == DEFAULT_GAME { Bson::Document(doc!{"$in":[game,null]}) } else { game.into() });
    query
}

fn grant_query(row: &Account) -> Result<Document> {
    let g = &row.grant;
    g.next()?;
    let mut q = scoped(row, &row.game);
    q.insert("shareToken", g.token.clone());
    q.insert("shareScopes", g.scopes.clone());
    q.insert("shareGame", g.game.clone());
    q.insert("shareContent", g.content.as_ref().map(serialize_to_document).transpose().map_err(storage)?);
    if g.revision == 0 { q.insert("shareRevision", doc!{"$in":[0_i64,null]}); }
    else { q.insert("shareRevision", g.revision); }
    if g.views.is_empty() { q.insert("shareViewGrants", doc!{"$in":[{},null]}); }
    else { q.insert("shareViewGrants", serialize_to_document(&g.views).map_err(storage)?); }
    Ok(q)
}

struct Session {
    db: Database,
    session: ClientSession,
}

impl Session {
    fn rows(&self, name: &str) -> Collection<Document> { self.db.collection(name) }

    async fn accounts(&mut self, user: &str, account: Option<&str>) -> Result<Vec<Account>> {
        let mut query = doc!{"userId":user};
        if let Some(id) = account { query.insert("accountId", id); }
        let mut cursor = self.rows(ROWS).find(query).sort(doc!{"createdAt":1}).session(&mut self.session).await.map_err(write)?;
        let mut result = vec![];
        while let Some(row) = cursor.next(&mut self.session).await {
            let row = decode(row.map_err(write)?)?;
            if row.user != user || account.is_some_and(|id| id != row.account) { return Err(STORAGE); }
            result.push(row);
            if account.is_some() && result.len() > 1 { return Err(STORAGE); }
        }
        Ok(result)
    }
}

#[async_trait]
impl Store for Hub {
    async fn work(&self, transaction: bool) -> Result<Box<dyn Work>> {
        let mut session = self.db.client().start_session().await.map_err(storage)?;
        if transaction { session.start_transaction().await.map_err(write)?; }
        Ok(Box::new(Session { db: self.db.clone(), session }))
    }

    async fn create(&self, row: &Account) -> Result<()> {
        let rows = self.rows(ROWS);
        if rows.count_documents(doc!{"userId":&row.user}).await.map_err(storage)? >= 10 {
            return Err(Error(409, "account_limit_reached", "Account limit reached (maximum 10)"));
        }
        rows.insert_one(insert(row)).await.map_err(write)?;
        Ok(())
    }

    async fn preference(&self, row: &Account, game: &str, expected: Option<&str>, value: &str) -> Result<Account> {
        let mut q = scoped(row, game);
        q.insert("dailyZhuyuPreference", expected);
        let updated = self.rows(ROWS).find_one_and_update(q, doc!{"$set":{"dailyZhuyuPreference":value}})
            .return_document(ReturnDocument::After).await.map_err(write)?
            .ok_or(Error(409, "preference_conflict", "设置已变更，请重新读取"))?;
        decode(updated)
    }

    async fn recruitment(&self, user: &str) -> Result<bool> {
        let config = self.rows("recruitment_access_config").find_one(doc!{"_id":"recruitment"}).await.map_err(storage)?;
        if let Some(row) = config {
            match row.get_str("accessMode").map_err(storage)? {
                "PUBLIC" => return Ok(true),
                "LIMITED" => (),
                _ => return Err(STORAGE),
            }
        }
        Ok(self.rows("recruitment_access_grants").find_one(doc!{"_id":user_id(user)}).await.map_err(storage)?.is_some())
    }

    async fn shared(&self, code: &str) -> Result<Option<Account>> {
        let mut cursor = self.rows(ROWS).find(doc!{"shareToken":code}).limit(2).await.map_err(storage)?;
        if !cursor.advance().await.map_err(storage)? { return Ok(None); }
        let row = decode(cursor.deserialize_current().map_err(storage)?)?;
        if cursor.advance().await.map_err(storage)? { return Err(NOT_SHARED); }
        Ok(Some(row))
    }

    async fn retired(&self, digest: &str) -> Result<bool> {
        Ok(self.rows(RETIRED).find_one(doc!{"_id":digest}).await.map_err(storage)?.is_some())
    }
}

#[async_trait]
impl Work for Session {
    async fn list(&mut self, user: &str) -> Result<Vec<Account>> { self.accounts(user, None).await }

    async fn get(&mut self, user: &str, account: &str) -> Result<Account> {
        self.accounts(user, Some(account)).await?.pop().ok_or(MISSING)
    }

    async fn fence(&mut self, row: &Account) -> Result<()> {
        let result = self.rows(ROWS).update_one(scoped(row, &row.game), doc!{"$inc":{"recruitmentFence":1_i64}})
            .session(&mut self.session).await.map_err(write)?;
        if result.matched_count != 1 { return Err(CONFLICT); }
        Ok(())
    }

    async fn check_archives(&mut self, row: &Account) -> Result<()> { self.archives(row).await }
    async fn check_connections(&mut self, row: &Account) -> Result<()> { self.connections(row).await }

    async fn update(&mut self, row: &Account, next: &Account) -> Result<()> {
        let mut set = doc!{"name":&next.name,"updatedAt":date(next.updated)};
        if next.auto != row.auto { set.insert("operatorPanelAutoFill", next.auto); }
        let query = if row.game != next.game {
            if row.grant.exists() || next.grant.revision != row.grant.next()? { return Err(CONFLICT); }
            let mut q = grant_query(row)?;
            q.insert("name", &row.name);
            self.clear_empty(row).await?;
            if row.preference.is_some() || !row.preferences.is_empty() {
                set.insert("dailyZhuyuPreferencesByGame", serialize_to_document(&next.preferences).map_err(storage)?);
                set.insert("dailyZhuyuPreference", next.preference.clone());
            }
            set.insert("game", &next.game);
            set.insert("gameChangedAt", date(next.updated));
            set.insert("shareRevision", next.grant.revision);
            q
        } else { scoped(row, &row.game) };
        if self.rows(ROWS).update_one(query, doc!{"$set":set}).session(&mut self.session)
            .await.map_err(write)?.matched_count != 1 { return Err(CONFLICT); }
        Ok(())
    }

    async fn share(&mut self, row: &Account, grant: &Grant) -> Result<Account> {
        if grant.revision != row.grant.next()? { return Err(REVISION); }
        let now = DateTime::now();
        let mut set = doc!{"updatedAt":now,"shareRevision":grant.revision,"shareScopes":grant.scopes.clone().unwrap_or_default()};
        let mut unset = Document::new();
        if let Some(token) = &grant.token {
            if self.exists(RETIRED, doc!{"_id":digest(token)}).await? { return Err(REVISION); }
            set.insert("shareToken", token);
            set.insert("shareGame", grant.game.clone());
            set.insert("shareViewGrants", serialize_to_document(&grant.views).map_err(storage)?);
            if let Some(content) = &grant.content {
                let mut org = owner(row);
                org.insert("revision", content.organization_revision);
                if !self.exists("operator_organization", org).await? { return Err(REVISION); }
                set.insert("shareContent", serialize_to_document(content).map_err(storage)?);
            } else { unset.insert("shareContent", ""); }
        } else {
            unset = doc!{"shareToken":"","shareGame":"","shareViewGrants":"","shareContent":""};
        }
        let mut update = doc!{"$set":set};
        if !unset.is_empty() { update.insert("$unset", unset); }
        let saved = self.rows(ROWS).find_one_and_update(grant_query(row)?, update)
            .return_document(ReturnDocument::After).session(&mut self.session).await.map_err(write)?.ok_or(REVISION)?;
        let saved = decode(saved)?;
        if saved.user != row.user || saved.account != row.account || saved.grant != *grant { return Err(REVISION); }
        if let Some(old) = row.grant.token.as_deref().filter(|t| !t.trim().is_empty())
            && row.grant.token != saved.grant.token
        {
            self.rows(RETIRED).update_one(doc!{"_id":digest(old)}, doc!{"$setOnInsert":{"retiredAt":now}})
                .upsert(true).session(&mut self.session).await.map_err(write)?;
        }
        Ok(saved)
    }

    async fn complete(&mut self, id: &str, owner: &str, confirmation: &str, target: &Target) -> Result<()> {
        let now = DateTime::now();
        let q = doc!{"_id":id,"binding":owner,"status":"processing","confirmation":confirmation,
            "selected.entity":&target.entity,"deadline":{"$gt":now}};
        let update = doc!{"$set":{"status":"completed","completedAt":now,"choices":[]},"$unset":{"version":""}};
        if self.rows(FLOWS).update_one(q, update).session(&mut self.session).await.map_err(write)?.matched_count != 1 {
            return Err(REVISION);
        }
        Ok(())
    }

    async fn commit(mut self: Box<Self>) -> Result<()> {
        self.session.commit_transaction().await.map_err(write)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_account_dates_defaults_and_sparse_token() {
        let id = ObjectId::new();
        let mut doc = doc!{"_id":id,"userId":"owner","accountId":"a","name":"name",
            "createdAt":DateTime::from_millis(42),"updatedAt":DateTime::from_millis(43),
            "shareToken":"legacy","mailboxReserve":{"version":3_i64}};
        let row = decode(doc.clone()).unwrap();
        assert_eq!(row.id, id.to_hex());
        assert!(row.auto);
        assert_eq!(row.game, DEFAULT_GAME);
        assert_eq!(row.grant.effective(), ["operator"]);
        assert_eq!(row.created.timestamp_millis(), 42);
        let new = insert(&row);
        assert!(new.get("shareToken").is_none());
        assert_eq!(new.get_i64("shareRevision").unwrap(), 0);
        doc.insert("shareScopes", Bson::Array(vec![]));
        doc.insert("operatorPanelAutoFill", false);
        let row = decode(doc).unwrap();
        assert!(!row.auto);
        assert!(row.grant.effective().is_empty());
        let match_row = grant_query(&row).unwrap();
        assert_eq!(match_row.get_object_id("_id").unwrap(), id);
        assert_eq!(match_row.get_str("userId").unwrap(), "owner");
        assert_eq!(match_row.get_str("accountId").unwrap(), "a");
    }
}
