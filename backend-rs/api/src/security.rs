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
        || subtree(path, "/hub/post")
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

pub(crate) async fn filter(State(chain): State<Security>, mut req: Request, next: Next) -> Response {
    req.extensions_mut().remove::<Authenticated>();
    let path = req.uri().path();
    let local = chain.local && (path == "/ready" || subtree(path, "/demo"));
    let token = req.headers().get(&chain.header).and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "));
    let principal = if !local && !skip_jwt(req.method(), path) && let Some(token) = token {
        match chain.service.auth.authenticate(token).await {
            Ok(principal) => Some(Authenticated(principal)),
            Err(Failure::Storage) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
            Err(_) => None,
        }
    } else {
        None
    };
    match (policy(req.method(), path, chain.local), principal) {
        (Access::Required, None) => return denied(path, false).into_response(),
        (Access::Anonymous, Some(_)) => return denied(path, true).into_response(),
        (_, Some(principal)) => { req.extensions_mut().insert(principal); }
        (_, None) => {}
    }
    next.run(req).await
}

// The consent exemption does not grant access through the remaining feature and beta gates.
fn business_allowed(route: &str) -> bool {
    matches!(route, "/" | "/ready" | "/version" | "/version/clients" | "/v1/public/config"
        | "/user/login" | "/user/refresh" | "/user/logout" | "/user/register" | "/user/sendRegistrationToken"
        | "/user/password/reset" | "/user/password/reset_request" | "/user/update/password" | "/user/update/info"
        | "/user/info" | "/user/search" | "/user/choices" | "/user/choices/decisions"
        | "/user/notice/start" | "/user/notice/display" | "/user/registration/start"
        | "/user/registration/display" | "/user/registration/result" | "/user/registration/cancel"
        | "/v1/public/documents" | "/v1/public/documents/{kind}/versions/{id}"
        | "/documents/S" | "/documents/P" | "/documents/S/versions/{id}" | "/documents/P/versions/{id}")
}

fn essential(method: &Method, route: &str) -> bool {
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
        ("POST", "/user/login") => Some((true, 240, 60)),
        ("POST", "/user/register" | "/user/sendRegistrationToken" | "/user/password/reset"
            | "/user/password/reset_request") => Some((true, 120, 60)),
        ("POST", "/user/registration/start") => Some((true, 20, 120)),
        ("POST", "/user/registration/display" | "/user/registration/cancel" | "/user/registration/result") => Some((true, 30, 10)),
        ("POST", "/user/notice/start" | "/user/notice/display" | "/user/choices/decisions") => Some((false, 30, 10)),
        ("GET" | "HEAD", "/user/choices") => Some((false, 60, 60)),
        ("GET" | "HEAD", "/user/search") => Some((false, 120, 60)),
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

async fn dispatch(chain: &Security, route: &str, req: Request, next: Next) -> Result<Response, ApiError> {
    let principal = req.extensions().get::<Authenticated>();
    if !business_allowed(route) { return Err(denied(req.uri().path(), principal.is_some())); }
    if let Some((by_ip, times, seconds)) = limit(req.method(), route) {
        let identity = match principal.filter(|_| !by_ip) {
            Some(p) => format!("user:{}", p.user_id()),
            None => format!("ip:{}", client_address(&req, &chain.proxies).ok_or(ApiError::Internal { share: false })?),
        };
        let key = format!("access-limit:{identity}:{}:{}", req.method(), req.uri().path());
        chain.service.auth.limit(&key, times, seconds).await.map_err(user::failure)?;
    }
    Ok(next.run(req).await)
}

pub(crate) async fn intercept(State(chain): State<Security>, mut req: Request, next: Next) -> Result<Response, ApiError> {
    let matched = req.extensions().get::<MatchedPath>().cloned().ok_or(ApiError::Forbidden)?;
    let route = matched.as_str();
    if req.method() == Method::OPTIONS { return dispatch(&chain, route, req, next).await; }
    let form = route.starts_with("/user/registration/") || route.starts_with("/user/notice/")
        || route.starts_with("/user/choices");
    if form && req.method() == Method::POST && route != "/user/registration/start"
        && !req.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok())
            .is_some_and(|s| s.split(';').next().unwrap_or("").trim().eq_ignore_ascii_case("application/json"))
    { return Err(ApiError::Internal { share: false }); }
    let private = form || matches!(route, "/user/register" | "/user/sendRegistrationToken");
    let profiles = matches!(route, "/user/info" | "/user/search");
    // -120 runs before -110 (profile headers), -100 and the fixed-window counters.
    let checked = if private && req.uri().query().is_some() { Err(Error::Missing) }
        else { consent(&chain.service, route, &mut req).await };
    let profile_headers = profiles && checked.is_ok();
    let mut response = match checked {
        Err(e) => ApiError::from(e).into_response(),
        Ok(()) => dispatch(&chain, route, req, next).await.unwrap_or_else(IntoResponse::into_response),
    };
    let headers = response.headers_mut();
    if private || profile_headers {
        headers.entry(header::CACHE_CONTROL).or_insert(HeaderValue::from_static("private, no-store"));
        headers.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    }
    if profile_headers {
        headers.insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow, noarchive, nosnippet"));
        headers.append(header::VARY, HeaderValue::from_static("Authorization"));
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(!business_allowed("/v1/accounts"));
        assert!(!business_allowed("/user/open-api/tokens"));
        assert_eq!(limit(&Method::POST, "/user/registration/start"), Some((true, 20, 120)));
        assert_eq!(limit(&Method::GET, "/user/choices"), Some((false, 60, 60)));
    }
}
