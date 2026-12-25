use super::{Catalogs, ClientSession as Tx, DateTime, Document, doc, owner_filter};
use crate::auth::user_id;
use mongodb::bson::{Bson, deserialize_from_document};
use serde_json::{Value, json};
use yuanhub_application::{
    account::{Account, Time},
    admin::Permission,
    features::Value as Flag,
    openapi::{upload::Grant, *},
    recruitment::{self as rec, SyncStore, digest as sync_digest},
};
mod cipher;
mod management;
mod matching;
const TOKENS: &str = "open_api_token";
const PREVIEW: &str = "自动刷历练仅供管理员预览";
fn storage<T>(_: T) -> Error {
    Error::Storage
}
fn invalid() -> Error {
    denied(401, "unauthorized", "API token is invalid")
}
fn missing() -> Error {
    business(404, "子账号不存在")
}
fn id(row: &Document) -> Result<String> {
    match row.get("_id") {
        Some(Bson::String(s)) => Ok(s.clone()),
        Some(Bson::ObjectId(i)) => Ok(i.to_hex()),
        _ => Err(Error::Storage),
    }
}
fn time(row: &Document, key: &str) -> Result<Time> {
    Time::from_timestamp_millis(row.get_datetime(key).map_err(storage)?.timestamp_millis())
        .ok_or(Error::Storage)
}
pub(super) struct Settings {
    catalog: String,
    calendar_broadcast: String,
    cipher: cipher::Cipher,
    policy: Policy,
}
impl Settings {
    pub fn new(c: &crate::config::Properties) -> std::result::Result<Self, &'static str> {
        Ok(Self {
            catalog: c.get("openapi.catalog-read-key").into(),
            calendar_broadcast: c.get("openapi.calendar-broadcast-key").into(),
            cipher: cipher::Cipher::new(c.get("share.openapi.storage-key"))
                .ok_or("Configure a 32-byte OpenAPI storage key")?,
            policy: Policy {
                pause: c.parse("share.openapi.yuanassist-recruitment-paused")?,
                write: c.parse("share.openapi.yuanassist-recruitment-sync-write")?,
            },
        })
    }
}
fn check_read_key(key: &str, header: &str, name: &str) -> Result<()> {
    if key.trim().is_empty() {
        return Err(business(503, format!("{name}开放接口未启用")));
    }
    let supplied = header
        .split_once(' ')
        .filter(|(prefix, _)| prefix.eq_ignore_ascii_case("Bearer"))
        .map(|(_, s)| s.as_bytes());
    if !yuanhub_application::system::ReleaseToken::new(key.into()).accepts(supplied) {
        return Err(business(401, format!("{name}读取 Key 缺失或无效")));
    }
    Ok(())
}
struct Token {
    id: String,
    user: String,
    account: String,
    hash: String,
    encrypted: Option<String>,
    created: Time,
    auth: Authorization,
}
impl Token {
    fn read(row: Document) -> Result<Self> {
        Ok(Self {
            id: id(&row)?,
            user: row.get_str("userId").map_err(storage)?.into(),
            account: row.get_str("accountId").map_err(storage)?.into(),
            hash: row.get_str("token").map_err(storage)?.into(),
            encrypted: row.get_str("encryptedSecret").ok().map(str::to_owned),
            created: time(&row, "createTime")?,
            auth: deserialize_from_document(row).map_err(storage)?,
        })
    }
    fn owner(&self) -> Document {
        let mut q = owner_filter(&self.user, &self.account);
        q.insert("connectionId", &self.id);
        q
    }
}
impl Catalogs {
    fn enabled(&self, k: &str) -> bool {
        self.accounts
            .system
            .features
            .release
            .items
            .get(k)
            .is_some_and(|i| i.value == Flag::Flag(true))
    }
    pub(super) fn explicit_sync(&self) -> bool {
        self.enabled("dataSync")
            && self.accounts.system.features.release.items["dataSync"].source == "override"
    }
    fn feature(&self, k: &'static str) -> Result<()> {
        if self.enabled(k) {
            Ok(())
        } else {
            Err(Error::Disabled(k))
        }
    }
    async fn tools(&self, u: &str) -> Result<()> {
        self.feature("thirdPartyConnections")?;
        self.accounts
            .users
            .require_account(u, Some("tools"))
            .await
            .map_err(Error::Consent)
    }
    async fn beta_access(&self, u: &str) -> Result<()> {
        self.accounts
            .beta
            .require_access(u)
            .await
            .map_err(Error::Beta)
    }
    async fn training_allowed(&self, u: &str) -> Result<bool> {
        self.accounts
            .beta
            .authorization
            .has_permission(u, Permission::Training)
            .await
            .map_err(storage)
    }
    async fn token_account(&self, u: &str, a: &str, tx: &mut Tx) -> Result<Option<Account>> {
        self.rows("sub_accounts")
            .find_one(owner_filter(u, a))
            .session(tx)
            .await
            .map_err(storage)?
            .map(crate::account::decode)
            .transpose()
            .map_err(storage)
    }
    async fn owned_token(&self, u: &str, i: &str, tx: &mut Tx) -> Result<Option<Token>> {
        let t = self
            .rows(TOKENS)
            .find_one(doc! {"_id":user_id(i),"userId":u})
            .session(tx)
            .await
            .map_err(storage)?
            .map(Token::read)
            .transpose()?;
        Ok(t.filter(|t| t.user == u && t.id == i))
    }
    async fn access(
        &self,
        t: &Token,
        a: Option<&Account>,
        pair: Option<&str>,
        tx: &mut Tx,
    ) -> Result<Access> {
        let mut proof = vec![];
        if t.auth.legacy()
            && contains_all(
                &t.auth.scope,
                &[10001, 10002, 20004, 20001, 20007, 30004, 30005],
            )
            && let Some(a) = a
            && a.game_changed.is_none_or(|at| at <= t.created)
        {
            let epoch = sync_digest::sync(&(&a.id, a.created)).map_err(storage)?;
            let mut q = t.owner();
            q.extend(doc! {"game":&a.game,"archiveEpoch":&epoch});
            if let Some(pair) = pair {
                q.insert("_id", pair);
            }
            let mut rows = self
                .rows("recruitment_sync_pairs")
                .find(q)
                .limit(33)
                .session(&mut *tx)
                .await
                .map_err(storage)?;
            let mut pairs = Vec::new();
            while let Some(r) = rows.next(&mut *tx).await {
                let r = r.map_err(storage)?;
                let binding = sync_digest::sync_id(&[
                    &epoch,
                    r.get_str("replicaId").map_err(storage)?,
                    r.get_str("localArchiveId").map_err(storage)?,
                ]);
                if pairs.len() == 32
                    || r.get_str("bindingEpoch").ok() != Some(binding.as_str())
                    || r.get_str("connectionId").ok() != Some(&t.id)
                    || r.get_str("game").ok() != Some(&a.game)
                    || r.get_str("archiveEpoch").ok() != Some(&epoch)
                {
                    pairs.clear();
                    break;
                }
                pairs.push(
                    doc! {"pairId":r.get_str("_id").map_err(storage)?,"bindingEpoch":binding},
                );
            }
            if !pairs.is_empty() {
                proof.push(50003);
                let mut q = t.owner();
                q.extend(doc! {"direction":"upload","status":"COMMITTED","$or":pairs});
                if self
                    .rows("recruitment_sync_receipts")
                    .find_one(q)
                    .session(tx)
                    .await
                    .map_err(storage)?
                    .is_some()
                {
                    proof.push(50004)
                }
            }
        }
        Ok(t.auth.access(self.tokens.policy, &proof))
    }
    pub(super) async fn credential(
        &self,
        header: &str,
        scopes: &[i32],
        tx: &mut Tx,
    ) -> Result<Identity> {
        let s = header.strip_prefix("Bearer ").unwrap_or_default().trim();
        if s.is_empty() {
            return Err(denied(401, "unauthorized", "API token is missing"));
        }
        if s.starts_with("sha256:") {
            return Err(invalid());
        }
        let hash = digest(s);
        let mut row = None;
        for filter in [doc! {"token":&hash}, doc! {"token":{"$in":[&hash,s]}}] {
            row = self
                .rows(TOKENS)
                .find_one(filter)
                .session(&mut *tx)
                .await
                .map_err(storage)?;
            if row.is_some() {
                break;
            }
        }
        let t = Token::read(row.ok_or_else(invalid)?)?;
        if t.hash != hash && t.hash != s {
            return Err(invalid());
        }
        let a = self.token_account(&t.user, &t.account, tx).await?;
        let access = self.access(&t, a.as_ref(), None, tx).await?;
        if !scopes.is_empty() && !scopes.iter().any(|c| access.effective.contains(c)) {
            if access.paused && scopes.iter().any(|c| matches!(c, 50001 | 50002)) {
                return Err(denied(
                    403,
                    "recruitment_sync_paused",
                    "旧版招募同步已暂停，本机记录不受影响",
                ));
            }
            return Err(denied(
                403,
                "forbidden",
                "API token lacks the required scope",
            ));
        }
        self.beta_access(&t.user).await?;
        self.tools(&t.user).await?;
        let a = a.ok_or_else(invalid)?;
        Ok(Identity {
            existing_pairs_only: t.auth.legacy(),
            grant: Grant {
                user: t.user,
                account: t.account,
                connection: t.id,
                game: a.game,
                game_epoch: a.game_changed.unwrap_or(a.created).timestamp_millis(),
                version: t.auth.authorization_version.unwrap_or(0),
            },
        })
    }
}
#[async_trait::async_trait]
impl rec::SyncAuthorization<Tx> for Catalogs {
    async fn can_upload(&self, p: &rec::Principal, pair: &str, tx: &mut Tx) -> rec::Result<bool> {
        if !self.enabled("dataSync") || !self.tokens.policy.write {
            return Ok(false);
        }
        let Some(t) = self
            .owned_token(&p.user, &p.connection, tx)
            .await
            .map_err(|_| rec::storage())?
        else {
            return Ok(false);
        };
        if t.account != p.account || t.auth.authorization_version.unwrap_or_default() != p.version {
            return Ok(false);
        }
        let a = self
            .token_account(&p.user, &p.account, tx)
            .await
            .map_err(|_| rec::storage())?;
        Ok(a.is_some()
            && self
                .access(&t, a.as_ref(), Some(pair), tx)
                .await
                .map_err(|_| rec::storage())?
                .effective
                .contains(&50004))
    }
}
#[async_trait::async_trait]
impl Store for Catalogs {
    async fn training(&self, h: &str, call: Call) -> Result<Value> {
        let p = if matches!(call, Call::Dispatch(_) | Call::Submit(_)) {
            let mut tx = self.db.client().start_session().await.map_err(storage)?;
            let p = self.credential(h, &[20006], &mut tx).await?;
            if !self.training_allowed(&p.grant.user).await? {
                return Err(denied(403, "forbidden", PREVIEW));
            }
            p
        } else {
            self.authenticate(h, &[20006]).await?
        };
        if matches!(call, Call::Dispatch(_) | Call::Claim(_)) {
            self.feature("taskExecution")?;
            self.accounts
                .users
                .require_account(&p.grant.user, Some("tools"))
                .await
                .map_err(Error::Consent)?;
        }
        self.run_tool(&p.grant, call).await.map_err(Error::Operator)
    }
    async fn achievement_sync(&self, grant: &Grant, body: Value) -> Result<Value> {
        self.merge_achievement_scan(&grant.user, &grant.account, body)
            .await
            .map_err(Error::Catalog)
    }
    async fn achievement_scan_catalog(&self, game: &str) -> Result<Value> {
        self.public_scan_catalog(game).await.map_err(Error::Catalog)
    }
    async fn achievements(&self, h: &str, game: &str) -> Result<Value> {
        check_read_key(&self.tokens.catalog, h, "成就目录")?;
        self.player(game, false).await.map_err(Error::Catalog)
    }
    async fn calendar_broadcast(&self, h: &str) -> Result<Value> {
        check_read_key(&self.tokens.calendar_broadcast, h, "活动播报")?;
        self.broadcast_snapshot().await.map_err(storage)
    }
    async fn calendar(
        &self,
        g: &Grant,
        events: bool,
        q: std::collections::HashMap<String, String>,
    ) -> yuanhub_application::catalogs::Result<Value> {
        self.open_calendar(g, events, q).await
    }
    async fn operator_catalog(&self) -> Result<Value> {
        self.maa_catalog().await.map_err(storage)
    }
    async fn scan(
        &self,
        c: yuanhub_application::operator::Command,
        connection: &str,
    ) -> yuanhub_application::operator::Result<Value> {
        self.import_with_source(&c, Some(connection)).await
    }
    async fn connection(&self, u: &str, op: Match) -> Result<Value> {
        self.match_connection(u, op).await
    }
    async fn roster(&self, h: &str, account: Option<&str>) -> Result<Value> {
        self.match_read(h, account).await
    }
    async fn upload(
        &self,
        header: &str,
        scope: upload::Scope,
        key: &str,
        body: Value,
    ) -> upload::Result<()> {
        self.accept_upload(header, scope, key, body).await
    }
    async fn inventory_import(&self, header: &str, p: &Grant, body: Value) -> Result<Value> {
        let mut tx = self.db.client().start_session().await.map_err(storage)?;
        let now = self.credential(header, &[10002], &mut tx).await?;
        if now.grant != *p {
            return Err(invalid());
        }
        self.connection_import(p, body)
            .await
            .map_err(Error::Inventory)
    }
    async fn manage(&self, user: &str, op: Manage) -> Result<Value> {
        self.management(user, op).await
    }
    async fn authenticate(&self, header: &str, scopes: &[i32]) -> Result<Identity> {
        let mut tx = self.db.client().start_session().await.map_err(storage)?;
        let p = self.credential(header, scopes, &mut tx).await?;
        self.feature("syncDownload")?;
        if matches!(
            scopes,
            [10002 | 20002 | 20004 | 30003 | 30005 | 50002 | 50004 | 60001]
        ) {
            self.feature("dataSync")?
        }
        if scopes == [20006] && !self.training_allowed(&p.grant.user).await? {
            return Err(denied(403, "forbidden", PREVIEW));
        }
        Ok(p)
    }
    async fn sync(&self, id: Identity, call: rec::SyncCall) -> Result<rec::SyncResponse> {
        let g = id.grant;
        self.synchronize(
            &rec::Principal {
                user: g.user,
                account: g.account,
                connection: g.connection,
                version: g.version,
                existing_pairs_only: id.existing_pairs_only,
            },
            self,
            call,
        )
        .await
        .map_err(Error::Recruitment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar_broadcast_read_key_is_separate_and_fail_closed() {
        let check = |key, header| check_read_key(key, header, "活动播报");
        assert!(matches!(check(" ", "Bearer key"), Err(Error::Business(503, _))));
        for header in ["", "Bearer catalog", "Basic key", "Bearer key ", "Bearer  key"] {
            assert!(matches!(check("key", header), Err(Error::Business(401, _))));
        }
        assert!(check("key", "bearer key").is_ok());
    }
    #[test]
    fn kotlin_grant_keeps_long_version_and_nullable_evidence() {
        let mut row = doc! {"_id":"c","userId":"u","accountId":"a","token":digest("test"),"createTime":DateTime::from_millis(123),"scope":[10002],"authorizationVersion":4_000_000_001_i64,"grantedScopes":[10002],"grantEvidence":"confirmed-v1"};
        let t = Token::read(row.clone()).ok().unwrap();
        assert_eq!(t.auth.authorization_version, Some(4_000_000_001));
        assert_eq!(t.created.timestamp_millis(), 123);
        let policy = Policy {
            pause: true,
            write: false,
        };
        assert_eq!(t.auth.access(policy, &[]).effective, vec![10002]);
        row.insert("grantEvidence", Bson::Null);
        let t = Token::read(row).ok().unwrap();
        assert!(t.auth.access(policy, &[]).effective.is_empty());
    }
}
