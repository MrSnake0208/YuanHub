use crate::{error::ApiError, wire::ApiResult};
use axum::{
    Json, Router,
    extract::{FromRequestParts, State},
    http::{HeaderMap, header, request::Parts},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Serialize;
use std::sync::Arc;
use yuanhub_application::{
    features::ReleaseConfig,
    system::{Info, ShareState, System},
};

type App = Arc<System>;

pub fn routes(local: bool) -> Router<App> {
    let mut routes = Router::new()
        .route("/", get(root))
        .route("/v1/public/config", get(public_config))
        .route("/version", get(version))
        .route("/version/clients", get(clients));
    if local {
        routes = routes.route("/ready", get(ready));
    }
    routes
}

/// Insert only after server-side session verification. Never bind this from headers.
#[derive(Clone)]
pub struct Authenticated {
    pub user_id: String,
}

impl<S: Send + Sync> FromRequestParts<S> for Authenticated {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts.extensions.get::<Self>().cloned().ok_or(ApiError::Unauthorized)
    }
}

fn authorized(app: &System, headers: &HeaderMap) -> bool {
    app.release_token.accepts(headers.get("x-release-metadata").map(|h| h.as_bytes()))
}

#[utoipa::path(get, path = "/", responses((status = 200, body = ApiResult<crate::wire::KotlinUnit>)))]
async fn root() -> Json<ApiResult<()>> {
    Json(ApiResult::ok(Some("Share Server is Running"), None))
}

#[utoipa::path(get, path = "/ready", responses((status = 200, description = "local & !prod")))]
async fn ready() -> Json<ApiResult<()>> {
    Json(ApiResult::ok(Some("Share Server is Ready"), None))
}

#[utoipa::path(get, path = "/v1/public/config", responses((status = 200, description = "公开功能配置")))]
async fn public_config(State(app): State<App>) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Json(ApiResult::success(&app.features.public))).into_response()
}

#[derive(Serialize)]
struct SystemInfo<'a> {
    title: &'a str,
    description: &'a str,
    version: &'a str,
    product_version: &'a str,
    backend_version: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    feature_config: Option<&'a ReleaseConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    share_state: Option<ShareState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    documents_sha256: Option<&'a str>,
}

impl<'a> From<&'a Info> for SystemInfo<'a> {
    fn from(info: &'a Info) -> Self {
        Self {
            title: &info.title,
            description: &info.description,
            version: &info.version,
            product_version: &info.product_version,
            backend_version: &info.version,
            feature_config: None,
            share_state: None,
            documents_sha256: None,
        }
    }
}

#[utoipa::path(get, path = "/version", responses((status = 200, description = "版本信息")))]
async fn version(State(app): State<App>, headers: HeaderMap) -> Response {
    let mut info = SystemInfo::from(&app.info);
    if authorized(&app, &headers) {
        info.feature_config = Some(&app.features.release);
        info.share_state = app.snapshots.snapshot().await;
        info.documents_sha256 = app.documents_sha256.as_deref();
    }
    ([(header::CACHE_CONTROL, "private, no-store")], Json(ApiResult::success(info))).into_response()
}

#[utoipa::path(get, path = "/version/clients", responses(
    (status = 200, description = "最近七日统计或省略 data"),
    (status = 401, description = "需要登录")
))]
async fn clients(_: Authenticated, State(app): State<App>, headers: HeaderMap) -> Response {
    let data = if authorized(&app, &headers) {
        Some(app.clients.recent(chrono::Utc::now()).await)
    } else {
        None
    };
    ([(header::CACHE_CONTROL, "private, no-store")], Json(ApiResult::ok(None, data))).into_response()
}

#[derive(utoipa::OpenApi)]
#[openapi(paths(root, ready, version, clients, public_config))]
pub struct SystemApi;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_version_has_empty_product_version_without_private_fields() {
        let info = Info {
            title: "Share Backend API".into(), description: "Share Backend API".into(),
            version: "v0.1.0".into(), product_version: String::new(),
        };
        let response = ApiResult::success(SystemInfo::from(&info));
        assert_eq!(serde_json::to_string(&response).unwrap(),
            r#"{"status_code":200,"data":{"title":"Share Backend API","description":"Share Backend API","version":"v0.1.0","product_version":"","backend_version":"v0.1.0"}}"#);
    }
}
