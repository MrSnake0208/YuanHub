//! HTTP contracts shared by the route modules.
pub mod wire;
pub mod error;
pub mod limits;
pub mod security;
pub mod system;
mod user;
mod consent;
mod admin;
mod beta;
mod notification;
mod account;
mod sharing;
mod strict;
mod preferences;
mod catalogs;
mod inventory;
mod star;
mod recruitment;
mod operator;
mod changelog;
mod post;
mod help;
mod media;
mod report;
mod integration;
mod openapi;
mod diagnostics;

use axum::{
    Router,
    extract::{MatchedPath, Request, State},
    http::{HeaderName, HeaderValue, Method, StatusCode, Uri, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use error::{ApiError, FailureClass};
use tracing::Instrument;
use limits::Limits;
use regex::{Regex, RegexSet, escape};
use std::{sync::Arc, time::Instant};
use tower_http::{
    catch_panic::CatchPanicLayer,
    compression::{CompressionLayer, predicate::{DefaultPredicate, Predicate, SizeAbove}},
};
use yuanhub_application::{consent::Service, system::System};

pub struct HttpOptions {
    pub api_docs: bool,
    pub swagger_ui: bool,
    pub local_ready: bool,
    pub compression: bool,
    pub origins: String,
    pub limits: Limits,
    pub jwt_header: HeaderName,
    pub internal_proxies: String,
}

pub struct Content {
    pub closure: Arc<dyn yuanhub_application::user::Closure>,
    pub openapi: Arc<dyn yuanhub_application::openapi::Store>,
    pub operator: Arc<dyn yuanhub_application::operator::Store>,
    pub star: Arc<dyn yuanhub_application::star::Store>,
    pub recruitment: Arc<dyn yuanhub_application::recruitment::Store>,
    pub inventory: Arc<dyn yuanhub_application::inventory::Store>,
    pub demo: Option<Arc<dyn yuanhub_application::demo::Store>>,
    pub stronghold: Arc<dyn yuanhub_application::stronghold::Store>,
    pub battle_panel_enabled: bool,
    pub battle: Arc<dyn yuanhub_application::battle::Store>,
    pub yearreview: Arc<dyn yuanhub_application::yearreview::Store>,
    pub statistics: Arc<dyn yuanhub_application::yearreview::Statistics>,
    pub catalogs: Arc<dyn yuanhub_application::catalogs::Store>,
    pub diagnostics: Arc<yuanhub_application::diagnostics::Service>,
    pub reports: Arc<dyn yuanhub_application::report::Store>,
    pub help: Arc<yuanhub_application::help::Service>,
    pub media: Arc<yuanhub_application::media::Service>,
    pub preferences: Arc<dyn yuanhub_application::preferences::Store>,
    pub posts: Arc<yuanhub_application::post::Service>,
    pub changelog: Arc<yuanhub_application::changelog::Service>,
}

pub fn router(app: Arc<System>, service: Arc<Service>, beta: Arc<yuanhub_application::beta::Service>,
    notifications: Arc<yuanhub_application::notification::Service>,
    accounts: Arc<yuanhub_application::account::Service>, content: Content, options: HttpOptions) -> Result<Router, &'static str> {
    let documentation = system::documentation(&app.info, &options);
    let chain = security::Security {
        service: service.clone(),
        beta: beta.clone(),
        header: options.jwt_header,
        local: options.local_ready,
        proxies: Regex::new(&format!("^(?:{})$", options.internal_proxies)).map_err(|_| "invalid HTTP configuration")?,
    };
    let origins = RegexSet::new(options.origins.split(',').map(str::trim).filter(|s| !s.is_empty())
        .map(|s| format!("^{}$", escape(s.trim_end_matches('/')).replace(r"\*", ".*")))).map_err(|_| "invalid HTTP configuration")?;
    let routes = system::routes(options.local_ready)
        .merge(demo::routes(content.demo.filter(|_| options.local_ready)))
        .merge(stronghold::routes((content.stronghold, accounts.clone())))
        .merge(battle::routes(content.battle, content.battle_panel_enabled))
        .merge(yearreview::routes((content.yearreview, content.statistics, beta.authorization.clone())))
        .merge(user::routes(service.clone()))
        .merge(user::closure_routes(content.closure))
        .merge(operator::training::routes((content.operator.clone(), service.clone(), app.clone())))
        .merge(consent::routes(service))
        .merge(operator::routes((content.operator.clone(), beta.authorization.clone())))
        .merge(star::routes((content.star, accounts.clone())))
        .merge(openapi::routes(openapi::App {store:content.openapi,recruitment:content.recruitment.clone(),inventory:content.inventory.clone(),operators:content.operator,accounts:accounts.clone()}))
        .merge(recruitment::routes((content.recruitment, beta.authorization.clone())))
        .merge(inventory::routes((content.inventory, beta.authorization.clone())))
        .merge(catalogs::routes(content.catalogs, beta.authorization.clone()))
        .merge(admin::routes(beta.authorization.clone()))
        .merge(beta::routes(beta))
        .merge(notification::routes(notifications))
        .merge(account::routes(accounts))
        .merge(preferences::routes(content.preferences))
        .merge(post::routes(content.posts))
        .merge(changelog::routes(content.changelog))
        .merge(help::routes(content.help))
        .merge(report::routes(content.reports))
        .merge(integration::routes(content.diagnostics.integration.clone()))
        .merge(diagnostics::routes(content.diagnostics.clone()))
        .merge(media::upload_route(content.media.clone()))
        .method_not_allowed_fallback(wrong_method)
        .route_layer(middleware::from_fn_with_state(app.clone(), count_version))
        .route_layer(middleware::from_fn_with_state(chain.clone(), security::intercept))
        // Direct Spring error dispatch has no servlet error attributes.
        .route("/error", axum::routing::get(|| async {
            (StatusCode::INTERNAL_SERVER_ERROR, axum::Json(serde_json::json!({
                "timestamp": error_timestamp(), "status": 999, "error": "None"
            })))
        }).options(|| async { StatusCode::OK }))
        .merge(documentation.merge(media::static_routes(content.media))
            .method_not_allowed_fallback(|method: Method| async move {
                if method == Method::OPTIONS { StatusCode::OK } else { StatusCode::METHOD_NOT_ALLOWED }
            }))
        .fallback(|uri: Uri| async move {
            let path = uri.path().trim_matches('/');
            let resource = match path {
                "avatar" | "media" | "portraits" | "xinzhi" => "",
                _ => path,
            };
            ApiError::MissingResource(resource.into())
        })
        .with_state(app)
        .layer(middleware::from_fn_with_state(options.limits, limits::enforce))
        .layer(middleware::from_fn_with_state(chain, security::filter))
        // Diagnostic intake authenticates and charges quota before reading the bounded body.
        .merge(diagnostics::intake(content.diagnostics))
        .layer(CatchPanicLayer::custom(|_| ApiError::Internal { share: false }.into_response()));
    let routes = if options.compression {
        routes.layer(CompressionLayer::new()
            .compress_when(DefaultPredicate::new().and(SizeAbove::new(2048)).and(
                |_: StatusCode, _: axum::http::Version, headers: &axum::http::HeaderMap, _: &axum::http::Extensions|
                    !headers.get(header::ETAG).is_some_and(|v| v.as_bytes().starts_with(b"\""))
            )))
    } else {
        routes
    };
    let routes = routes.layer(middleware::from_fn_with_state(origins, cors))
        .layer(middleware::from_fn(security_headers))
        .layer(middleware::from_fn(log_request));
    #[cfg(feature = "parity-clock")]
    if std::env::var("PARITY_SUITE").as_deref() == Ok("matrix") {
        // Axum 0.8 exposes registered paths and method slots in Debug, before fallback_service.
        std::fs::write("routes.axum", format!("{routes:?}")).map_err(|_| "cannot write isolated route table")?;
    }
    // MethodRouter inserts Allow after route middleware, even on failed authentication.
    Ok(Router::new().fallback_service(routes)
        .layer(middleware::from_fn_with_state(options.compression, response_headers)))
}

async fn wrong_method(method: Method) -> Response {
    if method == Method::OPTIONS {
        return StatusCode::OK.into_response();
    }
    ApiError::WrongMethod(format!("Request method '{method}' is not supported")).into_response()
}

async fn response_headers(State(compression): State<bool>, req: Request, next: Next) -> Response {
    let options = req.method() == Method::OPTIONS && !req.headers().contains_key(header::ACCESS_CONTROL_REQUEST_METHOD);
    let buffered = req.method() == Method::GET && matches!(req.uri().path(),
        "/v1/operator/catalog" | "/v1/inventory/catalog" | "/v1/recruitment/catalog" | "/v1/level/catalog");
    let mut response = next.run(req).await;
    let buffered = buffered || response.extensions().get::<openapi::SyncDocument>().is_some();
    let status = response.status();
    let headers = response.headers_mut();
    if status != StatusCode::METHOD_NOT_ALLOWED && let Some(allow) = headers.remove(header::ALLOW)
        && options && status.is_success()
    {
        let methods = format!("{},OPTIONS", allow.to_str().unwrap_or_default());
        if let Ok(value) = methods.parse() {
            headers.insert(header::ALLOW, value);
        }
    }
    if compression && !buffered && headers.get(header::CONTENT_TYPE).is_some_and(|ty| ty == "application/json")
        && !headers.contains_key(header::ETAG)
        && !(headers.contains_key(header::CONTENT_DISPOSITION) && headers.contains_key(header::ACCEPT_RANGES))
        && !headers.get_all(header::VARY).iter().any(|v| v.as_bytes().eq_ignore_ascii_case(b"accept-encoding"))
    {
        headers.append(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    }
    response
}

const METHODS: &str = "GET,POST,PUT,DELETE,PATCH,OPTIONS";

async fn cors(State(origins): State<RegexSet>, req: Request, next: Next) -> Response {
    let Some(origin) = req.headers().get(header::ORIGIN).cloned() else { return next.run(req).await };
    let requested = req.headers().get(header::ACCESS_CONTROL_REQUEST_METHOD);
    let preflight = req.method() == Method::OPTIONS && requested.is_some();
    let method = if preflight {
        requested.and_then(|m| m.to_str().ok()).unwrap_or_default()
    } else {
        req.method().as_str()
    };
    let allowed = origin.to_str().is_ok_and(|s| origins.is_empty() || origins.is_match(s.trim_end_matches('/')));
    if !allowed || !METHODS.split(',').any(|m| m == method) {
        return (StatusCode::FORBIDDEN, "Invalid CORS request").into_response();
    }
    let mut response = if preflight {
        let mut response = StatusCode::OK.into_response();
        let headers = response.headers_mut();
        headers.insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static(METHODS));
        headers.insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("7200"));
        if let Some(value) = req.headers().get(header::ACCESS_CONTROL_REQUEST_HEADERS) {
            headers.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, value.clone());
        }
        response
    } else {
        next.run(req).await
    };
    let headers = response.headers_mut();
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    headers.insert(header::ACCESS_CONTROL_ALLOW_CREDENTIALS, HeaderValue::from_static("true"));
    response
}

fn error_timestamp() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

pub async fn security_headers(req: Request, next: Next) -> Response {
    // Spring's firewall rejects these before authentication and security header writers.
    if req.uri().path().contains("//") {
        return (StatusCode::BAD_REQUEST,
            [(header::VARY, "Origin, Access-Control-Request-Method, Access-Control-Request-Headers")],
            axum::Json(serde_json::json!({
                "timestamp": error_timestamp(), "status": 400, "error": "Bad Request", "path": req.uri().path()
            }))).into_response();
    }
    let mut response = next.run(req).await;
    let headers = response.headers_mut();
    headers.append(header::VARY, HeaderValue::from_static("Origin, Access-Control-Request-Method, Access-Control-Request-Headers"));
    headers.insert("x-frame-options", HeaderValue::from_static("DENY"));
    headers.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    headers.insert("x-xss-protection", HeaderValue::from_static("0"));
    if !headers.contains_key(header::CACHE_CONTROL) {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache, no-store, max-age=0, must-revalidate"));
        headers.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
        headers.insert(header::EXPIRES, HeaderValue::from_static("0"));
    }
    response
}

async fn count_version(State(app): State<Arc<System>>, req: Request, next: Next) -> Response {
    if let Some(version) = req.headers().get("x-yuanhub-client").and_then(|h| h.to_str().ok()) {
        app.clients.record(version);
    }
    next.run(req).await
}

async fn log_request(req: Request, next: Next) -> Response {
    let start = Instant::now();
    // Only accept nginx's fixed-width $request_id. Never log arbitrary header or method text.
    let request_id = req.headers().get("x-request-id").and_then(|h| h.to_str().ok())
        .filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .map_or_else(|| uuid::Uuid::new_v4().simple().to_string(), str::to_owned);
    let verb = req.method().clone();
    let method = match verb.as_str() {
        m @ ("GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS" | "TRACE" | "CONNECT") => m,
        _ => "OTHER",
    };
    let path = req.extensions().get::<MatchedPath>().cloned();
    let route = path.as_ref().map_or("<unmatched>", MatchedPath::as_str);
    let response = next.run(req).instrument(tracing::error_span!("request", %request_id, route)).await;
    let status = response.status().as_u16();
    let elapsed_ms = start.elapsed().as_millis() as u64;
    let slow = elapsed_ms >= 1000;
    let failure = response.extensions().get::<FailureClass>().map(|c| c.0).or(match status {
        503 => Some("unavailable"),
        500..=599 => Some("http_5xx"),
        _ => None,
    });
    if let Some(error_class) = failure {
        tracing::error!(%request_id, method, route, status, elapsed_ms, slow, error_class);
    } else if slow {
        tracing::warn!(%request_id, method, route, status, elapsed_ms, slow);
    } else {
        tracing::info!(%request_id, method, route, status, elapsed_ms, slow);
    }
    response
}

mod stronghold;
mod battle;
mod yearreview;
mod demo;
