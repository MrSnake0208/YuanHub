use crate::{error::ApiError, inventory, security::Authenticated, strict, wire::ApiResult};
use axum::{
    Extension, Json, Router,
    extract::{Path, Request, State},
    http::{Method, header},
    response::{IntoResponse, Response},
    routing::{get, put},
};
use std::sync::Arc;
use yuanhub_application::{
    battle::*,
    inventory::{schema, storage},
};

pub fn routes<S: Clone + Send + Sync + 'static>(store: Arc<dyn Store>) -> Router<S> {
    let drafts = Router::new()
        .route("/v1/battle-drafts", get(handle).post(handle))
        .route(
            "/v1/battle-drafts/{id}",
            get(handle).put(handle).delete(handle),
        )
        .layer(Extension(Kind::Draft));
    let presets = Router::new()
        .route("/v1/battle-presets", get(handle).post(handle))
        .route("/v1/battle-presets/{id}", put(handle).delete(handle))
        .layer(Extension(Kind::Preset));
    drafts.merge(presets).with_state(store)
}
async fn handle(
    State(store): State<Arc<dyn Store>>,
    Extension(kind): Extension<Kind>,
    p: Authenticated,
    Path(path): Path<Vec<String>>,
    req: Request,
) -> Result<Response, ApiError> {
    let Ok(account) = strict::parameter(&req, "account_id") else {
        return Ok(inventory::failure(schema(
            "Missing query parameter: account_id",
        )));
    };
    let id = path.into_iter().next();
    let action = match *req.method() {
        Method::GET | Method::HEAD => id.map_or(Action::List, Action::Get),
        Method::DELETE => Action::Delete(id.ok_or(ApiError::Internal { share: false })?),
        Method::POST | Method::PUT => {
            if !strict::json_media(req.headers(), true) {
                return Ok(inventory::failure(storage()));
            }
            let bytes = axum::body::to_bytes(req.into_body(), 2 * 1024 * 1024)
                .await
                .map_err(|_| ApiError::UploadTooLarge)?;
            let body = match inventory::parse(&bytes) {
                Ok(v) => v,
                Err(e) => return Ok(inventory::failure(e)),
            };
            match id {
                Some(id) => Action::Update(id, body),
                None => Action::Create(body),
            }
        }
        _ => return Err(ApiError::Internal { share: false }),
    };
    let scope = Scope {
        user: p.user_id(),
        account: &account,
        kind,
    };
    Ok(match execute(store.as_ref(), scope, action).await {
        Ok(data) => (
            [(header::CACHE_CONTROL, "no-store")],
            Json(ApiResult::success(data)),
        )
            .into_response(),
        Err(e) => inventory::failure(e),
    })
}
