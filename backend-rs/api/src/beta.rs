use crate::{admin::bind, error::ApiError, security::Authenticated, user::Body, wire::ApiResult};
use axum::{
    Json, Router, extract::State, http::{StatusCode, header}, response::{IntoResponse, Response},
    routing::{delete, get, post, put},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use yuanhub_application::beta::{Change, Error, Mode, Service};

type App = Arc<Service>;
type Reply = Result<Response, ApiError>;

pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    Router::new()
        .route("/v1/beta/status", get(status))
        .route("/v1/beta/me", get(me))
        .route("/v1/beta/join", post(join))
        .route("/v1/beta/waitlist", delete(withdraw))
        .route("/v1/beta/test-reset", post(reset))
        .route("/v1/admin/beta", get(admin))
        .route("/v1/admin/beta/admissions", put(admissions))
        .route("/v1/admin/beta/capacity", put(capacity))
        .route("/v1/admin/beta/mode", put(mode))
        .route("/v1/admin/beta/local-reset", put(local_reset))
        .with_state(app)
}

impl From<Error> for ApiError {
    fn from(e: Error) -> Self {
        match e {
            Error::Business(code, message) => Self::Business(code, Some(message)),
            Error::Refused(status, code, message) =>
                Self::Gate(StatusCode::from_u16(status).unwrap_or(StatusCode::SERVICE_UNAVAILABLE), code, message),
            Error::Temporary | Error::Retry => Self::Gate(StatusCode::SERVICE_UNAVAILABLE, "beta_temporarily_unavailable",
                "状态暂时无法确认，请刷新本人状态后重试；不会因重试重复占用名额。".into()),
        }
    }
}

fn reply(data: impl Serialize) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Json(ApiResult::success(data))).into_response()
}

async fn status(State(app): State<App>) -> Reply { Ok(reply(app.status().await?)) }
async fn me(State(app): State<App>, p: Authenticated) -> Reply { Ok(reply(app.me(p.user_id()).await?)) }
async fn join(State(app): State<App>, p: Authenticated, body: Body) -> Reply {
    Ok(reply(app.join(p.user_id(), bind(body)?).await?))
}
async fn withdraw(State(app): State<App>, p: Authenticated) -> Reply {
    Ok(reply(app.withdraw(p.user_id()).await?))
}
async fn reset(State(app): State<App>, p: Authenticated) -> Reply {
    Ok(reply(app.reset_self(p.user_id()).await?))
}
async fn admin(State(app): State<App>, p: Authenticated) -> Reply { Ok(reply(app.admin(p.user_id()).await?)) }

#[derive(Deserialize)]
struct Admissions { paused: bool, reason: String, expected_config_version: i64 }
#[derive(Deserialize)]
struct Capacity { capacity: i32, reason: String, expected_config_version: i64 }
#[derive(Deserialize)]
struct SetMode { access_mode: Mode, reason: String, expected_config_version: i64 }
#[derive(Deserialize)]
struct Reset { reason: String }

async fn admissions(State(app): State<App>, p: Authenticated, body: Body) -> Reply {
    let r: Admissions = bind(body)?;
    Ok(reply(app.change(p.user_id(), Change::Admissions(r.paused), &r.reason, r.expected_config_version).await?))
}
async fn capacity(State(app): State<App>, p: Authenticated, body: Body) -> Reply {
    let r: Capacity = bind(body)?;
    Ok(reply(app.change(p.user_id(), Change::Capacity(r.capacity), &r.reason, r.expected_config_version).await?))
}
async fn mode(State(app): State<App>, p: Authenticated, body: Body) -> Reply {
    let r: SetMode = bind(body)?;
    Ok(reply(app.change(p.user_id(), Change::Mode(r.access_mode), &r.reason, r.expected_config_version).await?))
}
async fn local_reset(State(app): State<App>, p: Authenticated, body: Body) -> Reply {
    let r: Reset = bind(body)?;
    Ok(reply(app.reset_admin(p.user_id(), &r.reason).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_and_failure_families_differ() {
        let response = reply(Mode::Closed);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(ApiError::from(Error::Temporary).into_response().status(), 503);
        assert_eq!(ApiError::from(Error::Business(403, "权限不足".into())).into_response().status(), 200);
        let r: SetMode = serde_json::from_str(r#"{"access_mode":"OPEN","expected_config_version":9007199254740993,"reason":"开放"}"#).unwrap();
        assert_eq!(r.expected_config_version, 9007199254740993);
        assert_eq!(r.access_mode, Mode::Open);
    }
}
