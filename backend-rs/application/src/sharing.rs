use crate::{account::*, auth::{Failure, Principal}, features::{ShareMode, Value as Feature}, system::ShareState};
use async_trait::async_trait;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use uuid::Uuid;

mod revocation;
pub use revocation::*;

#[derive(PartialEq)]
pub struct Tags {
    pub tags: Value,
    pub revision: i64,
    pub digest: String,
}

#[async_trait]
pub trait Projection: Send + Sync {
    async fn tags(&self, row: &Account, members: Option<&Value>) -> Result<Option<Tags>>;
    async fn operator(&self, row: &Account, enhanced: bool, views: &[String]) -> Result<Value>;
    async fn star(&self, row: &Account, views: &[String]) -> Result<Value>;
}

// The HTTP adapter must hold this through response completion.
pub struct ViewLease {
    view: &'static str,
    _guard: Box<dyn Send + Sync>,
}

pub enum Change {
    Scope(String, bool, bool),
    ConfirmView(String, i64),
    ConfirmContent(String),
    Rotate,
    Revoke,
}

fn mode(state: ShareState, view: &str) -> ShareMode {
    if view == "operator" { state.operator_mode } else { state.star_mode }
}

fn closed(state: ShareState, view: &str) -> i64 {
    if view == "operator" { state.operator } else { state.star }
}

fn format_ok(code: &str) -> bool {
    Uuid::parse_str(code).is_ok_and(|id| id.get_version_num() == 4
        && id.get_variant() == uuid::Variant::RFC4122 && id.to_string() == code)
}

fn tags_scopes(row: &Account) -> Vec<String> {
    let mut scopes = row.grant.effective();
    scopes.push("operator_tags".into());
    scopes.sort();
    scopes.dedup();
    scopes
}

const PREVIEW: Error = Error(409, "share_preview_required", "请先预览并确认将公开的标签");
const REVOKE: Error = Error(409, "share_revocation_required", "请先撤销失效的分享");

impl Service {
    pub(crate) fn issue(&self, row: &Account, state: Option<ShareState>, purpose: &str, extra: impl Serialize) -> Result<String> {
        // ShareVersions uses a private ObjectMapper, independent of HTTP snake_case.
        let signed = state.map(|s| json!({"epoch":s.epoch,"operator":s.operator,"star":s.star,
            "locked":s.locked,"operatorMode":s.operator_mode,"starMode":s.star_mode}));
        self.versions.issue(row, signed, purpose, extra)
    }

    pub(crate) fn settings_version(&self, row: &Account, state: Option<ShareState>) -> Result<String> {
        self.issue(row, state, "settings", [] as [i64; 0])
    }

    pub(crate) async fn active(&self) -> Option<ShareState> {
        let local = ShareState::local(&self.system.features);
        self.system.snapshots.snapshot().await.filter(|s| !s.locked
            && s.operator_mode == local.operator_mode && s.star_mode == local.star_mode)
    }

    fn require_view(&self, view: &str) -> Result<()> {
        let key = match view { "operator" => "shareOperatorBox", "star" => "shareStarBag", _ => return Err(INVALID) };
        if !matches!(self.system.features.public.features.get("onlineShare"),
            Some(Feature::Mode(ShareMode::Full | ShareMode::Structured))) {
            return Err(Error(404, "feature_disabled", "onlineShare"));
        }
        if self.system.features.view_mode(key) == ShareMode::Disabled { return Err(Error(404, "feature_disabled", key)); }
        Ok(())
    }

    async fn valid_code(&self, row: &Account) -> Result<bool> {
        let Some(code) = row.grant.token.as_deref().filter(|s| format_ok(s)) else { return Ok(false); };
        Ok(!self.store.retired(&digest(code)).await?)
    }

    async fn visible(&self, row: &Account, state: Option<ShareState>) -> Result<Vec<String>> {
        let Some(s) = state else { return Ok(vec![]); };
        if !self.valid_code(row).await? { return Ok(vec![]); }
        Ok(VIEWS.into_iter().filter(|v| mode(s, v) != ShareMode::Disabled && row.has_view(v, closed(s, v), s.epoch))
            .map(String::from).collect())
    }

    async fn authorized(&self, code: &str, view: &str) -> Result<(Account, ShareState, Vec<String>)> {
        self.require_view(view)?;
        let state = self.active().await.ok_or(UNAVAILABLE)?;
        if !format_ok(code) { return Err(NOT_SHARED); }
        let row = self.store.shared(code).await?.ok_or(NOT_SHARED)?;
        if row.grant.token.as_deref() != Some(code) || game(&row.game).is_err()
            || !self.users.store.profile(&row.user).await.map_err(|_| UNAVAILABLE)?
                .is_some_and(|u| u.id == row.user && u.status > 0)
        { return Err(NOT_SHARED); }
        self.users.require_account(&row.user, Some("sharing")).await.map_err(|_| NOT_SHARED)?;
        let visible = self.visible(&row, Some(state)).await?;
        if !visible.iter().any(|v| v == view) { return Err(NOT_SHARED); }
        Ok((row, state, visible))
    }

    pub async fn enter_view(&self, view: &'static str) -> Result<ViewLease> {
        self.require_view(view)?;
        Ok(ViewLease { view, _guard: self.system.snapshots.enter().await.ok_or(UNAVAILABLE)? })
    }

    pub async fn view(&self, code: &str, lease: &ViewLease, viewer: Option<&Principal>) -> Result<Value> {
        let view = lease.view;
        let (row, state, visible) = self.authorized(code, view).await?;
        let enhanced = if view == "operator" && let Some(p) = viewer {
            self.users.auth.fresh_user(p).await.is_ok()
        } else { false };
        let body = if view == "operator" {
            let mut data = self.projection.operator(&row, enhanced, &visible).await?;
            let tags = self.confirmed(&row, state, Some(data.get("entries").ok_or(UNAVAILABLE)?)).await?;
            data["tags"] = match tags {
                Some(t) if self.projection.tags(&row, None).await?.as_ref() == Some(&t) => t.tags,
                _ => json!([]),
            };
            data
        } else { self.projection.star(&row, &visible).await? };
        let (current, after, _) = self.authorized(code, view).await?;
        if state != after || !row.same_grant(&current) || row.auto != current.auto || row.game_changed != current.game_changed
            || (enhanced && self.users.auth.fresh_user(viewer.ok_or(NOT_SHARED)?).await.is_err())
        { return Err(NOT_SHARED); }
        Ok(body)
    }

    async fn owner(&self, p: &Principal) -> Result<()> {
        self.users.auth.fresh_user(p).await.map(|_| ()).map_err(|e| match e {
            Failure::Storage => STORAGE,
            _ => Error(401, "share_login_required", "请重新登录后操作"),
        })
    }

    async fn owned(&self, p: &Principal, id: &str) -> Result<Account> {
        self.owner(p).await?;
        self.require(&p.user().id, id).await.map_err(|e| if e == MISSING {
            Error(404, "account_not_found", "档案不存在")
        } else { e })
    }

    async fn confirmed(&self, row: &Account, state: ShareState, members: Option<&Value>) -> Result<Option<Tags>> {
        let Some(c) = &row.grant.content else { return Ok(None); };
        let scopes = row.grant.effective();
        if state.operator_mode != ShareMode::Full || !scopes.iter().any(|s| s == "operator_tags")
            || c.scopes != scopes || c.revision != row.grant.revision || c.epoch != state.epoch
            || row.grant.token.as_deref().is_none_or(|t| digest(t) != c.code_digest)
        { return Ok(None); }
        Ok(self.projection.tags(row, members).await?.filter(|t| t.revision == c.organization_revision && t.digest == c.projection_digest))
    }

    async fn settings(&self, row: &Account, legacy: bool) -> Result<Value> {
        let state = self.active().await;
        let mut visible = self.visible(row, state).await?;
        let active = !visible.is_empty();
        let code = row.grant.token.as_ref().filter(|_| active);
        let saved = row.grant.effective();
        let custom = if let Some(s) = state && visible.iter().any(|v| v == "operator") {
            self.confirmed(row, s, None).await?.is_some()
        } else { false };
        if legacy {
            if custom { visible.push("operator_tags".into()); visible.sort(); }
            return Ok(json!({"account_id":row.account,"active":active,"share_code":code,"scopes":visible}));
        }
        let mut states = BTreeMap::new();
        let mut closures = BTreeMap::new();
        for v in VIEWS {
            states.insert(v, if mode(ShareState::local(&self.system.features), v) == ShareMode::Disabled { "paused" }
                else if state.is_none() { "unknown" }
                else if visible.iter().any(|s| s == v) { "visible" }
                else if saved.iter().any(|s| s == v) { "confirmation_required" } else { "off" });
            if let Some(s) = state { closures.insert(v, closed(s, v)); }
        }
        Ok(json!({"account_id":row.account,"game":row.game,"active":active,"share_code":code,
            "scopes":saved,"available_views":visible,"requires_revocation":row.grant.exists(),"states":states,
            "closed_at":closures,"custom_confirmed":custom,"revision":row.grant.revision,
            "content_epoch":state.map(|s|s.epoch),"version":self.settings_version(row,state)?}))
    }

    pub async fn legacy_operator(&self, p:&Principal, id:&str, method:&str)->Result<Value> {
        let value=match method {
            "DELETE"=>self.change(p,id,None,Change::Scope("operator".into(),false,false),true).await?,
            "POST"=>{self.owned(p,id).await?;return Err(REFRESH)},
            _=>self.settings_for(p,id,true).await?,
        };
        let active=value["scopes"].as_array().is_some_and(|scopes|scopes.iter().any(|v|v=="operator"));
        if method=="PUT"&&!active{return Err(REFRESH)}
        Ok(json!({"account_id":id,"active":active,"share_code":if active{&value["share_code"]}else{&Value::Null}}))
    }

    pub async fn settings_for(&self, p: &Principal, id: &str, legacy: bool) -> Result<Value> {
        self.settings(&self.owned(p, id).await?, legacy).await
    }

    async fn preview_tags(&self, row: &Account, state: Option<ShareState>) -> Result<(Tags, String)> {
        self.require_view("operator")?;
        if self.system.features.view_mode("shareOperatorBox") != ShareMode::Full {
            return Err(Error(404, "feature_disabled", "onlineShare"));
        }
        if state.is_none() { return Err(UNAVAILABLE); }
        if !self.visible(row, state).await?.iter().any(|v| v == "operator") {
            return Err(Error(409, "share_view_required", "请先开启并确认密探 BOX 分享"));
        }
        let tags = self.projection.tags(row, None).await?.ok_or(Error(409, "share_tags_empty", "没有可公开的标签，请先为已持有的密探添加标签"))?;
        let version = self.issue(row, state, "content", (tags_scopes(row), tags.revision, &tags.digest))?;
        Ok((tags, version))
    }

    pub async fn preview(&self, p: &Principal, id: &str, version: Option<&str>) -> Result<Value> {
        let row = self.owned(p, id).await?;
        let state = self.active().await;
        Versions::check(version, &self.settings_version(&row, state)?)?;
        let (tags, preview) = self.preview_tags(&row, state).await?;
        Ok(json!({"tags":tags.tags,"preview":preview,"before":row.grant.effective(),"after":tags_scopes(&row)}))
    }

    async fn apply(&self, row: &Account, op: &Change, state: Option<ShareState>) -> Result<Grant> {
        let current = row.grant.effective();
        let mut scopes = current.clone();
        let mut views: indexmap::IndexMap<_, _> = current.iter().filter(|v| VIEWS.contains(&v.as_str()))
            .filter_map(|v| row.previous(v).map(|n| (v.clone(), n))).collect();
        let revision = row.grant.next()?;
        let mut content = None;
        match op {
            Change::Revoke => return if row.grant.exists() { row.grant.revoked() } else { Ok(row.grant.clone()) },
            Change::Rotate => {
                if current.is_empty() { return Ok(row.grant.clone()); }
                if !self.valid_code(row).await? { return Err(REVOKE); }
            }
            Change::Scope(scope, enabled, acknowledged) => {
                if !VIEWS.contains(&scope.as_str()) && scope != "operator_tags" { return Err(INVALID); }
                if *enabled {
                    if scope == "operator_tags" { return Err(PREVIEW); }
                    self.require_view(scope)?;
                    if !acknowledged { return Err(Error(409, "share_confirmation_required", "请确认分享范围和旧链接的影响")); }
                    let s = state.ok_or(UNAVAILABLE)?;
                    if current.contains(scope) {
                        if !self.visible(row, state).await?.contains(scope) {
                            return Err(Error(409, "share_confirmation_required", "请重新确认该视图"));
                        }
                        return Ok(row.grant.clone());
                    }
                    if !current.is_empty() && !self.valid_code(row).await? { return Err(REVOKE); }
                    scopes.push(scope.clone());
                    scopes.sort();
                    views.insert(scope.clone(), s.epoch);
                } else {
                    if !current.contains(scope) { return Ok(row.grant.clone()); }
                    scopes.retain(|v| v != scope && !(scope == "operator" && v == "operator_tags"));
                }
            }
            Change::ConfirmView(view, at) => {
                self.require_view(view)?;
                let s = state.ok_or(UNAVAILABLE)?;
                if closed(s, view) != *at || !current.contains(view) || !self.valid_code(row).await? { return Err(REVISION); }
                if self.visible(row, state).await?.contains(view) { return Ok(row.grant.clone()); }
                views.insert(view.clone(), s.epoch);
            }
            Change::ConfirmContent(preview) => {
                let (tags, expected) = self.preview_tags(row, state).await?;
                Versions::check(Some(preview), &expected)?;
                scopes = tags_scopes(row);
                content = Some(Approval {
                    code_digest: digest(row.grant.token.as_deref().ok_or(REVISION)?),
                    scopes: scopes.clone(), epoch: state.ok_or(UNAVAILABLE)?.epoch, revision,
                    organization_revision: tags.revision, projection_digest: tags.digest,
                });
            }
        }
        let token = if scopes.is_empty() { None }
            else if current.is_empty() || matches!(op, Change::Rotate) { Some(Uuid::new_v4().to_string()) }
            else { row.grant.token.clone() };
        views.retain(|view, _| scopes.contains(view));
        Ok(Grant { game: token.as_ref().map(|_| row.game.clone()), token, scopes: Some(scopes), views, revision, content })
    }

    pub async fn change(&self, p: &Principal, id: &str, version: Option<&str>, op: Change, legacy: bool) -> Result<Value> {
        let original = self.owned(p, id).await?;
        if legacy {
            match &op {
                Change::Scope(v, _, _) if !VIEWS.contains(&v.as_str()) && v != "operator_tags" => return Err(INVALID),
                Change::Scope(v, true, _) if v == "operator_tags" => return Err(PREVIEW),
                Change::Scope(_, false, _) | Change::Revoke => (),
                _ => return Err(REFRESH),
            }
        }
        let state = self.active().await;
        if !legacy { Versions::check(version, &self.settings_version(&original, state)?)?; }
        let expanding = matches!(op, Change::Scope(_, true, _) | Change::ConfirmView(..) | Change::ConfirmContent(_));
        let _lease = if expanding { Some(self.system.snapshots.enter().await.ok_or(UNAVAILABLE)?) } else { None };
        let mut row = original.clone();
        for _ in 0..3 {
            if row.grant.token != original.grant.token { return Err(CODE_CHANGED); }
            if !row.same_grant(&original) || (expanding && self.active().await != state) { return Err(REVISION); }
            let grant = self.apply(&row, &op, state).await?;
            if grant == row.grant { return self.settings(&row, legacy).await; }
            self.owner(p).await?;
            if expanding && (state.is_none() || self.active().await != state) { return Err(UNAVAILABLE); }
            let write = async {
                let mut work = self.store.work(true).await?;
                let saved = work.share(&row, &grant).await?;
                work.commit().await?;
                Ok(saved)
            }.await;
            match write {
                Ok(saved) => return self.settings(&saved, legacy).await,
                Err(DUPLICATE | CONFLICT | REVISION) => row = self.owned(p, id).await?,
                Err(e) => return Err(e),
            }
        }
        if row.grant.token != original.grant.token { return Err(Error(409, "share_code_changed", REVISION.2)); }
        if !row.same_grant(&original) { return Err(REVISION); }
        Err(Error(409, "share_code_generation_failed", "无法更新分享码，请刷新后重试"))
    }
}
