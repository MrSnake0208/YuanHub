use crate::{error::ApiError, user};
use axum::{
    extract::{ConnectInfo, FromRequestParts, MatchedPath, OptionalFromRequestParts, Request, State},
    http::{HeaderName, Method, StatusCode, request::Parts},
    middleware::Next,
    response::{IntoResponse, Response},
};
use regex::Regex;
use std::{convert::Infallible, net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr}, sync::Arc};
use yuanhub_application::auth::{Auth, Failure, Principal};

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
    pub auth: Arc<Auth>,
    pub header: HeaderName,
    pub local: bool,
    pub consent: bool,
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
        match chain.auth.authenticate(token).await {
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

// Only reviewed handlers may bypass the as-yet unimplemented MVC checks.
// Keep consent (-120), restricted features (-110) and beta (-100) before rate limits.
fn business_allowed(method: &Method, route: &str, consent: bool, authenticated: bool) -> bool {
    let essential = (method == Method::GET && matches!(route, "/version" | "/v1/public/config"))
        || (method == Method::POST && matches!(route, "/user/refresh" | "/user/logout"));
    if consent && authenticated && !essential && method != Method::OPTIONS {
        return false;
    }
    matches!(route, "/" | "/ready" | "/version" | "/version/clients" | "/v1/public/config"
        | "/user/login" | "/user/refresh" | "/user/logout")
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

pub(crate) async fn intercept(State(chain): State<Security>, req: Request, next: Next) -> Result<Response, ApiError> {
    let route = req.extensions().get::<MatchedPath>().ok_or(ApiError::Forbidden)?.as_str();
    let authenticated = req.extensions().get::<Authenticated>().is_some();
    if !business_allowed(req.method(), route, chain.consent, authenticated) {
        return Err(denied(req.uri().path(), authenticated));
    }
    if req.method() == Method::POST && route == "/user/login" {
        let address = client_address(&req, &chain.proxies).ok_or(ApiError::Internal { share: false })?;
        chain.auth.check_ip(&address).await.map_err(user::failure)?;
    }
    Ok(next.run(req).await)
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
        assert!(!business_allowed(&Method::GET, "/version/clients", true, true));
        assert!(business_allowed(&Method::GET, "/version/clients", false, true));
        assert!(business_allowed(&Method::POST, "/user/refresh", true, true));
        assert!(!business_allowed(&Method::GET, "/v1/accounts", false, true));
    }
}
