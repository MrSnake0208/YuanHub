use crate::{error::ApiError, user};
use axum::{
    extract::{ConnectInfo, FromRequestParts, MatchedPath, OptionalFromRequestParts, Request, State},
    http::{HeaderName, HeaderValue, Method, StatusCode, header, request::Parts},
    middleware::Next,
    response::{IntoResponse, Response},
};
use regex::Regex;
use std::{convert::Infallible, net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr}, sync::Arc};
use yuanhub_application::{auth::{Failure, Principal}, consent::{Error, Service}};
use yuanhub_application::{admin::Permission, beta};

#[derive(Clone)]
pub struct Authenticated(Principal);

impl Authenticated {
    pub fn principal(&self) -> &Principal {
        &self.0
    }

    pub fn user_id(&self) -> &str {
        &self.0.user().id
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Authenticated {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts.extensions.get::<Self>().cloned().ok_or_else(|| denied(parts.uri.path(), false))
    }
}

impl<S: Send + Sync> OptionalFromRequestParts<S> for Authenticated {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Option<Self>, Self::Rejection> {
        Ok(parts.extensions.get::<Self>().cloned())
    }
}

#[derive(Clone)]
pub(crate) struct Security {
    pub service: Arc<Service>,
    pub beta: Arc<beta::Service>,
    pub header: HeaderName,
    pub local: bool,
    pub proxies: Regex,
}

#[derive(Debug, PartialEq)]
enum Access { Anonymous, Public, Required }

fn subtree(path: &str, root: &str) -> bool {
    path == root || path.strip_prefix(root).is_some_and(|rest| rest.starts_with('/'))
}

fn skip_jwt(method: &Method, path: &str) -> bool {
    (method == Method::GET && (subtree(path, "/v1/public/documents") || path.starts_with("/documents/")))
        || (method == Method::POST && path == "/user/registration/result")
}

fn policy(method: &Method, path: &str, local: bool) -> Access {
    if local && (path == "/ready" || subtree(path, "/demo")) {
        return Access::Public;
    }
    if matches!(path, "/user/login" | "/user/register" | "/user/sendRegistrationToken")
        || (method == Method::POST && matches!(path,
            "/user/registration/start" | "/user/registration/display" | "/user/registration/cancel"))
    {
        return Access::Anonymous;
    }
    if matches!(path,
        "/" | "/error" | "/version" | "/actuator/health" | "/v1/beta/status" | "/user/info"
        | "/user/password/reset_request" | "/user/password/reset" | "/user/refresh" | "/user/logout"
        | "/swagger-ui.html" | "/v1/inventory/catalog" | "/v1/operator/catalog"
        | "/v1/recruitment/catalog" | "/user/open-api/permissions")
        || ["/actuator/health", "/v3/api-docs", "/swagger-ui", "/v1/level/catalog",
            "/v1/changelog", "/avatar", "/xinzhi", "/portraits", "/media", "/open-api"]
            .iter().any(|root| subtree(path, root))
    {
        return Access::Public;
    }
    let segments: Vec<_> = path.trim_start_matches('/').split('/').collect();
    if !segments.contains(&"") && matches!(segments.as_slice(),
        ["v1", "inventory", "catalog", "icons", _, image] if image.ends_with(".png"))
    {
        return Access::Public;
    }
    if method == Method::GET && (matches!(path,
        "/v1/public/documents" | "/documents/S" | "/documents/P" | "/v1/public/config"
        | "/v1/redeem-codes" | "/hub/ledger/catalog" | "/v1/help/articles" | "/v1/help/search")
        || subtree(path, "/hub/post") || path == "/v1/help/articles/"
        || (!segments.contains(&"") && matches!(segments.as_slice(),
            ["v1", "public", "documents", _, "versions", _]
            | ["documents", "S" | "P", "versions", _]
            | ["v1", "operator" | "star", "share", "view", _]
            | ["v1", "help", "articles" | "pages", _])))
    {
        return Access::Public;
    }
    if method == Method::POST && matches!(path, "/user/registration/result"
        | "/v1/operator/share/view" | "/v1/star/share/view" | "/v1/release/changelog-draft")
    {
        return Access::Public;
    }
    Access::Required
}

fn denied(path: &str, authenticated: bool) -> ApiError {
    if ["/v1/inventory", "/v1/star-state", "/v1/star-loadout", "/v1/recruitment", "/open-api/inventory"]
        .iter().any(|prefix| path.starts_with(prefix))
    {
        ApiError::InventoryDenied(authenticated)
    } else if authenticated {
        ApiError::Forbidden
    } else {
        ApiError::Unauthorized
    }
}

fn cooling_access(access: &Access, method: &Method, path: &str) -> Result<bool, ApiError> {
    if *access == Access::Public { return Ok(false); }
    if matches!((method.as_str(), path), ("GET" | "DELETE", "/user/closure")) { return Ok(true); }
    Err(ApiError::Gate(StatusCode::FORBIDDEN, "account_closing", "账号正在注销，撤销后可继续使用".into()))
}

pub(crate) async fn filter(State(chain): State<Security>, mut req: Request, next: Next) -> Response {
    req.extensions_mut().remove::<Authenticated>();
    let path = req.uri().path();
    let local = chain.local && (path == "/ready" || subtree(path, "/demo"));
    let token = req.headers().get(&chain.header).and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "));
    let principal = if !local && !skip_jwt(req.method(), path) && let Some(token) = token {
        match chain.service.auth.authenticate(token).await {
            Ok(principal) => Some(Authenticated(principal)),
            Err(Failure::Storage) => return crate::FailureClass("storage").mark(StatusCode::SERVICE_UNAVAILABLE.into_response()),
            Err(_) => None,
        }
    } else {
        None
    };
    let access = policy(req.method(), path, chain.local);
    let public = access == Access::Public;
    // Public handlers must see a cooling caller as anonymous, including optional personalization.
    let principal = if principal.as_ref().is_some_and(|p| p.principal().user().closure_deadline.is_some()) {
        match cooling_access(&access, req.method(), path) {
            Ok(true) => principal,
            Ok(false) => None,
            Err(error) => return error.into_response(),
        }
    } else { principal };
    match (access, principal) {
        (Access::Required, None) => return denied(path, false).into_response(),
        (Access::Anonymous, Some(_)) => return denied(path, true).into_response(),
        (_, Some(principal)) => { req.extensions_mut().insert(principal); }
        (_, None) => {}
    }
    let route = req.extensions().get::<MatchedPath>().map(MatchedPath::as_str);
    if let Some(route) = route && (public || subtree(route, "/v1/admin/operator-growth"))
        && !acceptable(&req, route) {
        if route == "/error" { return StatusCode::INTERNAL_SERVER_ERROR.into_response(); }
        let mut response = StatusCode::NOT_ACCEPTABLE.into_response();
        // Controllers without a produces condition set these before conversion fails.
        match route {
            "/version" | "/v1/star/share/view" | "/v1/operator/share/view"
            | "/v1/star/share/view/{code}" | "/v1/operator/share/view/{shareCode}" => {
                response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
            }
            "/v1/public/config" => { response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store")); }
            "/user/info" | "/hub/post" | "/hub/post/{id}" | "/hub/post/user/{userId}" => profile_headers(response.headers_mut()),
            _ => {}
        }
        return response;
    }
    let missing_post = route.is_none() && subtree(req.uri().path(), "/hub/post");
    let mut response = next.run(req).await;
    if missing_post { profile_headers(response.headers_mut()); }
    response
}

fn acceptable(req: &Request, route: &str) -> bool {
    if !matches!(*req.method(), Method::GET | Method::HEAD | Method::POST)
        || !req.headers().contains_key(header::ACCEPT) { return true; }
    let mime = match route {
        "/v1/inventory/catalog/icons/{id}/{image}" => "image/png",
        path if path.starts_with("/documents/") => "text/html",
        "/v1/operator/share/view" | "/v1/star/share/view" | "/user/registration/result"
            if req.method() == Method::POST => "application/json",
        path if subtree(path, "/v1/admin/operator-growth") => "application/json",
        _ if req.method() == Method::POST => return true,
        "/" | "/error" | "/version" | "/ready" | "/demo" | "/demo/{id}" | "/user/info" | "/user/open-api/permissions"
        | "/v3/api-docs" | "/v1/beta/status" | "/v1/public/config" | "/v1/public/documents"
        | "/v1/public/documents/{kind}/versions/{id}" | "/v1/inventory/catalog" | "/v1/operator/catalog"
        | "/v1/recruitment/catalog" | "/v1/level/catalog" | "/v1/level/catalog/{levelKey}"
        | "/v1/redeem-codes" | "/hub/ledger/catalog" | "/v1/changelog"
        | "/open-api/operator/catalog" | "/open-api/achievements/catalog" | "/open-api/achievements/scan-catalog" | "/open-api/calendar/broadcast"
        | "/v1/operator/share/view/{shareCode}" | "/v1/star/share/view/{code}"
        | "/v1/help/articles" | "/v1/help/articles/{id}" | "/v1/help/pages/{key}" | "/v1/help/search"
        | "/hub/post" | "/hub/post/{id}" | "/hub/post/user/{userId}" => "application/json",
        _ => return true,
    };
    req.headers().get_all(header::ACCEPT).iter().filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(',')).any(|range| {
            let ty = range.split(';').next().unwrap_or_default().trim();
            ty == "*/*" || ty.eq_ignore_ascii_case(mime)
                || ty.strip_suffix("/*").is_some_and(|prefix| mime.split('/').next().is_some_and(|kind| kind.eq_ignore_ascii_case(prefix)))
        })
}

fn profile_headers(headers: &mut axum::http::HeaderMap) {
    headers.entry(header::CACHE_CONTROL).or_insert(HeaderValue::from_static("private, no-store"));
    headers.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    headers.insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow, noarchive, nosnippet"));
    headers.append(header::VARY, HeaderValue::from_static("Authorization"));
}

// The consent exemption does not grant access through the remaining feature and beta gates.
fn business_allowed(route: &str) -> bool {
    if crate::openapi::registered(route) { return true; }
    if matches!(route, "/v1/recruitment/catalog" | "/v1/recruitment/export" | "/v1/recruitment/archive" | "/v1/recruitment/events"
        | "/v1/recruitment/batches" | "/v1/recruitment/commands" | "/v1/recruitment/access/me"
        | "/v1/recruitment/import/preview" | "/v1/recruitment/import/commit" | "/v1/recruitment/sync/batches"
        | "/v1/recruitment/sync/undo/preview" | "/v1/recruitment/sync/undo/commit"
        | "/v1/admin/recruitment-catalog" | "/v1/admin/recruitment-catalog/import"
        | "/v1/admin/recruitment-catalog/{poolId}" | "/v1/admin/recruitment-access"
        | "/v1/admin/recruitment-access/mode" | "/v1/admin/recruitment-access/users"
        | "/v1/admin/recruitment-access/users/{userId}") { return true; }
    if matches!(route, "/v1/star/share/view" | "/v1/star/share/view/{code}" | "/v1/star-state/current"
        | "/v1/star-state/rebuild" | "/v1/star-state/recovery-points" | "/v1/star-state/recovery-points/{pointId}/restore"
        | "/v1/star-loadout/current" | "/v1/star-loadout-presets/current" | "/v1/star-state/completion-context"
        | "/v1/star-state/completions" | "/v1/star-state/completions/{operationId}" | "/v1/star/inventory-sync"
        | "/v1/star/inventory-sync/preview" | "/v1/star-state/plan-inheritance/pending"
        | "/v1/star-state/plan-inheritance/confirm" | "/v1/star-state/plan-inheritance/discard"
        | "/open-api/star/inventory-sync" | "/open-api/star/inventory-sync/scoped" | "/open-api/star/inventory-sync/{scanId}"
        | "/open-api/star/inventory" | "/open-api/star/inventory/ops") { return true; }
    if matches!(route,
        "/v1/operator/share" | "/v1/operator/share/regenerate" | "/v1/operator/share/view" | "/v1/operator/share/view/{shareCode}"
        | "/v1/operator/panel/battle/catalog" | "/v1/operator/panel/battle/preview"
        | "/v1/operator/panel/battle/drafts" | "/v1/operator/panel/battle/drafts/{id}"
        | "/v1/operator/panel/preview" | "/v1/operator/panel/current" | "/v1/operator/panel/garrison-options"
        | "/v1/operator/panel-contribution" | "/v1/operator/panel-contribution/window" | "/v1/operator/panel-contribution/submissions"
        | "/v1/operator/panel-contribution/submissions/uploads" | "/v1/operator/panel-contribution/submissions/direct"
        | "/v1/operator/panel-contribution/submissions/{id}/withdraw" | "/v1/operator/panel-contribution/admin/reviews"
        | "/v1/operator/panel-contribution/admin/reviews/{id}" | "/v1/operator/panel-contribution/reviews/{id}/reference"
        | "/v1/operator/panel-contribution/admin/config" | "/v1/operator/panel-contribution/admin/progress"
        | "/v1/operator/catalog" | "/v1/operator/current" | "/v1/operator/current/{operatorId}"
        | "/v1/operator/import" | "/v1/operator/import/preview" | "/v1/operator/scan-reviews"
        | "/v1/operator/records" | "/v1/operator/records/{recordId}" | "/v1/operator/export"
        | "/v1/operator/growth-targets"
        | "/v1/operator/growth-targets/{operatorId}"
        | "/v1/operator/heart-pickups"
        | "/v1/operator/heart-targets"
        | "/v1/operator/training-workspace"
        | "/v1/operator/training-workspace/import-local"
        | "/v1/operator/training-plans/{planId}/stamina-schedule"
        | "/v1/operator/training-plans/{planId}/lifecycle"
        | "/v1/operator/training-plans/{planId}/members/{operatorId}/remove"
        | "/v1/operator/reserve-workspace"
        | "/v1/operator/custom-spend-templates"
        | "/v1/operator/training-plans/{planId}/daily-tasks"
        | "/v1/operator/training-plans/{planId}/daily-tasks/reserve"
        | "/v1/operator/training-plans/{planId}/daily-tasks/{entryId}"
        | "/v1/operator/training-run"
        | "/v1/operator/training-run/review-accounts"
        | "/v1/operator/training-run/batches/{execution_id}/resolve"
        | "/v1/operator/heart-targets/{operatorId}"
        | "/v1/operator/resets"
        | "/v1/operator/upgrades/preview"
        | "/v1/operator/upgrades/execute"
        | "/v1/operator/upgrades/{id}/undo-preview"
        | "/v1/operator/upgrades/{id}/undo"
        | "/v1/operator/resets/preview"
        | "/v1/operator/resets/execute"
        | "/v1/operator/resets/{id}/undo-preview"
        | "/v1/operator/resets/{id}/undo"
        | "/v1/operator/annotations" | "/v1/operator/annotations/{operatorId}" | "/v1/operator/organization"
        | "/v1/operator/relationships" | "/v1/operator/relationships/catalog" | "/v1/operator/{operatorId}/milestones"
        | "/v1/admin/operator-growth/context" | "/v1/admin/operator-growth/resolve"
        | "/v1/admin/operator-growth/preview" | "/v1/admin/operator-growth/export"
        | "/v1/admin/operator-catalog" | "/v1/admin/operator-catalog/{operatorId}" | "/v1/admin/operator-catalog/portrait/preview"
        | "/v1/admin/operator-catalog/{operatorId}/avatar" | "/v1/admin/operator-catalog/{operatorId}/xinzhi"
        | "/v1/admin/operator-catalog/{operatorId}/portrait") { return true; }
    if matches!(route, "/v1/inventory/current" | "/v1/inventory/item-summary" | "/v1/inventory/import"
        | "/v1/inventory/reward-annotations/preview" | "/v1/inventory/reward-annotations"
        | "/v1/inventory/records" | "/v1/inventory/records/{recordId}" | "/v1/inventory/records/{recordId}/restore"
        | "/v1/inventory/records/{recordId}/entries" | "/v1/inventory/records/{recordId}/entries/{entryId}"
        | "/v1/inventory/agent-favorites"
        | "/v1/inventory/agent-favorites/{agentId}" | "/v1/inventory/acquired" | "/v1/inventory/acquired-summary"
        | "/v1/inventory/export" | "/v1/inventory/draw-resources" | "/v1/inventory/catalog"
        | "/v1/inventory/mailbox-reserve" | "/v1/inventory/mailbox-reserve/history"
        | "/v1/inventory/mailbox-reserve/sync" | "/v1/inventory/mailbox-reserve/daily-status"
        | "/v1/inventory/mailbox-reserve/claim"
        | "/v1/inventory/catalog/icons/{id}/{image}" | "/v1/admin/item-catalog" | "/v1/admin/item-catalog/image-hosts" | "/v1/admin/item-catalog/{id}") { return true; }
    if crate::catalogs::registered(route) { return true; }
    matches!(route,
        "/demo" | "/demo/{id}" | "/v1/stronghold" | "/v1/year-review"
        | "/v1/battle-drafts" | "/v1/battle-drafts/{id}" | "/v1/battle-presets" | "/v1/battle-presets/{id}"
        | "/user/integration-tokens" | "/user/integration-tokens/scopes" | "/user/integration-tokens/{tokenId}"
        | "/open-api/feedback/queue" | "/open-api/feedback/{id}" | "/open-api/feedback/{id}/events"
        | "/open-api/feedback/{id}/attachments/{mediaId}" | "/open-api/feedback/{id}/analysis"
        | crate::diagnostics::REWARD_ROUTE | "/v1/admin/maayuan-diagnostics/events"
        | "/v1/admin/maayuan-diagnostics/issues" | "/v1/admin/maayuan-diagnostics/issues/{id}"
        | "/v1/admin/maayuan-diagnostics/events/{eventId}" | "/v1/admin/maayuan-diagnostics/events/{eventId}/media/{assetId}"
        | "/v1/admin/maayuan-diagnostics/events/{eventId}/log"
        | "/open-api/maayuan-diagnostics/events" | "/open-api/maayuan-diagnostics/issues" | "/open-api/maayuan-diagnostics/issues/{id}"
        | "/open-api/maayuan-diagnostics/events/{eventId}" | "/open-api/maayuan-diagnostics/events/{eventId}/media/{assetId}"
        | "/open-api/maayuan-diagnostics/issues/{id}/analysis"
        | "/v1/operator/panel-contribution/submissions/{id}/images/{index}"
        | "/v1/operator/panel-contribution/submissions/{id}/images/{index}/url" | "/" | "/ready" | "/version" | "/version/clients" | "/v1/public/config"
        | "/user/login" | "/user/refresh" | "/user/logout" | "/user/register" | "/user/sendRegistrationToken"
        | "/user/password/reset" | "/user/password/reset_request" | "/user/update/password" | "/user/update/info"
        | "/user/closure" | "/user/closure/code"
        | "/user/info" | "/user/search" | "/user/choices" | "/user/choices/decisions"
        | "/user/notice/start" | "/user/notice/display" | "/user/registration/start"
        | "/user/registration/display" | "/user/registration/result" | "/user/registration/cancel"
        | "/v1/public/documents" | "/v1/public/documents/{kind}/versions/{id}"
        | "/v1/admin/access/me" | "/v1/admin/roles/users" | "/v1/admin/roles/users/{userId}" | "/v1/admin/audit-logs"
        | "/v1/admin/beta" | "/v1/admin/beta/admissions" | "/v1/admin/beta/capacity"
        | "/v1/admin/beta/mode" | "/v1/admin/beta/local-reset"
        | "/v1/beta/status" | "/v1/beta/me" | "/v1/beta/join" | "/v1/beta/waitlist" | "/v1/beta/test-reset"
        | "/v1/notifications" | "/v1/notifications/unread-count" | "/v1/notifications/events"
        | "/v1/notifications/{id}/read" | "/v1/notifications/read-all"
        | "/v1/reports" | "/v1/reports/unread-products" | "/v1/reports/access" | "/v1/reports/{id}"
        | "/v1/reports/{id}/messages" | "/v1/reports/{id}/status" | "/v1/reports/{id}/attachments/{mediaId}"
        | "/v1/admin/feedback/{id}" | "/v1/admin/feedback/queue" | "/v1/admin/feedback/queue/unread-summary"
        | "/v1/admin/feedback/{id}/work-area" | "/v1/admin/feedback/{id}/events" | "/v1/admin/feedback/{id}/park"
        | "/v1/admin/feedback/{id}/unpark" | "/v1/admin/feedback/{id}/read" | "/v1/admin/feedback/{id}/publish"
        | "/v1/admin/feedback/{id}/unpublish" | "/v1/admin/feedback/{id}/public-status" | "/v1/admin/feedback/{id}/merge"
        | "/v1/admin/feedback/{id}/type" | "/v1/admin/feedback/version-options" | "/v1/admin/feedback/{id}/versions"
        | "/v1/admin/feedback-access" | "/v1/admin/feedback-access/users" | "/v1/admin/feedback-access/{userId}"
        | "/v1/admin/feedback-categories" | "/v1/admin/feedback-categories/order" | "/v1/admin/feedback-categories/{key}"
        | "/v1/admin/feedback-categories/{key}/visibility"
        | "/v1/nav/preferences/{mode}" | "/v1/today/preferences/{mode}"
        | "/hub/post" | "/hub/post/{id}" | "/hub/post/user/{userId}"
        | "/v1/changelog" | "/v1/release/changelog-draft" | "/v1/admin/changelog"
        | "/v1/admin/changelog/{id}/draft" | "/v1/admin/changelog/{id}/submit"
        | "/v1/admin/changelog/{id}/approve" | "/v1/admin/changelog/{id}/reject"
        | "/v1/admin/changelog/{id}/withdraw"
        | "/v1/media/upload" | "/v1/help/articles" | "/v1/help/articles/{id}" | "/v1/help/pages/{key}" | "/v1/help/search"
        | "/v1/admin/help/articles" | "/v1/admin/help/articles/{id}" | "/v1/admin/help/articles/{id}/draft"
        | "/v1/admin/help/articles/{id}/publish" | "/v1/admin/help/articles/{id}/withdraw"
        | "/v1/admin/help/articles/{id}/delete" | "/v1/admin/help/articles/{id}/restore"
        | "/v1/admin/help/articles/{id}/history" | "/v1/admin/help/articles/{id}/history/{version}"
        | "/v1/admin/help/articles/{id}/history/{version}/restore" | "/v1/admin/help/options"
        | "/v1/admin/help/categories" | "/v1/admin/help/categories/{id}" | "/v1/admin/help/categories/{id}/move"
        | "/v1/accounts" | "/v1/accounts/{accountId}" | "/v1/accounts/{accountId}/events"
        | "/v1/accounts/{accountId}/game-check" | "/v1/accounts/{accountId}/game"
        | "/v1/accounts/{accountId}/daily-zhuyu-preference" | "/v1/accounts/{accountId}/today-summary"
        | "/v1/accounts/share" | "/v1/accounts/share/regenerate" | "/v1/accounts/share/v2"
        | "/v1/accounts/share/v2/confirm-view" | "/v1/accounts/share/v2/preview-content"
        | "/v1/accounts/share/v2/confirm-content" | "/v1/accounts/share/v2/regenerate"
        | "/user/share-revocation/verify" | "/user/share-revocation/prepare"
        | "/user/share-revocation/confirm" | "/user/share-revocation/receipt"
        | "/documents/S" | "/documents/P" | "/documents/S/versions/{id}" | "/documents/P/versions/{id}")
}

fn public_catalog_head(method: &Method, route: &str) -> bool {
    method == Method::HEAD && matches!(route, "/v1/inventory/catalog" | "/v1/operator/catalog")
}

fn essential(method: &Method, route: &str) -> bool {
    if matches!(route, "/user/closure" | "/user/closure/code") { return true; }
    if public_catalog_head(method, route) { return true; }
    matches!((method.as_str(), route),
        ("GET", "/version" | "/v1/public/config" | "/user/choices" | "/user/open-api/tokens"
            | "/user/open-api/permissions" | "/user/operator-match/connections" | "/user/integration-tokens"
            | "/user/integration-tokens/scopes" | "/v1/beta/me" | "/v1/beta/status"
            | "/v1/operator/training-run/review-accounts" | "/v1/operator/training-run"
            | "/v1/inventory/catalog" | "/v1/operator/catalog" | "/v1/recruitment/catalog" | "/v1/achievements/catalog")
        | ("POST", "/user/refresh" | "/user/logout" | "/user/password/reset" | "/user/password/reset_request"
            | "/user/notice/start" | "/user/notice/display" | "/user/choices/decisions"
            | "/user/share-revocation/verify" | "/user/share-revocation/prepare"
            | "/user/share-revocation/confirm" | "/user/share-revocation/receipt"
            | "/v1/operator/training-run/batches/{execution_id}/resolve")
        | ("DELETE", "/user/open-api/tokens/{tokenId}" | "/user/operator-match/connections/{id}"
            | "/user/integration-tokens/{tokenId}" | "/v1/accounts/share" | "/v1/accounts/share/v2"
            | "/v1/operator/share" | "/v1/operator/training-run")
        | ("PATCH", "/user/open-api/tokens/{tokenId}/scopes"))
}

fn limit(method: &Method, route: &str) -> Option<(bool, i64, u64)> {
    match (method.as_str(), route) {
        ("POST", "/v1/recruitment/sync/undo/preview" | "/v1/recruitment/sync/undo/commit") => Some((false,30,60)),
        ("GET"|"HEAD","/open-api/operator/catalog")=>Some((false,600,60)),
        ("GET"|"HEAD","/open-api/achievements/catalog" | "/open-api/calendar/broadcast")=>Some((true,60,60)),
        ("GET"|"HEAD","/open-api/achievements/scan-catalog")=>Some((true,5,60)),
        ("POST", "/open-api/recruitment/sync/pair") => Some((false,10,60)),
        ("POST", "/open-api/recruitment/sync/preview" | "/open-api/recruitment/sync/commit") => Some((false,30,60)),
        ("POST", "/open-api/recruitment/sync/preview/page") => Some((false,120,60)),
        ("POST", "/open-api/recruitment/sync/ack") => Some((false,60,60)),
        ("POST", "/open-api/recruitment/commands" | "/open-api/recruitment/import/preview" | "/open-api/recruitment/import/commit" | "/open-api/star/inventory/ops") => Some((false,100,60)),
        ("GET" | "HEAD", "/v1/operator/share/view/{shareCode}" | "/v1/star/share/view/{code}") | ("POST", "/v1/operator/share/view" | "/v1/star/share/view") => Some((true,30,60)),
        ("POST","/v1/admin/operator-growth/context")=>Some((false,20,60)),
        ("POST","/v1/admin/operator-growth/resolve")=>Some((false,40,60)),
        ("POST","/v1/admin/operator-growth/preview")=>Some((false,60,60)),
        ("POST","/v1/admin/operator-growth/export")=>Some((false,3,60)),
        ("GET"|"HEAD","/v1/operator/panel/battle/catalog")=>Some((false,60,60)),
        ("POST","/v1/operator/panel/battle/preview")=>Some((false,120,60)),
        ("POST","/v1/operator/panel/preview" | "/open-api/operator/panel/preview")=>Some((false,60,60)),
        ("POST","/v1/operator/panel/current" | "/open-api/operator/panel/current")=>Some((false,20,60)),
        ("POST","/v1/operator/panel/garrison-options")=>Some((false,10,60)),
        ("POST","/v1/operator/panel-contribution/submissions" | "/v1/operator/panel-contribution/submissions/uploads"
            | "/v1/operator/panel-contribution/submissions/direct" | "/v1/operator/panel-contribution/submissions/{id}/withdraw")=>Some((false,5,60)),
        ("DELETE", "/v1/inventory/records/{recordId}") | ("POST", "/v1/inventory/records/{recordId}/restore")
        | ("PATCH", "/v1/inventory/records/{recordId}/entries")
        | ("PATCH" | "DELETE", "/v1/inventory/records/{recordId}/entries/{entryId}") => Some((false, 100, 60)),
        ("POST", "/hub/ledger/plan") | ("PUT" | "DELETE", "/hub/ledger/plan/{id}") | ("PUT", "/hub/ledger/purchases") => Some((false, 100, 60)),
        ("POST", "/user/login") => Some((true, 240, 60)),
        ("POST", "/user/closure" | "/user/closure/code" | "/user/share-revocation/verify") => Some((false, 16, 120)),
        ("POST", "/user/share-revocation/prepare" | "/user/share-revocation/confirm"
            | "/user/share-revocation/receipt") => Some((false, 30, 10)),
        ("POST", "/user/register" | "/user/sendRegistrationToken" | "/user/password/reset"
            | "/user/password/reset_request") => Some((true, 120, 60)),
        ("POST", "/user/registration/start") => Some((true, 20, 120)),
        ("POST", "/user/registration/display" | "/user/registration/cancel" | "/user/registration/result") => Some((true, 30, 10)),
        ("POST", "/user/notice/start" | "/user/notice/display" | "/user/choices/decisions") => Some((false, 30, 10)),
        ("GET" | "HEAD", "/user/choices") => Some((false, 60, 60)),
        ("GET" | "HEAD", "/user/search") => Some((false, 120, 60)),
        ("GET" | "HEAD", "/v1/beta/me") => Some((false, 600, 60)),
        ("POST", "/v1/beta/join" | "/v1/beta/test-reset") | ("DELETE", "/v1/beta/waitlist") => Some((false, 100, 10)),
        _ => None,
    }
}

fn client_address(req: &Request, proxies: &Regex) -> Option<String> {
    let mut current = req.extensions().get::<ConnectInfo<SocketAddr>>()?.0.ip();
    let trusted = |ip: IpAddr| {
        (proxies.as_str() == "^(?:localhost)$" && (ip == Ipv4Addr::LOCALHOST || ip == Ipv6Addr::LOCALHOST))
            || proxies.is_match(&ip.to_string())
    };
    for header in req.headers().get_all("x-forwarded-for").iter().rev() {
        for part in header.to_str().ok()?.rsplit(',') {
            if !trusted(current) { return Some(current.to_string()); }
            current = part.trim().parse().ok()?;
        }
    }
    Some(current.to_string())
}

async fn consent(app: &Service, route: &str, req: &mut Request) -> Result<(), Error> {
    if !app.policy.catalog.enabled() || essential(req.method(), route) || route.starts_with("/open-api/") {
        return Ok(());
    }
    let Some(p) = req.extensions().get::<Authenticated>() else { return Ok(()); };
    if matches!((req.method().as_str(), route),
        ("GET", "/v1/operator/share/view/{shareCode}" | "/v1/star/share/view/{code}")
        | ("POST", "/v1/operator/share/view" | "/v1/star/share/view"))
    {
        if app.status(p.user_id()).await?.restricted { req.extensions_mut().remove::<Authenticated>(); }
        return Ok(());
    }
    let sharing = subtree(route, "/v1/accounts/share") || route.starts_with("/v1/operator/share");
    app.require_account(p.user_id(), sharing.then_some("sharing")).await
}

#[derive(Debug, PartialEq)]
enum Restricted { Login, Permission(Permission) }

fn restricted(route: &str) -> Option<Restricted> {
    if ["/v1/achievements", "/v1/bonds", "/v1/operator/panel"].iter().any(|r| subtree(route, r))
        || route == "/v1/operator/reserve-workspace"
    { return Some(Restricted::Login); }
    let required = if subtree(route, "/v1/admin/achievement-catalogs") || subtree(route, "/v1/admin/bonds") {
        Permission::Archive
    } else if subtree(route, "/v1/operator/relationships") {
        Permission::Relationship
    } else if subtree(route, "/v1/operator/training-run") {
        Permission::Training
    } else { return None; };
    Some(Restricted::Permission(required))
}

fn requires_beta(method: &Method, route: &str) -> bool {
    if method == Method::OPTIONS || public_catalog_head(method, route) { return false; }
    if method == Method::GET && (matches!(route, "/v1/inventory/catalog" | "/v1/operator/catalog"
        | "/v1/recruitment/catalog" | "/v1/achievements/catalog" | "/v1/redeem-codes")
        || matches!(route.split('/').collect::<Vec<_>>().as_slice(),
            ["", "v1", "operator" | "star", "share", "view", code] if !code.is_empty()))
    { return false; }
    if method == Method::POST && matches!(route, "/v1/operator/share/view" | "/v1/star/share/view") { return false; }
    if (method == Method::GET || method == Method::HEAD) && route == "/v1/inventory/catalog/icons/{id}/{image}" {
        return false;
    }
    (method == Method::POST && route == "/user/open-api/token")
        || (method == Method::PATCH && route.starts_with("/user/open-api/tokens/") && route.ends_with("/scopes"))
        || ["/v1/accounts", "/v1/year-review", "/v1/battle-drafts", "/v1/battle-presets", "/v1/activity-calendar",
            "/v1/redeem-codes", "/v1/recruitment", "/v1/achievements", "/v1/bonds", "/v1/inventory", "/v1/operator",
            "/v1/star-state", "/v1/star-loadout", "/v1/star-loadout-presets", "/v1/star/inventory-sync", "/v1/star/share",
            "/hub/ledger/plan", "/hub/ledger/purchases"].iter().any(|r| subtree(route, r))
}

async fn dispatch(chain: &Security, route: &str, req: Request, next: Next) -> Result<Response, ApiError> {
    let principal = req.extensions().get::<Authenticated>();
    if !business_allowed(route) { return Err(denied(req.uri().path(), principal.is_some())); }
    if matches!(route, "/v1/accounts/share" | "/v1/accounts/share/regenerate" | "/v1/operator/share" | "/v1/operator/share/regenerate")
        && matches!(req.method().as_str(), "PUT" | "PATCH" | "POST" | "DELETE")
        && req.headers().contains_key(header::IF_MATCH)
    {
        return Ok(crate::sharing::failure(yuanhub_application::account::Error(
            409, "share_refresh_required", "请重新打开分享设置")));
    }
    if req.method() != Method::OPTIONS && let Some(rule) = restricted(route) {
        let p = principal.ok_or_else(|| ApiError::Gate(StatusCode::UNAUTHORIZED, "feature_unauthorized", "请先登录".into()))?;
        if let Restricted::Permission(permission) = rule
            && !chain.beta.authorization.has_permission(p.user_id(), permission).await?
        {
            if subtree(route, "/v1/operator/training-run") || subtree(route, "/v1/operator/relationships") {
                return Ok(crate::operator::failure(yuanhub_application::operator::err(
                    403, "feature_forbidden", "没有该功能的访问权限"), true));
            }
            return Err(ApiError::Gate(StatusCode::FORBIDDEN, "feature_forbidden", "没有该功能的访问权限".into()));
        }
    }
    if requires_beta(req.method(), route) {
        let p = principal.ok_or(ApiError::Unauthorized)?;
        if req.method() == Method::GET {
            chain.beta.require_read_access(p.principal()).await?;
        } else {
            chain.beta.require_access(p.user_id()).await?;
        }
    }
    if let Some((by_ip, times, seconds)) = limit(req.method(), route) {
        let token = (!by_ip&&route.starts_with("/open-api/")).then(|| req.headers().get(header::AUTHORIZATION)
            .and_then(|v|v.to_str().ok())?.split_once(' ')).flatten()
            .filter(|(prefix,t)|prefix.eq_ignore_ascii_case("Bearer")&&!t.trim().is_empty())
            .map(|(_,t)|yuanhub_application::account::digest(t.trim()));
        let identity = match (principal.filter(|_| !by_ip), token) {
            (Some(p), _) => format!("user:{}", p.user_id()),
            (None, Some(hash)) => format!("token:{}", &hash[..32]),
            (None, None) => format!("ip:{}", client_address(&req, &chain.proxies).ok_or(ApiError::Internal { share: false })?),
        };
        let star_share = subtree(route, "/v1/star/share/view");
        let public_share = star_share || subtree(route, "/v1/operator/share/view");
        let key = if star_share { format!("access-limit:{identity}:share-view:star") }
            else if public_share { format!("access-limit:{identity}:share-view:operator") }
            else { format!("access-limit:{identity}:{}:{}", req.method(), req.uri().path()) };
        if let Err(e) = chain.service.auth.limit(&key, times, seconds).await {
            if (public_share || route.starts_with("/user/share-revocation/")) && e == Failure::Storage {
                return Ok(crate::FailureClass("storage").mark((
                    StatusCode::SERVICE_UNAVAILABLE,
                    [(header::CONTENT_TYPE, "application/json;charset=UTF-8")],
                    axum::Json(crate::wire::ApiResult::fail(503, Some("服务暂时不可用，请稍后重试".into()))),
                ).into_response()));
            }
            return Err(user::failure(e));
        }
    }
    if (req.method() == Method::PUT && subtree(route, "/v1/admin"))
        || (req.method() == Method::POST && route == "/v1/beta/test-reset")
    {
        chain.service.auth.fresh_user(principal.ok_or(ApiError::Unauthorized)?.principal()).await.map_err(user::failure)?;
    }
    Ok(next.run(req).await)
}

pub(crate) async fn intercept(State(chain): State<Security>, mut req: Request, next: Next) -> Result<Response, ApiError> {
    let matched = req.extensions().get::<MatchedPath>().cloned().ok_or(ApiError::Forbidden)?;
    let route = matched.as_str();
    if req.method() == Method::OPTIONS {
        let mut response = dispatch(&chain, route, req, next).await?;
        if route == "/user/info" { profile_headers(response.headers_mut()); }
        return Ok(response);
    }
    // Spring checks consumes before the public share interceptors acquire a lease or charge quota.
    if req.method() == Method::POST && matches!(route, "/v1/operator/share/view" | "/v1/star/share/view")
        && !crate::strict::json_media(req.headers(), false)
    {
        return Err(ApiError::Internal { share: true });
    }
    if route == "/v1/reports" && req.method()==Method::POST {
        let address = client_address(&req, &chain.proxies);
        req.extensions_mut().insert(crate::report::Address(address));
    }
    let form = route.starts_with("/user/registration/") || route.starts_with("/user/notice/")
        || route.starts_with("/user/choices");
    if form && req.method() == Method::POST && route != "/user/registration/start"
        && !req.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok())
            .is_some_and(|s| s.split(';').next().unwrap_or("").trim().eq_ignore_ascii_case("application/json"))
    { return Err(ApiError::Internal { share: false }); }
    let private = form || subtree(route, "/user/closure") || matches!(route, "/user/register" | "/user/sendRegistrationToken");
    let profiles = matches!(route, "/user/info" | "/user/search"
        | "/v1/accounts/{accountId}/game" | "/v1/accounts/{accountId}/game-check")
        || subtree(route, "/v1/accounts/share") || subtree(route, "/v1/operator/share") || subtree(route, "/v1/star/share") || subtree(route, "/user/share-revocation")
        || subtree(route, "/hub/post");
    // -120 precedes restricted permissions (-110), beta (-100) and the fixed-window counters.
    let checked = if private && req.uri().query().is_some() { Err(Error::Missing) }
        else { consent(&chain.service, route, &mut req).await };
    let add_profile = profiles && checked.is_ok();
    let no_store = checked.is_ok() && (restricted(route).is_some() || requires_beta(req.method(), route)
        || public_catalog_head(req.method(), route));
    let recruitment_head = route == "/v1/recruitment/catalog" && req.method() == Method::HEAD;
    let mut response = match checked {
        Err(e) => ApiError::from(e).into_response(),
        Ok(()) => dispatch(&chain, route, req, next).await.unwrap_or_else(IntoResponse::into_response),
    };
    let headers = response.headers_mut();
    if recruitment_head {
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    }
    if no_store {
        // BetaAccessInterceptor sets no-store before the SSE controller adds its proxy directives.
        let previous = headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        if route == "/v1/accounts/{accountId}/events" && let Some(value) = previous && value != "no-store" {
            headers.append(header::CACHE_CONTROL, value);
        }
    }
    if private {
        if matches!(route, "/user/registration/result" | "/user/choices/decisions" | "/user/register") {
            headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
        } else {
            headers.entry(header::CACHE_CONTROL).or_insert(HeaderValue::from_static("private, no-store"));
        }
        headers.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    }
    if add_profile {
        profile_headers(headers);
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closure_only_allows_status_cancel_and_anonymous_access() {
        for (method, path) in [(Method::GET, "/user/closure"), (Method::DELETE, "/user/closure"),
            (Method::POST, "/user/closure"), (Method::POST, "/user/closure/code")] {
            assert!(business_allowed(path) && essential(&method, path) && !requires_beta(&method, path));
            assert_eq!(policy(&method, path, false), Access::Required);
            assert_eq!(matches!(cooling_access(&Access::Required, &method, path), Ok(true)), method != Method::POST);
        }
        for path in ["/user/refresh", "/user/logout", "/user/password/reset", "/user/password/reset_request"] {
            assert!(matches!(cooling_access(&policy(&Method::POST,path,false), &Method::POST, path), Ok(false)));
        }
        for path in ["/user/search", "/v1/notifications/events", "/v1/accounts", "/user/future"] {
            assert!(matches!(cooling_access(&policy(&Method::GET,path,false), &Method::GET, path),
                Err(ApiError::Gate(StatusCode::FORBIDDEN, "account_closing", _))));
        }
    }

    #[test]
    fn recruitment_gates() {
        let catalog = "/v1/recruitment/catalog";
        assert!(business_allowed(catalog));
        assert_eq!(policy(&Method::GET, catalog, false), Access::Public);
        assert!(essential(&Method::GET, catalog));
        assert!(!requires_beta(&Method::GET, catalog));
        for (method, path) in [
            (Method::GET, "/v1/recruitment/archive"), (Method::POST, "/v1/recruitment/commands"),
            (Method::GET, "/v1/recruitment/events"), (Method::GET, "/v1/recruitment/batches"),
            (Method::POST, "/v1/recruitment/import/preview"), (Method::POST, "/v1/recruitment/import/commit"),
            (Method::GET, "/v1/recruitment/sync/batches"),
            (Method::POST, "/v1/recruitment/sync/undo/preview"), (Method::POST, "/v1/recruitment/sync/undo/commit"),
            (Method::GET, "/v1/recruitment/export"), (Method::GET, "/v1/recruitment/access/me"),
        ] {
            assert_eq!(policy(&method, path, false), Access::Required);
            assert!(business_allowed(path));
            assert!(!essential(&method, path));
            assert!(requires_beta(&method, path));
        }
        for path in ["/v1/recruitment/sync/undo/preview", "/v1/recruitment/sync/undo/commit"] {
            assert_eq!(limit(&Method::POST, path), Some((false, 30, 60)));
        }
        assert!(business_allowed("/open-api/recruitment/sync/commit"));
        assert!(business_allowed("/open-api/recruitment/commands"));
    }

    #[test]
    fn notification_templates_require_login_and_consent_without_beta() {
        for (method, route) in [
            (Method::GET, "/v1/notifications"), (Method::GET, "/v1/notifications/events"),
            (Method::GET, "/v1/notifications/unread-count"), (Method::PATCH, "/v1/notifications/{id}/read"),
            (Method::PATCH, "/v1/notifications/read-all"),
        ] {
            assert!(business_allowed(route));
            assert_eq!(policy(&method, route, true), Access::Required);
            assert!(!skip_jwt(&method, route));
            assert!(!essential(&method, route));
            assert!(!requires_beta(&method, route));
        }
        assert!(!business_allowed("/v1/notifications/other"));
    }

    #[test]
    fn gates_use_exact_templates_and_do_not_publish_private_routes() {
        assert_eq!(restricted("/v1/operator/relationships/{id}"), Some(Restricted::Permission(Permission::Relationship)));
        assert_eq!(restricted("/v1/admin/bonds"), Some(Restricted::Permission(Permission::Archive)));
        assert_eq!(restricted("/v1/achievements/catalog"), Some(Restricted::Login));
        assert_eq!(restricted("/v1/operator/panel-extra"), None);
        assert!(!requires_beta(&Method::GET, "/v1/operator/share/view/{code}"));
        assert!(requires_beta(&Method::HEAD, "/v1/operator/share/view/{code}"));
        assert!(requires_beta(&Method::GET, "/v1/operator/share/view/{code}/more"));
        assert!(requires_beta(&Method::PATCH, "/user/open-api/tokens/{id}/scopes"));
        assert!(!requires_beta(&Method::GET, "/v1/admin/beta"));
        assert!(!requires_beta(&Method::OPTIONS, "/v1/accounts"));
        assert!(!business_allowed("/v1/admin/bonds"));
        assert!(business_allowed("/v1/admin/beta/capacity"));
        assert_eq!(policy(&Method::GET, "/v1/beta/status", false), Access::Public);
        assert_eq!(policy(&Method::POST, "/v1/beta/join", false), Access::Required);
        assert_eq!(limit(&Method::GET, "/v1/beta/me"), Some((false, 600, 60)));
    }

    #[test]
    fn reward_diagnostics_are_private_and_registered() {
        assert!(business_allowed("/open-api/maayuan-diagnostics/events"));
        for (method, path) in [(Method::POST, crate::diagnostics::REWARD_ROUTE), (Method::GET, "/v1/admin/maayuan-diagnostics/events")] {
            assert!(business_allowed(path));
            assert_eq!(policy(&method, path, false), Access::Required);
            assert!(!essential(&method, path));
        }
        assert!(requires_beta(&Method::POST, crate::diagnostics::REWARD_ROUTE));
    }

    #[test]
    fn protected_by_default_and_anonymous_is_distinct() {
        assert_eq!(policy(&Method::GET, "/version/clients", false), Access::Required);
        assert_eq!(policy(&Method::GET, "/ready", false), Access::Required);
        assert_eq!(policy(&Method::GET, "/ready", true), Access::Public);
        assert_eq!(policy(&Method::GET, "/v1/public/config", false), Access::Public);
        assert_eq!(policy(&Method::POST, "/v1/public/config", false), Access::Required);
        assert_eq!(policy(&Method::POST, "/user/login", false), Access::Anonymous);
        assert_eq!(policy(&Method::POST, "/user/logout", false), Access::Public);
        assert_eq!(policy(&Method::GET, "/v1/help/pages/a/b", false), Access::Required);
        assert!(!essential(&Method::GET, "/version/clients"));
        assert!(business_allowed("/version/clients"));
        assert!(essential(&Method::POST, "/user/refresh"));
        assert!(essential(&Method::POST, "/user/choices/decisions"));
        assert!(!essential(&Method::POST, "/user/update/password"));
        assert!(business_allowed("/v1/accounts"));
        assert!(!business_allowed("/v1/accounts/other"));
        assert!(business_allowed("/user/open-api/tokens"));
        assert!(!business_allowed("/user/open-api/tokens/{tokenId}/unknown"));
        assert_eq!(limit(&Method::POST, "/user/registration/start"), Some((true, 20, 120)));
        assert_eq!(limit(&Method::GET, "/user/choices"), Some((false, 60, 60)));
        assert_eq!(limit(&Method::GET, "/open-api/achievements/scan-catalog"), Some((true, 5, 60)));
    }
}
