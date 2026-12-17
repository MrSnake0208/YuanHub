//! HTTP contracts shared by the route modules.
pub mod wire;
pub mod error;
pub mod limits;
pub mod system;

use axum::{
    Router,
    extract::{MatchedPath, Request, State},
    http::{Method, Uri},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use error::ApiError;
use limits::Limits;
use regex::{RegexSet, escape};
use std::{sync::Arc, time::{Duration, Instant}};
use tower::ServiceBuilder;
use tower_http::{
    catch_panic::CatchPanicLayer,
    compression::{CompressionLayer, predicate::{DefaultPredicate, Predicate, SizeAbove}},
    cors::{AllowHeaders, AllowOrigin, CorsLayer},
};
use yuanhub_application::system::System;

pub struct HttpOptions {
    pub local_ready: bool,
    pub compression: bool,
    pub origins: String,
    pub limits: Limits,
}

fn cors(origins: &str) -> Result<CorsLayer, regex::Error> {
    let patterns = RegexSet::new(origins.split(',').map(str::trim).filter(|s| !s.is_empty())
        .map(|s| format!("^{}$", escape(s.trim_end_matches('/')).replace(r"\*", ".*"))))?;
    Ok(CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(move |origin, _| {
            origin.to_str().is_ok_and(|s| patterns.is_empty() || patterns.is_match(s.trim_end_matches('/')))
        }))
        .allow_credentials(true)
        .allow_headers(AllowHeaders::mirror_request())
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE, Method::PATCH, Method::OPTIONS])
        .max_age(Duration::from_secs(7200)))
}

pub fn router(app: Arc<System>, options: HttpOptions) -> Result<Router, regex::Error> {
    let limits = options.limits;
    let routes = system::routes(options.local_ready)
        .method_not_allowed_fallback(|method: Method| async move {
            ApiError::WrongMethod(format!("Request method '{method}' is not supported"))
        })
        .route_layer(middleware::from_fn_with_state(app.clone(), count_version))
        .fallback(|_: system::Authenticated, uri: Uri| async move {
            ApiError::MissingResource(uri.path().trim_start_matches('/').into())
        })
        .with_state(app)
        .layer(middleware::from_fn_with_state(limits, limits::enforce))
        .layer(middleware::from_fn(require_session))
        .layer(CatchPanicLayer::custom(|_| ApiError::Internal { share: false }.into_response()));
    // Router::layer erases CompressionBody before the optional branch rejoins.
    let routes = if options.compression {
        routes.layer(CompressionLayer::new()
            .compress_when(DefaultPredicate::new().and(SizeAbove::new(2048))))
    } else {
        routes
    };
    Ok(routes.layer(ServiceBuilder::new()
        .layer(middleware::from_fn(log_request))
        .layer(cors(&options.origins)?)))
}

async fn require_session(req: Request, next: Next) -> Response {
    // Spring Security rejects protected requests before MVC interceptors run.
    let public = match req.extensions().get::<MatchedPath>().map(|p| p.as_str()) {
        Some("/" | "/version" | "/ready") => true,
        Some("/v1/public/config") => req.method() == Method::GET,
        _ => false,
    };
    if !public && req.extensions().get::<system::Authenticated>().is_none() {
        return ApiError::Unauthorized.into_response();
    }
    next.run(req).await
}

async fn count_version(State(app): State<Arc<System>>, req: Request, next: Next) -> Response {
    if let Some(version) = req.headers().get("x-yuanhub-client").and_then(|h| h.to_str().ok()) {
        app.clients.record(version);
    }
    next.run(req).await
}

async fn log_request(req: Request, next: Next) -> Response {
    let start = Instant::now();
    let method = req.method().clone();
    let route = req.extensions().get::<MatchedPath>().cloned();
    let response = next.run(req).await;
    tracing::info!(
        %method, route = route.as_ref().map_or("<unmatched>", |p| p.as_str()),
        status = response.status().as_u16(), elapsed_ms = start.elapsed().as_millis() as u64,
    );
    response
}
