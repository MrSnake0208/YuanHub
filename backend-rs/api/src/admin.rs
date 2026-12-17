use crate::{error::ApiError, security::Authenticated, user::{Body, number, parse}, wire::ApiResult};
use axum::{Json, Router, extract::{Path, RawQuery, State}, routing::{get, put}};
use serde::Deserialize;
use std::sync::Arc;
use yuanhub_application::admin::{Access, Authorization, Error, Page, RoleUser};

type App = Arc<Authorization>;
type Reply<T> = Result<Json<ApiResult<T>>, ApiError>;

pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    Router::new()
        .route("/v1/admin/access/me", get(access))
        .route("/v1/admin/roles/users", get(users))
        .route("/v1/admin/roles/users/{userId}", put(replace))
        .route("/v1/admin/audit-logs", get(logs))
        .with_state(app)
}

impl From<Error> for ApiError {
    fn from(error: Error) -> Self {
        match error {
            Error::Business(code, message) => Self::Business(code, Some(message)),
            Error::Storage => Self::Internal { share: false },
        }
    }
}

async fn access(State(app): State<App>, p: Authenticated) -> Reply<Access> {
    Ok(Json(ApiResult::success(app.access(p.user_id()).await?)))
}

async fn users(State(app): State<App>, p: Authenticated) -> Reply<Vec<RoleUser>> {
    Ok(Json(ApiResult::success(app.users(p.user_id()).await?)))
}

#[derive(Deserialize)]
struct Update {
    #[serde(default)]
    roles: Vec<String>,
}

pub(crate) fn bind<T: serde::de::DeserializeOwned>(body: Body) -> Result<T, ApiError> {
    let value = parse(body)?;
    if !value.is_object() { return Err(ApiError::Internal { share: false }); }
    serde_json::from_value(value).map_err(|_| ApiError::Internal { share: false })
}

async fn replace(State(app): State<App>, p: Authenticated, Path(target): Path<String>, body: Body) -> Reply<RoleUser> {
    let update: Update = bind(body)?;
    Ok(Json(ApiResult::success(app.replace(p.user_id(), &target, &update.roles).await?)))
}

async fn logs(State(app): State<App>, p: Authenticated, query: RawQuery) -> Reply<Page> {
    let page = number(&query, "page", 1)?;
    let size = number(&query, "size", 20)?;
    Ok(Json(ApiResult::success(app.logs(p.user_id(), page, size).await?)))
}
