use crate::{error::ApiError, security::Authenticated, wire::ApiResult};
use axum::{
    Json, Router, body::Body, extract::{Path, RawQuery, Request, State},
    http::{StatusCode, header}, middleware::{self, Next}, response::{IntoResponse, Response},
    routing::{get, patch},
};
use futures_util::stream;
use serde::Serialize;
use std::{convert::Infallible, sync::Arc, time::Duration};
use tokio::time::{self, Instant};
use yuanhub_application::notification::{Error, Item, Page, Query, Service};

type App = Arc<Service>;
type Reply<T> = Result<Json<ApiResult<T>>, ApiError>;

pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    Router::new()
        .route("/v1/notifications", get(list))
        .route("/v1/notifications/unread-count", get(unread))
        .route("/v1/notifications/{id}/read", patch(read))
        .route("/v1/notifications/read-all", patch(read_all))
        .route("/v1/notifications/events", get(events))
        .route_layer(middleware::from_fn(negotiate))
        .with_state(app)
}

async fn negotiate(req: Request, next: Next) -> Response {
    let (mime, wildcard) = if req.uri().path() == "/v1/notifications/events" {
        ("text/event-stream", "text/*")
    } else { ("application/json", "application/*") };
    let headers = req.headers();
    if headers.contains_key(header::ACCEPT) && !headers.get_all(header::ACCEPT).iter()
        .filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(',')).any(|range| {
            let ty = range.split(';').next().unwrap_or_default().trim();
            ty == "*/*" || ty.eq_ignore_ascii_case(wildcard) || ty.eq_ignore_ascii_case(mime)
        })
    { return StatusCode::NOT_ACCEPTABLE.into_response(); }
    next.run(req).await
}

impl From<Error> for ApiError {
    fn from(e: Error) -> Self {
        match e {
            Error::InvalidSide => Self::ResponseStatus(400, Some("无效的通知归属".into())),
            Error::Missing => Self::ResponseStatus(404, Some("通知不存在".into())),
            Error::Forbidden => Self::ResponseStatus(403, Some("无权操作他人的通知".into())),
            Error::Storage => Self::Internal { share: false },
        }
    }
}

fn bind(query: RawQuery) -> Result<Query, ApiError> {
    let pairs = url::form_urlencoded::parse(query.0.as_deref().unwrap_or_default().as_bytes());
    let first = |key: &str| pairs.clone().find(|(k, _)| k == key).map(|(_, value)| value);
    let number = |key: &str, default| match first(key).filter(|v| !v.is_empty()) {
        None => Ok(default),
        Some(v) => v.trim().parse::<i32>().map_err(|_| ApiError::TypeMismatch(format!(
            "Method parameter '{key}': Failed to convert value of type 'java.lang.String' to required type 'int'; For input string: \"{v}\""
        ))),
    };
    let page = number("page", 1)?;
    let size = number("pageSize", 20)?;
    let unread = match first("unreadOnly").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "true" | "on" | "yes" | "1" => true,
        "" | "false" | "off" | "no" | "0" => false,
        _ => return Err(ApiError::TypeMismatch("Method parameter 'unreadOnly': Failed to convert value of type 'java.lang.String' to required type 'boolean'".into())),
    };
    let mut sides = pairs.filter(|(k, _)| k == "side").map(|(_, value)| value);
    let side = sides.next();
    if sides.next().is_some() { return Err(Error::InvalidSide.into()); }
    Ok(Query::new(page, size, unread, side.as_deref())?)
}

async fn list(State(app): State<App>, p: Authenticated, query: RawQuery) -> Reply<Page> {
    Ok(Json(ApiResult::success(app.list(p.user_id(), bind(query)?).await?)))
}

#[derive(Serialize)]
struct Unread { count: u64 }

async fn unread(State(app): State<App>, p: Authenticated) -> Reply<Unread> {
    Ok(Json(ApiResult::success(Unread { count: app.unread(p.user_id()).await? })))
}

async fn read(State(app): State<App>, p: Authenticated, Path(id): Path<String>) -> Reply<Item> {
    Ok(Json(ApiResult::success(app.read(p.user_id(), &id).await?)))
}

#[derive(Serialize)]
struct Updated { updated: i32 }

async fn read_all(State(app): State<App>, p: Authenticated) -> Reply<Updated> {
    Ok(Json(ApiResult::success(Updated { updated: app.read_all(p.user_id()).await? })))
}

const CONNECTED: &str = "retry:3000\n:connected\n\n";
const KEEPALIVE: &str = ":keepalive\n\n";
const ROTATION: Duration = Duration::from_secs(300);

fn created(id: &str) -> Option<String> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return None;
    }
    Some(format!("id:{id}\nevent:notification_created\ndata:{{\"id\":\"{id}\"}}\n\n"))
}

async fn events(State(app): State<App>, p: Authenticated) -> Response {
    let Some(subscription) = app.events.subscribe(p.user_id()) else {
        return (StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, "3")]).into_response();
    };
    let deadline = Instant::now() + ROTATION;
    let heartbeat = app.events.heartbeats();
    // The response body owns the subscription. No detached writer survives cancellation.
    let frames = stream::unfold((subscription, heartbeat, true, app, p), move |(mut sub, mut beat, first, app, p)| async move {
        let frame = if first { CONNECTED.to_owned() } else {
            tokio::select! {
                biased;
                _ = time::sleep_until(deadline) => return None,
                pulse = beat.changed() => { pulse.ok()?; KEEPALIVE.to_owned() },
                id = sub.recv() => created(&id?)?,
            }
        };
        let user = app.users.store.profile(p.user_id()).await.ok()??;
        if user.status <= 0 || user.password_changed != p.principal().user().password_changed { return None; }
        Some((Ok::<_, Infallible>(frame), (sub, beat, false, app, p)))
    });
    ([(header::CONTENT_TYPE, "text/event-stream"), (header::CACHE_CONTROL, "no-store"),
        (header::HeaderName::from_static("x-accel-buffering"), "no")], Body::from_stream(frames)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use yuanhub_application::notification::Side;

    #[test]
    fn query_defaults_scalars_and_repeated_side() {
        let parse = |s: &str| bind(RawQuery(Some(s.into())));
        let q = parse("page=&pageSize=&unreadOnly=").ok().unwrap();
        assert_eq!((q.size, q.offset, q.unread, q.side), (20, 0, false, None));
        let q = parse("page=2&page=4&pageSize=200&unreadOnly=YeS&side=personal&userId=other").ok().unwrap();
        assert_eq!((q.size, q.offset, q.unread, q.side), (100, 100, true, Some(Side::Personal)));
        assert!(matches!(parse("side=personal&side=manage"), Err(ApiError::ResponseStatus(400, _))));
        assert!(matches!(parse("page=1,2"), Err(ApiError::TypeMismatch(_))));
        assert!(matches!(parse("unreadOnly=maybe"), Err(ApiError::TypeMismatch(_))));
    }

    #[test]
    fn stream_bytes_and_id_boundary() {
        assert_eq!(CONNECTED.as_bytes(), b"retry:3000\n:connected\n\n");
        assert_eq!(KEEPALIVE.as_bytes(), b":keepalive\n\n");
        assert_eq!(created("ntf_123").unwrap(), "id:ntf_123\nevent:notification_created\ndata:{\"id\":\"ntf_123\"}\n\n");
        assert!(created("ntf_1\ndata:other").is_none());
    }
}
