use crate::{security::Authenticated, wire::ApiResult};
use axum::{
    Json, Router, body::Body, extract::{Path, Request, State, MatchedPath},
    http::{HeaderMap, HeaderName, StatusCode, header}, middleware::{self, Next},
    response::{IntoResponse, Response}, routing::{get, patch, post},
};
use futures_util::stream;
use serde::Serialize;
use serde_json::{Value, json};
use std::{convert::Infallible, sync::Arc, time::Duration};
use tokio::time::{self, Instant, MissedTickBehavior};
use yuanhub_application::account::*;

type App = Arc<Service>;
type Reply = std::result::Result<Response, Response>;

pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    Router::new()
        .route("/v1/accounts", get(list).post(create))
        .route("/v1/accounts/{accountId}", patch(update).delete(delete))
        .route("/v1/accounts/{accountId}/game-check", post(check))
        .route("/v1/accounts/{accountId}/game", patch(update))
        .route("/v1/accounts/{accountId}/daily-zhuyu-preference", get(preference).put(save))
        .route("/v1/accounts/{accountId}/events", get(events))
        .route("/v1/accounts/{accountId}/today-summary", get(today))
        .merge(crate::sharing::routes())
        .route_layer(middleware::from_fn(negotiate))
        .with_state(app)
}

async fn negotiate(req: Request, next: Next) -> Response {
    let route = req.extensions().get::<MatchedPath>().map_or("", |p| p.as_str());
    let (mime, wildcard) = if route.ends_with("/events") { ("text/event-stream", "text/*") }
        else { ("application/json", "application/*") };
    let headers = req.headers();
    if headers.contains_key(header::ACCEPT) && !headers.get_all(header::ACCEPT).iter()
        .filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(',')).any(|range| {
            let ty = range.split(';').next().unwrap_or_default().trim();
            ty == "*/*" || ty.eq_ignore_ascii_case(wildcard) || ty.eq_ignore_ascii_case(mime)
        })
    { return StatusCode::NOT_ACCEPTABLE.into_response(); }
    let body = (route != "/v1/operator/share" && matches!(req.method().as_str(), "PATCH" | "PUT"))
        || (req.method() == "POST" && !route.ends_with("/regenerate") && !route.ends_with("/preview-content"));
    if body && !headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.split(';').next().unwrap_or_default().trim().eq_ignore_ascii_case("application/json"))
    { return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response(); }
    next.run(req).await
}

pub(crate) fn version(headers: &HeaderMap) -> Option<String> {
    let mut all = headers.get_all(header::IF_MATCH).iter();
    let value = all.next()?.to_str().ok()?;
    all.next().is_none().then(|| value.to_owned())
}

pub(crate) fn success(data: impl Serialize) -> Response { Json(ApiResult::success(data)).into_response() }

fn failure(Error(status, code, message): Error) -> Response {
    (StatusCode::from_u16(status).unwrap_or(StatusCode::SERVICE_UNAVAILABLE),
        Json(json!({"error":{"code":code,"message":message}}))).into_response()
}

fn account(row: Account) -> Value {
    json!({"id":row.account,"name":row.name,"game":row.game,"created_at":row.created,
        "updated_at":row.updated,"operator_panel_auto_fill":row.auto})
}

fn preference_body(row: Account) -> Value {
    json!({"account_id":row.account,"game":row.game,"preference":row.preference})
}

const SCHEMA: Error = Error(422, "schema_validation_failed", "Request body does not match the inventory schema");
pub(crate) const BODY_LIMIT: usize = 2 * 1024 * 1024;

async fn body(req: Request) -> Result<Value> {
    let bytes = axum::body::to_bytes(req.into_body(), BODY_LIMIT).await.map_err(|_| Error(413, "payload_too_large", "请求过大"))?;
    if bytes.is_empty() { return Err(SCHEMA); }
    serde_json::from_slice(&bytes).map_err(|_| Error(400, "invalid_json", "Request body is not valid JSON"))
}

fn fields(value: Value, create: bool) -> Result<Patch> {
    if !value.is_object() { return Err(SCHEMA); }
    let string = |key: &str| match &value[key] {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some(s.to_owned())),
        v @ (Value::Bool(_) | Value::Number(_)) => Ok(Some(v.to_string())),
        _ => Err(SCHEMA),
    };
    let name = string("name")?;
    if create && name.is_none() { return Err(SCHEMA); }
    if let Some(s) = &name {
        if !(1..=64).contains(&s.encode_utf16().count()) { return Err(Error(422, SCHEMA.1, "name 长度须在 1..64")); }
        if s.trim().is_empty() || (!create && s.contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'])) {
            return Err(Error(422, SCHEMA.1, "name 不能为空"));
        }
    }
    let auto = if create { None } else {
        match &value["operator_panel_auto_fill"] {
            Value::Null => None,
            Value::Bool(b) => Some(*b),
            Value::String(s) if s.trim().is_empty() => None,
            Value::String(s) => Some(s.trim().to_ascii_lowercase().parse().map_err(|_| SCHEMA)?),
            Value::Number(n) if n.is_i64() || n.is_u64() => Some(n.as_i64() != Some(0)),
            _ => return Err(SCHEMA),
        }
    };
    Ok(Patch { name, game: string("game")?, auto })
}

async fn list(State(app): State<App>, p: Authenticated) -> Reply {
    let rows = app.store.work(false).await.map_err(failure)?.list(p.user_id()).await.map_err(failure)?;
    Ok(success(rows.into_iter().map(account).collect::<Vec<_>>()))
}

async fn create(State(app): State<App>, p: Authenticated, req: Request) -> Reply {
    let input = fields(body(req).await.map_err(failure)?, true).map_err(failure)?;
    Ok(success(account(app.create(p.user_id(), input.name.ok_or_else(|| failure(SCHEMA))?, input.game).await.map_err(failure)?)))
}

async fn update(State(app): State<App>, p: Authenticated, Path(id): Path<String>, route: MatchedPath, req: Request) -> Reply {
    let switching = route.as_str().ends_with("/game");
    let version = if switching { version(req.headers()) } else { None };
    let patch = fields(body(req).await.map_err(failure)?, false).map_err(failure)?;
    if switching && (patch.game.is_none() || version.is_none()) {
        return Err(failure(Error(409, "share_refresh_required", "请重新检查所属游戏")));
    }
    Ok(success(account(app.update(p.principal(), &id, patch, version.as_deref()).await.map_err(failure)?)))
}

async fn check(State(app): State<App>, p: Authenticated, Path(id): Path<String>, req: Request) -> Reply {
    let patch = fields(body(req).await.map_err(failure)?, false).map_err(failure)?;
    Ok(success(app.check(p.principal(), &id, patch).await.map_err(failure)?))
}

async fn delete(State(app): State<App>, p: Authenticated, Path(id): Path<String>) -> Reply {
    app.cascade.delete_all(p.user_id(), &id).await.map_err(failure)?;
    Ok(success(true))
}

async fn preference(State(app): State<App>, p: Authenticated, Path(id): Path<String>) -> Reply {
    Ok(success(preference_body(app.require(p.user_id(), &id).await.map_err(failure)?)))
}

async fn save(State(app): State<App>, p: Authenticated, Path(id): Path<String>, req: Request) -> Reply {
    let value = body(req).await.map_err(failure)?;
    let invalid = || failure(Error(422, SCHEMA.1, "茱萸记账设置无效"));
    if !value.as_object().is_some_and(|m| m.len() == 3 && m.contains_key("expected"))
        || !(value["expected"].is_null() || value["expected"].is_string()) { return Err(invalid()); }
    let row = app.preference(p.user_id(), &id, value["game"].as_str().ok_or_else(invalid)?,
        value["expected"].as_str(), value["preference"].as_str().ok_or_else(invalid)?).await.map_err(failure)?;
    Ok(success(preference_body(row)))
}

async fn today(State(app): State<App>, p: Authenticated, Path(id): Path<String>) -> Reply {
    let row = app.require(p.user_id(), &id).await.map_err(failure)?;
    Ok(success(app.today.summary(&row).await.map_err(failure)?))
}

async fn events(State(app): State<App>, p: Authenticated, Path(id): Path<String>) -> Reply {
    app.require(p.user_id(), &id).await.map_err(failure)?;
    let headers = [(header::CONTENT_TYPE, "text/event-stream"), (header::CACHE_CONTROL, "no-cache, no-transform"),
        (HeaderName::from_static("x-accel-buffering"), "no")];
    if !app.authorize_events(p.user_id(), &id).await { return Ok((headers, Body::empty()).into_response()); }
    let Some(sub) = app.events.subscribe(p.user_id(), &id) else {
        return Ok((StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, "3")]).into_response());
    };
    let delay = Duration::from_secs(15);
    let mut beat = time::interval_at(Instant::now() + delay, delay);
    beat.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let frames = stream::unfold((app, sub, beat, true), |(app, mut sub, mut beat, first)| async move {
        let frame = if first { "retry:3000\n:connected\n\n".to_string() } else {
            let data = tokio::select! {
                _ = beat.tick() => ":keepalive\n\n".to_string(),
                event = sub.recv() => event?,
            };
            if !sub.allowed(&app).await { return None; }
            data
        };
        Some((Ok::<_, Infallible>(frame), (app, sub, beat, false)))
    });
    Ok((headers, Body::from_stream(frames)).into_response())
}
