use crate::{error::ApiError, wire::ApiResult};
use axum::{
    Json, Router,
    extract::{Path, Request, State},
    routing::get,
};
use std::sync::Arc;
use yuanhub_application::demo::*;
type App = Arc<dyn Store>;
pub fn routes<S: Clone + Send + Sync + 'static>(app: Option<App>) -> Router<S> {
    let Some(app) = app else { return Router::new() };
    Router::new()
        .route("/demo", get(list).post(create))
        .route("/demo/{id}", get(one))
        .with_state(app)
}
fn failed(_: Storage) -> ApiError {
    ApiError::Internal { share: false }
}
type Reply<T> = Result<Json<ApiResult<T>>, ApiError>;
async fn list(State(store): State<App>) -> Reply<Vec<Demo>> {
    Ok(Json(ApiResult::success(
        store.list().await.map_err(failed)?,
    )))
}
async fn one(State(store): State<App>, Path(id): Path<String>) -> Reply<Demo> {
    let row = store
        .get(&id)
        .await
        .map_err(failed)?
        .ok_or_else(|| ApiError::Business(404, Some(format!("资源不存在: {id}"))))?;
    Ok(Json(ApiResult::success(row)))
}
async fn create(State(store): State<App>, req: Request) -> Reply<Demo> {
    let body = crate::strict::object(req).await?;
    let scalar = |v: &serde_json::Value| match v {
        serde_json::Value::String(s) => Ok(s.clone()),
        serde_json::Value::Number(_) | serde_json::Value::Bool(_) => Ok(v.to_string()),
        _ => Err(failed(Storage)),
    };
    let request = Create {
        name: scalar(&body["name"])?,
        description: body
            .get("description")
            .filter(|v| !v.is_null())
            .map(scalar)
            .transpose()?,
    };
    request
        .validate()
        .map_err(|s| ApiError::Validation(s.into()))?;
    Ok(Json(ApiResult::success(
        store.insert(request).await.map_err(failed)?,
    )))
}
