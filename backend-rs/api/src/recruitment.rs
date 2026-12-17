use crate::{catalogs::public_response, security::Authenticated, strict, wire::ApiResult};
use axum::{
    Json, Router,
    extract::{Path, Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};
use yuanhub_application::{
    admin::Authorization,
    recruitment::{self as rec, Op, Op::*, Store},
};
type App = (Arc<dyn Store>, Arc<Authorization>);
pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    macro_rules! route {
        ($method:ident,$op:ident) => {
            $method(
                |State(app): State<App>,
                 Path(path): Path<HashMap<String, String>>,
                 p: Option<Authenticated>,
                 req: Request| async move { handle(app, $op, path, p, req).await },
            )
        };
    }
    Router::new()
        .route("/v1/recruitment/catalog", route!(get, Public))
        .route("/v1/recruitment/export", route!(get, Export))
        .route("/v1/recruitment/archive", route!(get, Archive))
        .route("/v1/recruitment/events", route!(get, Events))
        .route("/v1/recruitment/batches", route!(get, Batches))
        .route("/v1/recruitment/commands", route!(post, Command))
        .route("/v1/recruitment/access/me", route!(get, Me))
        .route(
            "/v1/admin/recruitment-catalog",
            route!(get, List).merge(route!(post, Create)),
        )
        .route("/v1/admin/recruitment-catalog/import", route!(post, Import))
        .route(
            "/v1/admin/recruitment-catalog/{poolId}",
            route!(put, Update),
        )
        .route("/v1/admin/recruitment-access", route!(get, Access))
        .route("/v1/admin/recruitment-access/mode", route!(put, Mode))
        .route("/v1/admin/recruitment-access/users", route!(get, Users))
        .route(
            "/v1/admin/recruitment-access/users/{userId}",
            route!(put, Grant).merge(route!(delete, Revoke)),
        )
        .with_state(app)
}
fn failure(mut e: rec::Error) -> Response {
    if e.0 >= 500 || matches!(rec::s(&e.1["code"]), "conflict" | "duplicate") {
        e = rec::err(
            500,
            "recruitment_internal_error",
            "保存失败，请稍后重试；草稿可以保留",
        )
    }
    (
        StatusCode::from_u16(e.0).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"error":e.1})),
    )
        .into_response()
}
async fn handle(
    (store, auth): App,
    op: Op,
    path: HashMap<String, String>,
    p: Option<Authenticated>,
    req: Request,
) -> Response {
    let tags = req
        .headers()
        .get(header::IF_NONE_MATCH)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let mut query = HashMap::<String, String>::new();
    for (k, v) in url::form_urlencoded::parse(req.uri().query().unwrap_or_default().as_bytes()) {
        query
            .entry(k.into_owned())
            .and_modify(|s| s.push(','))
            .or_default()
            .push_str(&v)
    }
    let body = if matches!(op, Command | Create | Update | Import | Mode) {
        if !strict::json_media(req.headers(), op == Mode) {
            return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
        }
        let Ok(bytes) = axum::body::to_bytes(req.into_body(), 16 * 1024 * 1024).await else {
            return StatusCode::PAYLOAD_TOO_LARGE.into_response();
        };
        match serde_json::from_slice::<Value>(&bytes) {
            Ok(v) if !v.is_null() => v,
            _ => return failure(rec::binding()),
        }
    } else {
        Value::Null
    };
    let actor = p.map(|p| p.user_id().to_owned()).unwrap_or_default();
    let c = rec::Request {
        op,
        actor,
        id: path.into_values().next().unwrap_or_default(),
        query,
        body,
    };
    match rec::execute(store.as_ref(), &auth, c).await {
        Ok(data) if op == Public => public_response(ApiResult::success(data), &tags),
        Ok(data) => (
            [(header::CACHE_CONTROL, "no-store")],
            Json(ApiResult::success(data)),
        )
            .into_response(),
        Err(e) => failure(e),
    }
}
