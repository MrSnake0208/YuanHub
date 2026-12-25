use crate::{
    admin::bind, error::ApiError, integration::bearer, security::Authenticated, strict, user::Body,
    wire::ApiResult,
};
use axum::{
    Json, Router,
    extract::{MatchedPath, Path, Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};
use yuanhub_application::{account, inventory as inv, operator as op};
use yuanhub_application::{
    openapi::*,
    recruitment::{self as rec, SyncCall, SyncResponse},
};
#[derive(Clone)]
pub struct App {
    pub accounts: Arc<account::Service>,
    pub operators: Arc<dyn op::Store>,
    pub inventory: Arc<dyn inv::Store>,
    pub store: Arc<dyn Store>,
    pub recruitment: Arc<dyn rec::Store>,
}
type Reply = std::result::Result<Response, Response>;
fn token_failure(n: i32, message: impl Into<String>) -> Response {
    (
        status_code(n as u16),
        Json(ApiResult::fail(n, Some(message.into()))),
    )
        .into_response()
}
fn failure(e: Error) -> Response {
    match e {
        Error::Business(n, s) => ApiError::Business(n, Some(s)).into_response(),
        Error::Beta(e) => ApiError::from(e).into_response(),
        Error::Consent(e) => ApiError::from(e).into_response(),
        Error::Disabled(k) => ApiError::FeatureDisabled(Some(k)).into_response(),
        Error::Denied(status, code, message) => (
            status_code(status),
            Json(json!({"error":{"code":code,"message":message}})),
        )
            .into_response(),
        Error::Recruitment(e) => crate::recruitment::failure(e),
        Error::Operator(e) => operator_error(e),
        Error::Catalog(mut e) => {
            if e.1["code"] == "schema_validation_failed" {
                e.1["code"] = json!("achievement_invalid");
            }
            crate::catalogs::failure(yuanhub_application::catalogs::Op::AchievementCatalog, e)
        }
        Error::Inventory(e) => crate::inventory::failure(e),
        Error::Storage => ApiError::Internal { share: false }.into_response(),
    }
}
fn operator_error(e: op::Error) -> Response {
    let business = e.0 < 500 && !matches!(e.1["code"].as_str(), Some("conflict" | "duplicate"));
    crate::operator::failure(e, business)
}
fn status_code(n: u16) -> StatusCode {
    StatusCode::from_u16(n).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
}
fn ok(v: Value) -> Response {
    Json(ApiResult::success(v)).into_response()
}
fn private(r: Response) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], r).into_response()
}
fn query(req: &Request) -> HashMap<String, String> {
    let mut q = HashMap::<String, String>::new();
    for (k, v) in url::form_urlencoded::parse(req.uri().query().unwrap_or_default().as_bytes()) {
        q.entry(k.into_owned())
            .and_modify(|v| v.push(','))
            .or_default()
            .push_str(&v)
    }
    q
}
// Keep the security allowlist and registered path templates in lockstep.
macro_rules! endpoints {
    ($($path:literal => $handler:expr),+ $(,)?) => {
        pub fn registered(path: &str) -> bool {
            matches!(path, $($path)|+)
        }
        pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
            Router::new()$(.route($path, $handler))+.with_state(app)
        }
    }
}
endpoints! {
    "/open-api/operator/training-run" => get(training),
    "/open-api/operator/training-run/batches" => post(training),
    "/open-api/operator/training-run/batches/{execution_id}/result" => put(training),
    "/open-api/v2/operator/training-run/dispatch" => post(training),
    "/open-api/v2/operator/training-run/result" => post(training),
    "/open-api/operator/daily-tasks" => get(daily),
    "/open-api/operator/daily-tasks/{entryId}/completion" => put(daily),
    "/open-api/operator/catalog" => get(catalog),
    "/open-api/achievements/sync" => post(data),
    "/open-api/achievements/catalog" => get(achievements),
    "/open-api/achievements/scan-catalog" => get(scan_catalog),
    "/open-api/calendar/events" => get(calendar),
    "/open-api/calendar/broadcast" => get(calendar_broadcast),
    "/open-api/calendar/subscriptions" => get(calendar),
    "/user/operator-match/connections" => get(connection).post(connection),
    "/user/operator-match/connections/{id}" => delete(connection),
    "/user/operator-match/connections/{id}/secret" => get(connection),
    "/open-api/operator-match/accounts" => get(roster),
    "/open-api/operator-match/accounts/{accountId}/roster" => get(roster),
    "/open-api/v2/inventory/upload" => post(upload),
    "/open-api/v2/operator/upload" => post(upload),
    "/open-api/inventory/account" => get(data),
    "/open-api/inventory/import" => post(data),
    "/open-api/inventory/current" => get(data),
    "/open-api/inventory/export" => get(data),
    "/open-api/operator/scan-import/preview" => post(data),
    "/open-api/operator/scan-import/commit" => post(data),
    "/open-api/operator/account" => get(data),
    "/open-api/operator/current" => get(data),
    "/open-api/operator/annotations" => get(data),
    "/open-api/operator/import" => post(data),
    "/open-api/operator/export" => get(data),
    "/open-api/operator/panel/current" => post(data),
    "/open-api/operator/panel/preview" => post(data),
    "/user/open-api/permissions" => get(permissions),
    "/user/open-api/token" => post(generate),
    "/user/open-api/tokens" => get(list),
    "/user/open-api/tokens/{tokenId}/secret" => get(secret),
    "/user/open-api/tokens/{tokenId}/first-sync" => get(first),
    "/user/open-api/tokens/{tokenId}/scopes" => patch(update),
    "/user/open-api/tokens/{tokenId}" => delete(revoke),
    "/open-api/recruitment/archive" => get(recruit),
    "/open-api/recruitment/events" => get(recruit),
    "/open-api/recruitment/batches" => get(recruit),
    "/open-api/recruitment/export" => get(recruit),
    "/open-api/recruitment/commands" => post(recruit),
    "/open-api/recruitment/import/preview" => post(recruit),
    "/open-api/recruitment/import/commit" => post(recruit),
    "/open-api/recruitment/sync/pair" => post(sync),
    "/open-api/recruitment/sync/preview" => post(sync),
    "/open-api/recruitment/sync/preview/page" => post(sync),
    "/open-api/recruitment/sync/commit" => post(sync),
    "/open-api/recruitment/sync/ack" => post(sync),
    "/open-api/recruitment/sync/requests/{request_id}" => get(sync),
    "/open-api/recruitment/sync/requests/{request_id}/document" => get(sync),
}
async fn permissions() -> Response {
    ok(Value::Array(
        PERMISSIONS
            .iter()
            .filter(|x| !SYNC.contains(&x.0))
            .map(|(_, k, d)| json!({"scope":k,"description":d}))
            .collect(),
    ))
}
async fn manage(a: App, p: Authenticated, m: Manage) -> Response {
    let no_store = matches!(m, Manage::Secret(_) | Manage::First(_));
    match a.store.manage(p.user_id(), m).await {
        Ok(v) if no_store => private(ok(v)),
        Err(
            Error::Business(n, m) | Error::Beta(yuanhub_application::beta::Error::Business(n, m)),
        ) => token_failure(n, m),
        Err(Error::Storage) => token_failure(500, "Internal server error"),
        Ok(v) => ok(v),
        Err(e) => failure(e),
    }
}
async fn list(State(a): State<App>, p: Authenticated) -> Response {
    manage(a, p, Manage::List).await
}
async fn secret(State(a): State<App>, p: Authenticated, Path(id): Path<String>) -> Response {
    manage(a, p, Manage::Secret(id)).await
}
async fn first(State(a): State<App>, p: Authenticated, Path(id): Path<String>) -> Response {
    manage(a, p, Manage::First(id)).await
}
fn version(h: &HeaderMap) -> Option<String> {
    h.get(header::IF_MATCH)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}
async fn revoke(
    State(a): State<App>,
    p: Authenticated,
    Path(id): Path<String>,
    h: HeaderMap,
) -> Response {
    manage(a, p, Manage::Delete(id, version(&h))).await
}
async fn generate(State(a): State<App>, p: Authenticated, h: HeaderMap, body: Body) -> Reply {
    if !strict::json_media(&h, false) {
        return Ok(StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response());
    }
    let req: Create = bind(body).map_err(|_| token_failure(400, "Invalid JSON"))?;
    let id = &req.account_id;
    if id.trim().is_empty() {
        return Err(token_failure(400, "account_id 不能为空"));
    }
    if id.encode_utf16().count() > 64 {
        return Err(token_failure(400, "account_id 长度须在 1..64"));
    }
    if !id.as_bytes()[0].is_ascii_alphanumeric()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(token_failure(400, "account_id 格式无效"));
    }
    if req.scopes.is_empty() {
        return Err(token_failure(400, "scopes 不能为空"));
    }
    Ok(manage(a, p, Manage::Create(req)).await)
}
async fn update(
    State(a): State<App>,
    p: Authenticated,
    Path(id): Path<String>,
    h: HeaderMap,
    body: Body,
) -> Reply {
    if !strict::json_media(&h, false) {
        return Ok(StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response());
    }
    Ok(manage(
        a,
        p,
        Manage::Update(
            id,
            version(&h),
            bind(body).map_err(|_| token_failure(400, "Invalid JSON"))?,
        ),
    )
    .await)
}
async fn recruit(State(a): State<App>, route: MatchedPath, req: Request) -> Response {
    use rec::Op::*;
    let op = match &route.as_str()["/open-api/recruitment/".len()..] {
        "archive" => Archive,
        "events" => Events,
        "batches" => Batches,
        "export" => Export,
        "commands" => Command,
        "import/preview" => ImportPreview,
        "import/commit" => ImportCommit,
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let write = req.method() == Method::POST;
    let mut query = query(&req);
    let header = bearer(req.headers()).to_owned();
    let mut body = if write {
        if !strict::json_media(req.headers(), false) {
            if strict::untyped_empty(&req) {
                return ApiError::Internal { share: false }.into_response();
            }
            return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
        }
        let Ok(bytes) = axum::body::to_bytes(req.into_body(), 16 * 1024 * 1024).await else {
            return StatusCode::PAYLOAD_TOO_LARGE.into_response();
        };
        let Ok(v) = serde_json::from_slice::<Value>(&bytes) else {
            return crate::recruitment::failure(rec::binding());
        };
        v
    } else {
        Value::Null
    };
    let p = match a
        .store
        .authenticate(&header, if write { &[50002] } else { &[50001] })
        .await
    {
        Ok(p) => p.grant,
        Err(Error::Beta(yuanhub_application::beta::Error::Business(..))) => {
            return crate::recruitment::failure(rec::storage());
        }
        Err(e) => return failure(e),
    };
    if write {
        if !body.is_object() {
            return crate::recruitment::failure(rec::invalid("请求必须是JSON对象"));
        }
        body["account_id"] = json!(p.account)
    }
    query.insert("account_id".into(), p.account);
    match a
        .recruitment
        .execute(rec::Request {
            op,
            actor: p.user,
            id: String::new(),
            query,
            body,
        })
        .await
    {
        Ok(v) => ok(v),
        Err(e) => crate::recruitment::failure(e),
    }
}
// The sync controller returns byte arrays for candidates and ordinary JSON for errors.
#[derive(Clone)]
pub(super) struct SyncDocument;

fn sync_failure(e: rec::Error) -> Response {
    if e.0 >= 500 {
        return failure(denied(500, "recruitment_internal_error", "招募同步失败，请稍后重试"));
    }
    // Leave cache headers to the security middleware, as for token failures.
    (status_code(e.0), Json(json!({"error":e.1}))).into_response()
}

async fn sync(
    State(a): State<App>,
    route: MatchedPath,
    Path(path): Path<HashMap<String, String>>,
    req: Request,
) -> Response {
    let kind = &route.as_str()["/open-api/recruitment/sync/".len()..];
    if req.method() == Method::POST && !strict::json_media(req.headers(), false) {
        if strict::untyped_empty(&req) {
            return ApiError::Internal { share: false }.into_response();
        }
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }
    let p = match a.store.authenticate(bearer(req.headers()), &[50003]).await {
        Ok(p) => p,
        Err(
            Error::Business(n, _) | Error::Beta(yuanhub_application::beta::Error::Business(n, _)),
        ) => {
            return sync_failure(rec::err(
                n as u16,
                "sync_account_unavailable",
                "账号暂不可用",
            ));
        }
        Err(e) => return failure(e),
    };
    let call = if let Some(id) = path.get("request_id") {
        let mut q = query(&req);
        let pair = q.remove("pair_id").unwrap_or_default();
        let epoch = q.remove("binding_epoch").unwrap_or_default();
        let result = q.remove("result_id").unwrap_or_default();
        let document = kind.ends_with("/document");
        if !rec::sync::uuid(&pair)
            || !rec::sync::uuid(&epoch)
            || !rec::sync::uuid(id)
            || (document && !rec::sync::uuid(&result))
        {
            return sync_failure(rec::invalid("同步标识不正确"));
        }
        if document {
            SyncCall::Document {
                pair,
                epoch,
                request: id.clone(),
                result,
            }
        } else {
            SyncCall::Receipt {
                pair,
                epoch,
                request: id.clone(),
            }
        }
    } else {
        let limit = if matches!(kind, "pair" | "preview") {
            12 * 1024 * 1024
        } else {
            4096
        };
        let Ok(bytes) = axum::body::to_bytes(req.into_body(), limit).await else {
            return sync_failure(rec::err(
                413,
                "sync_too_large",
                "同步内容超限，不能截断处理",
            ));
        };
        let b = bytes.to_vec();
        match kind {
            "pair" => SyncCall::Pair(b),
            "preview" => SyncCall::Preview(b),
            "preview/page" => SyncCall::Page(b),
            "commit" => SyncCall::Commit(b),
            "ack" => SyncCall::Ack(b),
            _ => return StatusCode::NOT_FOUND.into_response(),
        }
    };
    match a.store.sync(p, call).await {
        Ok(SyncResponse::Document(b)) => {
            let mut response = ([(header::CONTENT_TYPE, "application/json")], b).into_response();
            response.extensions_mut().insert(SyncDocument);
            private(response)
        }
        Ok(SyncResponse::Json(v)) => private(ok(v)),
        Err(Error::Recruitment(e)) => sync_failure(e),
        Err(e) => failure(e),
    }
}

async fn upload(State(a): State<App>, route: MatchedPath, req: Request) -> StatusCode {
    let scope = if route.as_str().contains("/inventory/") {
        upload::Scope::Inventory
    } else {
        upload::Scope::Operator
    };
    let Some(key) = req
        .headers()
        .get("Idempotency-Key")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
    else {
        return StatusCode::UNPROCESSABLE_ENTITY;
    };
    let h = bearer(req.headers()).to_owned();
    if !strict::json_media(req.headers(), true) {
        return StatusCode::UNPROCESSABLE_ENTITY;
    }
    let Ok(bytes) = axum::body::to_bytes(req.into_body(), 32 * 1024 * 1024).await else {
        return StatusCode::UNPROCESSABLE_ENTITY;
    };
    let Ok(body) = serde_json::from_slice::<Value>(&bytes) else {
        return StatusCode::UNPROCESSABLE_ENTITY;
    };
    if !upload::valid_dto(scope, &body) {
        return StatusCode::UNPROCESSABLE_ENTITY;
    }
    match a.store.upload(&h, scope, &key, body).await {
        Ok(()) => StatusCode::NO_CONTENT,
        Err(n) => status_code(n),
    }
}
async fn data(State(a): State<App>, route: MatchedPath, req: Request) -> Response {
    let path = &route.as_str()["/open-api/".len()..];
    let scopes: &[i32] = match path {
        "inventory/account" | "operator/account" => &[],
        "inventory/current" => &[10001],
        "achievements/sync" => &[60001],
        "inventory/import" => &[10002],
        "inventory/export" => &[10003],
        "operator/scan-import/preview" | "operator/scan-import/commit" => &[20004],
        "operator/current" | "operator/annotations" => &[20001],
        "operator/import" => &[20002],
        "operator/export" => &[20003],
        "operator/panel/current" | "operator/panel/preview" => &[20007],
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let h = bearer(req.headers()).to_owned();
    let mut q = query(&req);
    let agent = req
        .headers()
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.chars().take(256).collect());
    let mut body = if req.method() == Method::POST {
        if !strict::json_media(req.headers(), path == "operator/import") {
            if strict::untyped_empty(&req) {
                if path == "operator/import" {
                    return crate::operator::failure(op::invalid("Invalid request"), false);
                }
                return ApiError::Internal { share: false }.into_response();
            }
            return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
        }
        let Ok(bytes) = axum::body::to_bytes(req.into_body(), 32 * 1024 * 1024).await else {
            return StatusCode::PAYLOAD_TOO_LARGE.into_response();
        };
        let Ok(body) = serde_json::from_slice::<Value>(&bytes) else {
            return failure(denied(
                400,
                "invalid_json",
                "Request body is not valid JSON",
            ));
        };
        body
    } else {
        Value::Null
    };
    if path == "inventory/export"
        && q.get("include")
            .is_some_and(|s| !matches!(s.as_str(), "" | "current" | "current,rewards"))
    {
        return crate::inventory::failure(inv::schema(
            "include must be current or current,rewards",
        ));
    }
    let g = match a.store.authenticate(&h, scopes).await {
        Ok(p) => p.grant,
        Err(Error::Beta(yuanhub_application::beta::Error::Business(401, _)))
            if scopes == [20007] =>
        {
            return failure(denied(401, "unauthorized", "API token owner is inactive"));
        }
        Err(Error::Denied(n, k, m)) if path.starts_with("operator/") => {
            return crate::operator::failure(op::err(n, k, m), false);
        }
        Err(e) => return failure(e),
    };
    if path.ends_with("/account") {
        return match a.accounts.require(&g.user, &g.account).await {
            Ok(row) => ok(crate::account::account(row)),
            Err(e) => failure(denied(e.0, e.1, e.2)),
        };
    }
    if path == "achievements/sync" {
        return match a.store.achievement_sync(&g, body).await {
            Ok(v) => private(ok(v)),
            Err(e) => failure(e),
        };
    }
    if path == "inventory/import" {
        return match a.store.inventory_import(&h, &g, body).await {
            Ok(v) => ok(v),
            Err(e) => failure(e),
        };
    }
    if path.starts_with("inventory/") {
        let export = path.ends_with("/export");
        q.retain(|k, _| {
            if export {
                matches!(k.as_str(), "include" | "from" | "to")
            } else {
                k == "entity_type"
            }
        });
        q.insert("account_id".into(), g.account);
        let c = inv::Command {
            op: if export {
                inv::Op::Export
            } else {
                inv::Op::Current
            },
            user: g.user,
            id: String::new(),
            entry: String::new(),
            query: q,
            items: vec![],
            body,
            file: None,
        };
        return match a.inventory.execute(c).await {
            Ok(v) if export => Json(v).into_response(),
            Ok(v) => ok(v),
            Err(e) => crate::inventory::failure(e),
        };
    }
    if scopes == [20004] {
        let op = if path.ends_with("/preview") {
            op::Op::ImportPreview
        } else {
            op::Op::Import
        };
        let c = op::Command {
            op,
            user: g.user,
            account: g.account,
            game: Some(g.game),
            id: String::new(),
            file: None,
            idempotency_key: None,
            user_agent: agent,
            body,
        };
        return match a.store.scan(c, &g.connection).await {
            Ok(v) => ok(v),
            Err(e) => operator_error(e),
        };
    }
    if scopes == [20007] {
        if !body.is_object() {
            return failure(denied(400, "invalid", "Expected a JSON object"));
        }
        if body.get("account_id").is_some() {
            return crate::operator::failure(
                op::located(
                    op::err(400, "invalid", "Do not supply account_id"),
                    None,
                    Some("account_id"),
                ),
                false,
            );
        }
        body["account_id"] = json!(g.account);
        let action = if path.ends_with("/preview") {
            op::panel::Action::Preview
        } else {
            op::panel::Action::Current
        };
        let r = match op::panel::Request::parse(action, body) {
            Ok(r) => r,
            Err(e) => return crate::operator::failure(e, false),
        };
        return match a.operators.panel(&g.user, r).await {
            Ok(v) => private(ok(v)),
            Err(e) => crate::operator::failure(e, false),
        };
    }
    let op = match path {
        "operator/current" => {
            if q.get("game").is_some_and(|v| v != &g.game) {
                return failure(denied(
                    403,
                    "account_scope_mismatch",
                    "只能读取连接绑定的游戏",
                ));
            }
            op::Op::Current
        }
        "operator/annotations" => op::Op::Annotations,
        "operator/import" => {
            if !upload::valid_dto(upload::Scope::Operator, &body) || body.get("document").is_some()
            {
                return failure(denied(422, "schema_validation_failed", "Invalid records"));
            }
            if let Err(e) = op::exchange::v2::parse_v2(&body) {
                return crate::operator::failure(e, false);
            }
            if body["records"]
                .as_array()
                .is_none_or(|rs| rs.iter().any(|r| r["account_id"] != g.account))
            {
                return failure(denied(
                    403,
                    "account_scope_mismatch",
                    "Document contains records outside the API token account",
                ));
            }
            op::Op::Import
        }
        "operator/export" => {
            body = json!({"version":2,"account_id":g.account});
            op::Op::Export
        }
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let c = op::Command {
        op,
        user: g.user,
        account: g.account,
        game: Some(g.game),
        id: String::new(),
        file: None,
        idempotency_key: None,
        user_agent: None,
        body,
    };
    match a.operators.execute(c).await{
 Ok(v)if op==op::Op::Export=>([("X-Operator-Exchange-Warning","v2 cannot encode independent huaji or level breakthrough (including unknown); use operator v5")],Json(v)).into_response(),
 Ok(v)=>ok(v),Err(e)=>crate::operator::failure(e,false)
 }
}

async fn connection(
    State(a): State<App>,
    p: Authenticated,
    Path(mut path): Path<HashMap<String, String>>,
    m: Method,
) -> Response {
    let op = match (m, path.remove("id")) {
        (Method::DELETE, Some(id)) => Match::Revoke(id),
        (_, Some(id)) => Match::Secret(id),
        (Method::POST, _) => Match::Create,
        _ => Match::List,
    };
    match a.store.connection(p.user_id(), op).await {
        Ok(v) => private(ok(v)),
        Err(e) => failure(e),
    }
}
async fn roster(
    State(a): State<App>,
    Path(path): Path<HashMap<String, String>>,
    h: HeaderMap,
) -> Response {
    match a
        .store
        .roster(bearer(&h), path.get("accountId").map(String::as_str))
        .await
    {
        Ok(v) => private(ok(v)),
        Err(e) => failure(e),
    }
}

async fn scan_catalog(State(a): State<App>, req: Request) -> Response {
    let q = query(&req);
    let game = q.get("game").map(String::as_str).unwrap_or_default();
    match a.store.achievement_scan_catalog(game).await {
        Ok(value) => match serde_json::to_vec(&value) {
            Ok(bytes) => public_catalog(req.headers(), bytes),
            Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        },
        Err(e) => failure(e),
    }
}

async fn achievements(State(a): State<App>, req: Request) -> Response {
    let q = query(&req);
    let result = a
        .store
        .achievements(
            bearer(req.headers()),
            q.get("game").map(String::as_str).unwrap_or_default(),
        )
        .await;
    catalog_response(result)
}
async fn calendar_broadcast(State(a): State<App>, headers: HeaderMap) -> Response {
    let authorization = if headers.get_all(header::AUTHORIZATION).iter().count() == 1 {
        bearer(&headers)
    } else {
        ""
    };
    catalog_response(a.store.calendar_broadcast(authorization).await)
}
fn catalog_response(result: Result<Value>) -> Response {
    match result {
        Ok(v) => private(ok(v)),
        Err(Error::Business(401, m)) => (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Bearer")],
            Json(ApiResult::fail(401, Some(m))),
        )
            .into_response(),
        Err(Error::Business(503, m)) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ApiResult::fail(503, Some(m))),
        )
            .into_response(),
        Err(e) => failure(e),
    }
}
async fn calendar(State(a): State<App>, route: MatchedPath, req: Request) -> Response {
    let g = match a.store.authenticate(bearer(req.headers()), &[40001]).await {
        Ok(p) => p.grant,
        Err(e) => return failure(e),
    };
    match a
        .store
        .calendar(&g, route.as_str().ends_with("/events"), query(&req))
        .await
    {
        Ok(v) => private(ok(v)),
        Err(e) => crate::catalogs::failure(yuanhub_application::catalogs::Op::Subscriptions, e),
    }
}
async fn catalog(State(a): State<App>, h: HeaderMap) -> Response {
    let media = (header::CONTENT_TYPE, "application/json;charset=UTF-8");
    let Some(bytes) = a
        .store
        .operator_catalog()
        .await
        .ok()
        .and_then(|v| serde_json::to_vec(&v).ok())
    else {
        return private(
            (
                StatusCode::SERVICE_UNAVAILABLE,
                [media],
                r#"{"error":"operator_catalog_unavailable"}"#,
            )
                .into_response(),
        );
    };
    public_catalog(&h, bytes)
}

fn public_catalog(h: &HeaderMap, bytes: Vec<u8>) -> Response {
    let media = (header::CONTENT_TYPE, "application/json;charset=UTF-8");
    let etag = format!(
        "\"{}\"",
        account::digest(std::str::from_utf8(&bytes).unwrap_or_default())
    );
    let same = h
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|h| h.to_str().ok())
        .flat_map(|h| h.split(','))
        .map(str::trim)
        .any(|t| t == "*" || t.trim_start_matches("W/") == etag);
    let headers = [
        media,
        (header::ETAG, etag.as_str()),
        (header::CACHE_CONTROL, "public, no-cache"),
    ];
    if same {
        (StatusCode::NOT_MODIFIED, [(header::ETAG, etag.as_str()), (header::CACHE_CONTROL, "public, no-cache")]).into_response()
    } else {
        (headers, bytes).into_response()
    }
}

async fn daily(
    State(a): State<App>,
    Path(path): Path<HashMap<String, String>>,
    req: Request,
) -> Response {
    use op::training::{Action, daily};
    let write = req.method() == Method::PUT;
    let q = query(&req);
    let h = bearer(req.headers()).to_owned();
    let body = if write {
        if !strict::json_media(req.headers(), false) {
            if strict::untyped_empty(&req) {
                return ApiError::Internal { share: false }.into_response();
            }
            return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
        }
        let Ok(bytes) = axum::body::to_bytes(req.into_body(), 32 * 1024 * 1024).await else {
            return StatusCode::PAYLOAD_TOO_LARGE.into_response();
        };
        let Ok(body) = serde_json::from_slice::<Value>(&bytes) else {
            return failure(denied(
                400,
                "invalid_json",
                "Request body is not valid JSON",
            ));
        };
        body
    } else {
        Value::Null
    };
    let scopes: &[i32] = if write { &[20005] } else { &[20001, 20005] };
    let g = match a.store.authenticate(&h, scopes).await {
        Ok(p) => p.grant,
        Err(Error::Denied(n, k, m)) => return crate::operator::failure(op::err(n, k, m), false),
        Err(e) => return failure(e),
    };
    let day = if write {
        op::s(&body["date"]).to_owned()
    } else {
        q.get("date")
            .filter(|s| !s.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| {
                chrono::Utc::now()
                    .with_timezone(&yuanhub_application::catalogs::journal::shanghai())
                    .date_naive()
                    .to_string()
            })
    };
    if write && let Err(e) = daily::Change::parse(Action::OpenCompletion, &body, &day, &day) {
        return crate::operator::failure(e, false);
    }
    let command = |action, plan: String, body: Value| op::Training {
        action,
        user: g.user.clone(),
        account: g.account.clone(),
        date: day.clone(),
        plan,
        id: path.get("entryId").cloned().unwrap_or_default(),
        body,
    };
    let w = match a
        .operators
        .training(command(Action::Workspace, String::new(), Value::Null))
        .await
    {
        Ok(w) => w,
        Err(e) => return crate::operator::failure(e, false),
    };
    let plans = op::array(&w["plans"]);
    let Some(plan) = plans
        .iter()
        .find(|p| p["id"] == w["active_plan_id"])
        .or_else(|| plans.first())
    else {
        return if write {
            crate::operator::failure(op::invalid("没有可用的养成方案"), false)
        } else {
            private(ok(daily::open_response(
                &g.account,
                &day,
                &Value::Null,
                &Value::Null,
            )))
        };
    };
    let action = if write {
        Action::OpenCompletion
    } else {
        Action::Daily
    };
    match a
        .operators
        .training(command(action, op::s(&plan["id"]).to_owned(), body))
        .await
    {
        Ok(d) => private(ok(daily::open_response(&g.account, &day, plan, &d))),
        Err(e) => crate::operator::failure(e, false),
    }
}

async fn training(
    State(a): State<App>,
    route: MatchedPath,
    Path(mut path): Path<HashMap<String, String>>,
    req: Request,
) -> Response {
    let h = bearer(req.headers()).to_owned();
    let one_way = route.as_str().starts_with("/open-api/v2/");
    let read = matches!(*req.method(), Method::GET | Method::HEAD);
    let dispatch = route.as_str().ends_with("/dispatch");
    let call = if read {
        Call::Get
    } else if dispatch {
        let Some(key) = req
            .headers()
            .get("Idempotency-Key")
            .and_then(|v| v.to_str().ok())
        else {
            return StatusCode::UNPROCESSABLE_ENTITY.into_response();
        };
        Call::Dispatch(key.into())
    } else {
        if !strict::json_media(req.headers(), true) {
            if !one_way && strict::untyped_empty(&req) {
                return crate::operator::failure(op::invalid("Invalid request"), false);
            }
            return if one_way {
                StatusCode::UNPROCESSABLE_ENTITY
            } else {
                StatusCode::UNSUPPORTED_MEDIA_TYPE
            }
            .into_response();
        }
        let Ok(bytes) = axum::body::to_bytes(req.into_body(), 32 * 1024 * 1024).await else {
            return StatusCode::UNPROCESSABLE_ENTITY.into_response();
        };
        let Ok(body) = serde_json::from_slice::<Value>(&bytes) else {
            return StatusCode::UNPROCESSABLE_ENTITY.into_response();
        };
        if one_way {
            Call::Submit(body)
        } else if let Some(id) = path.remove("execution_id") {
            Call::Result(id, body)
        } else {
            Call::Claim(body)
        }
    };
    match a.store.training(&h, call).await {
        Ok(v) if dispatch => private(Json(v).into_response()),
        Ok(_) if one_way => StatusCode::NO_CONTENT.into_response(),
        Ok(v) if read => private(ok(v)),
        Ok(v) => ok(v),
        Err(e) if one_way => {
            let status = match e {
                Error::Disabled(_) => StatusCode::NOT_FOUND,
                Error::Consent(_)
                | Error::Beta(
                    yuanhub_application::beta::Error::Refused(..)
                    | yuanhub_application::beta::Error::Temporary
                    | yuanhub_application::beta::Error::Retry,
                ) => failure(e).status(),
                Error::Denied(n @ (401 | 403 | 429), ..) => status_code(n),
                _ => StatusCode::UNPROCESSABLE_ENTITY,
            };
            status.into_response()
        }
        Err(Error::Denied(n, k, m)) => crate::operator::failure(op::err(n, k, m), false),
        Err(e) => failure(e),
    }
}
