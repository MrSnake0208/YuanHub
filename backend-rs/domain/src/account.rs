use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use hmac::{Hmac, KeyInit, Mac};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use subtle::ConstantTimeEq;

pub type Time = DateTime<Utc>;
pub const DEFAULT_GAME: &str = "代号鸢";
pub const VIEWS: [&str; 2] = ["operator", "star"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error(pub u16, pub &'static str, pub &'static str);
pub type Result<T> = std::result::Result<T, Error>;
pub const STORAGE: Error = Error(503, "service_unavailable", "服务暂时不可用，请稍后重试");
pub const UNAVAILABLE: Error = Error(503, "share_unavailable", "分享暂时不可用，请稍后再试");
pub const MISSING: Error = Error(404, "account_not_found", "Account not found");
pub const NOT_SHARED: Error = Error(404, "share_not_found", "分享不存在或已失效");
pub const CONFLICT: Error = Error(409, "account_changed", "账号正在被修改，请刷新后重试");
pub const DUPLICATE: Error = Error(409, "account_name_conflict", "这个游戏里已有同名账号，请换一个名称");
pub const REVISION: Error = Error(409, "share_revision_changed", "分享设置已变化，请刷新后重试");
pub const REFRESH: Error = Error(409, "share_refresh_required", "请刷新后使用新版分享设置");
pub const CODE_CHANGED: Error = Error(409, "share_code_changed", "分享码已变化，请刷新后重试");
pub const INVALID: Error = Error(422, "share_scope_invalid", "请检查分享范围");
pub const ABSENT: Error = Error(404, "revocation_not_found", "请重新验证身份");
pub const LOGIN: Error = Error(401, "login_required", "请重新登录并验证身份");

pub fn game(value: &str) -> Result<()> {
    if matches!(value, DEFAULT_GAME | "如鸢") { Ok(()) }
    else { Err(Error(422, "invalid_game", "game 只允许 代号鸢 或 如鸢")) }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Approval {
    pub code_digest: String,
    pub scopes: Vec<String>,
    pub epoch: i64,
    pub revision: i64,
    pub organization_revision: i64,
    pub projection_digest: String,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Grant {
    pub token: Option<String>,
    pub scopes: Option<Vec<String>>,
    pub revision: i64,
    pub game: Option<String>,
    pub views: IndexMap<String, i64>,
    pub content: Option<Approval>,
}

impl Grant {
    pub fn exists(&self) -> bool {
        self.token.is_some() || self.scopes.as_ref().is_some_and(|s| !s.is_empty())
            || self.game.is_some() || !self.views.is_empty() || self.content.is_some()
    }

    pub fn next(&self) -> Result<i64> {
        if (0..i64::MAX).contains(&self.revision) { Ok(self.revision + 1) } else { Err(REVISION) }
    }

    pub fn revoked(&self) -> Result<Self> {
        Ok(Self { revision: self.next()?, scopes: Some(vec![]), ..Self::default() })
    }

    pub fn effective(&self) -> Vec<String> {
        if self.token.as_deref().is_none_or(|t| t.trim().is_empty()) { return vec![]; }
        let Some(saved) = &self.scopes else { return vec!["operator".into()]; };
        ["operator", "operator_tags", "star"].into_iter()
            .filter(|s| saved.iter().any(|v| v == s)
                && (*s != "operator_tags" || saved.iter().any(|v| v == "operator")))
            .map(String::from).collect()
    }
}

#[derive(Clone)]
pub struct Account {
    pub id: String,
    pub user: String,
    pub account: String,
    pub name: String,
    pub game: String,
    pub created: Time,
    pub updated: Time,
    pub auto: bool,
    pub preference: Option<String>,
    pub preferences: BTreeMap<String, String>,
    pub game_changed: Option<Time>,
    pub grant: Grant,
}

impl Account {
    pub fn same_grant(&self, other: &Self) -> bool {
        self.id == other.id && self.user == other.user && self.account == other.account
            && self.game == other.game && self.grant == other.grant
    }

    pub fn previous(&self, view: &str) -> Option<i64> {
        if self.grant.game.as_ref() == Some(&self.game) { self.grant.views.get(view).copied() }
        else if self.grant.revision == 0 && self.grant.game.is_none() && self.game_changed.is_none() { Some(0) }
        else { None }
    }

    pub fn has_view(&self, view: &str, closed: i64, epoch: i64) -> bool {
        let g = &self.grant;
        if g.revision < 0 || !VIEWS.contains(&view) || !g.effective().iter().any(|v| v == view) { return false; }
        let legacy = g.revision == 0 && g.game.is_none() && self.game_changed.is_none();
        if !legacy && (g.game.as_ref() != Some(&self.game) || g.scopes.is_none()) { return false; }
        match g.views.get(view) {
            None => legacy && closed == 0,
            Some(value) => g.game.as_ref() == Some(&self.game) && (closed..=epoch).contains(value),
        }
    }

    pub fn identity(&self) -> String {
        hash(&[&self.id, &self.account, &instant(self.created), &self.game, &self.name])
    }
}

pub fn instant(time: Time) -> String {
    time.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)
}

pub fn digest(code: &str) -> String { hex::encode(Sha256::digest(code.as_bytes())) }

pub fn hash(fields: &[&str]) -> String {
    let mut hash = Sha256::new();
    for s in fields {
        hash.update(format!("{}:", s.encode_utf16().count()));
        hash.update(s.as_bytes());
    }
    hex::encode(hash.finalize())
}

pub fn reference(s: &str) -> bool {
    s.len() == 43 && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub struct Versions {
    key: Hmac<Sha256>,
    pub instance: [String; 2],
    revision: String,
}

impl Versions {
    pub fn new(key: &str, instance: [String; 2], revision: String) -> Result<Self> {
        Ok(Self { key: Hmac::new_from_slice(key.as_bytes()).map_err(|_| STORAGE)?, instance, revision })
    }

    fn sign(&self, fields: impl Serialize) -> Result<String> {
        let mut mac = self.key.clone();
        mac.update(&serde_json::to_vec(&fields).map_err(|_| STORAGE)?);
        Ok(URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
    }

    pub fn issue(&self, row: &Account, state: impl Serialize, purpose: &str, extra: impl Serialize) -> Result<String> {
        let g = &row.grant;
        let code = self.sign(("share-code-v2", &self.instance, &row.user, &row.account, &row.id, &g.token))?;
        // BSON equality preserves insertion order. Only the signature sorts keys.
        let views = g.views.iter().collect::<BTreeMap<_, _>>();
        let version = self.sign(("share-version-v2", purpose, &code, &row.game, g.revision, &g.scopes,
            &g.game, views, &g.content, state, &self.revision, extra))?;
        Ok(format!("\"{code}.{version}\""))
    }

    pub fn check(provided: Option<&str>, expected: &str) -> Result<()> {
        let raw = provided.and_then(|s| s.strip_prefix('"')).and_then(|s| s.strip_suffix('"')).ok_or(REFRESH)?;
        let (code, version) = raw.split_once('.').ok_or(REFRESH)?;
        if !reference(code) || !reference(version) { return Err(REFRESH); }
        if !bool::from(code.as_bytes().ct_eq(&expected.as_bytes()[1..44])) { return Err(CODE_CHANGED); }
        if !bool::from(provided.unwrap_or_default().as_bytes().ct_eq(expected.as_bytes())) { return Err(REVISION); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_and_empty_are_distinct_and_closures_need_a_grant() {
        let mut row = Account { id: "row".into(), user: "u".into(), account: "a".into(), name: "名".into(),
            game: DEFAULT_GAME.into(), created: Time::UNIX_EPOCH, updated: Time::UNIX_EPOCH, auto: true,
            preference: None, preferences: BTreeMap::new(), game_changed: None,
            grant: Grant { token: Some("legacy".into()), ..Grant::default() } };
        assert!(row.has_view("operator", 0, 1));
        assert!(!row.has_view("operator", 1, 2));
        assert!(!row.has_view("star", 0, 1));
        row.grant.scopes = Some(vec![]);
        assert!(!row.has_view("operator", 0, 1));
        assert!(row.grant.exists());
        let versions = Versions::new("fixture", Default::default(), String::new()).unwrap();
        let issue = |row: &Account| versions.issue(row, None::<i64>, "settings", [] as [i64; 0]).unwrap();
        let before = issue(&row);
        assert_eq!(Versions::check(Some(&before), &before), Ok(()));
        row.grant.revision += 1;
        assert_eq!(Versions::check(Some(&before), &issue(&row)), Err(REVISION));
        row.user.push('2');
        assert_eq!(Versions::check(Some(&before), &issue(&row)), Err(CODE_CHANGED));
        assert_eq!(hash(&["😀", "a"]), digest("2:😀1:a"));
    }
}
