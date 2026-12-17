use crate::{error::ApiError, security::Authenticated, strict, wire::ApiResult};
use axum::{
    Json, Router,
    extract::{Request, State},
    http::{Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde_json::json;
use std::sync::Arc;
use yuanhub_application::{
    account::Service,
    stronghold::{Error, Store, record},
};
type App = (Arc<dyn Store>, Arc<Service>);
pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    Router::new()
        .route("/v1/stronghold", get(handle).put(handle))
        .with_state(app)
}
fn error(status: StatusCode, code: &str, message: &str, path: Option<&str>) -> Response {
    let body = Json(json!({"error": {
        "code": code, "message": message, "record_id": null, "entry_id": null,
        "operator_id": null, "field_path": path
    }}));
    (status, [(header::CACHE_CONTROL, "no-store")], body).into_response()
}
async fn handle(
    State((store, events)): State<App>,
    p: Authenticated,
    req: Request,
) -> std::result::Result<Response, ApiError> {
    let id = strict::parameter(&req, "account_id")?;
    let body = if req.method() == Method::PUT {
        if !strict::json_media(req.headers(), true) {
            return Err(ApiError::Internal { share: false });
        }
        match strict::object(req).await {
            Ok(v) => Some(v),
            Err(ApiError::UploadTooLarge) => return Err(ApiError::UploadTooLarge),
            Err(_) => {
                return Ok(error(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "schema_validation_failed",
                    "Invalid request",
                    None,
                ));
            }
        }
    } else {
        None
    };
    Ok(
        match record(store.as_ref(), &events, p.user_id(), &id, body).await {
            Ok(v) => Json(ApiResult::success(v)).into_response(),
            Err(Error::Missing) => error(
                StatusCode::NOT_FOUND,
                "account_not_found",
                "账号不存在",
                None,
            ),
            Err(Error::Invalid(path)) => error(
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_stronghold_record",
                &format!("据点记录无效：{path}"),
                Some(&path),
            ),
            Err(Error::Conflict) => error(
                StatusCode::CONFLICT,
                "stronghold_revision_conflict",
                "据点记录已更新，请重新读取",
                None,
            ),
            Err(Error::Storage) => return Err(ApiError::Internal { share: false }),
        },
    )
}
