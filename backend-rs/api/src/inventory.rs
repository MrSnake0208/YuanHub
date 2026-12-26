use crate::{limits::Parts, security::Authenticated, strict, wire::ApiResult};
use axum::{
    Json, Router,
    extract::{Path, Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
};
use serde_json::Value;
use std::{collections::HashMap, sync::Arc};
use yuanhub_application::{
    admin::Authorization,
    inventory::{Op::*, *},
};
type App = (Arc<dyn Store>, Arc<Authorization>);
pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    macro_rules! endpoint {
        ($method:ident,$op:ident) => {
            $method(
                |State(app): State<App>,
                 Path(path): Path<HashMap<String, String>>,
                 req: Request| async move {
                    match handle(app, $op, path, req).await {
                        Ok(v) => v,
                        Err(e) => failure(e),
                    }
                },
            )
        };
    }
    Router::new()
        .route("/v1/inventory/current", endpoint!(get, Current))
        .route("/v1/inventory/item-summary", endpoint!(get, Summary))
        .route("/v1/inventory/import", endpoint!(post, Import))
        .route(
            "/v1/inventory/reward-annotations/preview",
            endpoint!(post, Preview),
        )
        .route(
            "/v1/inventory/reward-annotations",
            endpoint!(post, Annotate),
        )
        .route("/v1/inventory/records", endpoint!(get, Records))
        .route(
            "/v1/inventory/records/{recordId}",
            endpoint!(delete, Delete),
        )
        .route(
            "/v1/inventory/records/{recordId}/restore",
            endpoint!(post, Restore),
        )
        .route(
            "/v1/inventory/records/{recordId}/entries",
            endpoint!(patch, CorrectRewards),
        )
        .route(
            "/v1/inventory/records/{recordId}/entries/{entryId}",
            endpoint!(patch, Correct).merge(endpoint!(delete, Undo)),
        )
        .route("/v1/inventory/agent-favorites", endpoint!(get, Favorites))
        .route(
            "/v1/inventory/agent-favorites/{agentId}",
            endpoint!(put, AddFavorite).merge(endpoint!(delete, RemoveFavorite)),
        )
        .route("/v1/inventory/acquired", endpoint!(get, Acquired))
        .route("/v1/inventory/acquired-summary", endpoint!(get, ByDay))
        .route("/v1/inventory/export", endpoint!(get, Export))
        .route(
            "/v1/inventory/mailbox-reserve",
            endpoint!(get, MailCurrent).merge(endpoint!(put, MailSave)),
        )
        .route(
            "/v1/inventory/mailbox-reserve/history",
            endpoint!(get, MailHistory),
        )
        .route(
            "/v1/inventory/mailbox-reserve/daily-status",
            endpoint!(get, MailDaily),
        )
        .route(
            "/v1/inventory/mailbox-reserve/sync",
            endpoint!(post, MailSync),
        )
        .route(
            "/v1/inventory/mailbox-reserve/claim",
            endpoint!(post, MailClaim),
        )
        .route(
            "/v1/inventory/draw-resources",
            endpoint!(get, DrawContext).merge(endpoint!(post, Draw)),
        )
        .route("/v1/inventory/catalog", endpoint!(get, Catalog))
        .route("/v1/inventory/catalog/icons/{id}/{image}", get(icon))
        .route(
            "/v1/admin/item-catalog",
            endpoint!(get, Admin).merge(endpoint!(post, Create)),
        )
        .route("/v1/admin/item-catalog/image-hosts", endpoint!(get, ImageHosts))
        .route("/v1/admin/item-catalog/{id}", endpoint!(put, Update))
        .with_state(app)
}
pub(crate) fn failure(e: Error) -> Response {
    (
        StatusCode::from_u16(e.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        Json(e.body()),
    )
        .into_response()
}
async fn icon(
    State((store, _)): State<App>,
    Path((id, image)): Path<(String, String)>,
) -> Response {
    let Some(rev) = image.strip_suffix(".png").filter(|s| !s.is_empty()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match store.icon(&id, rev).await {
        Ok(Some(bytes)) => (
            [
                (header::CONTENT_TYPE, "image/png"),
                (header::CACHE_CONTROL, "max-age=86400, public"),
            ],
            bytes,
        )
            .into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => failure(e),
    }
}
pub(crate) fn parse(bytes: &[u8]) -> Result<Value> {
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Err(invalid());
    }
    serde_json::from_slice(bytes)
        .map_err(|_| err(400, "invalid_json", "Request body is not valid JSON"))
}
async fn handle(
    (store, auth): App,
    op: Op,
    mut path: HashMap<String, String>,
    req: Request,
) -> Result<Response> {
    let etag = op == Catalog && req.method() == "GET";
    let tags = req
        .headers()
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .collect::<Vec<_>>()
        .join(",");
    let user = req
        .extensions()
        .get::<Authenticated>()
        .map(|p| p.user_id().to_owned())
        .unwrap_or_default();
    let mut query = HashMap::<String, String>::new();
    let mut items = vec![];
    for (k, v) in url::form_urlencoded::parse(req.uri().query().unwrap_or_default().as_bytes()) {
        if k == "item" {
            items.push(v.into_owned());
            continue;
        }
        if matches!(
            k.as_ref(),
            "limit"
                | "details"
                | "include_total"
                | "expected_count"
                | "from"
                | "to"
                | "from_date"
                | "to_date"
        ) {
            query.entry(k.into_owned()).or_insert(v.into_owned());
        } else {
            query
                .entry(k.into_owned())
                .and_modify(|s| {
                    s.push(',');
                    s.push_str(&v)
                })
                .or_insert(v.into_owned());
        }
    }
    if items.len() == 1 {
        items = items[0].split(',').map(|s| s.trim().to_owned()).collect()
    }
    if op.mailbox() && !query.contains_key("account_id") {
        return Err(schema("Missing query parameter: account_id"));
    }
    let mut file = None;
    let body = match op {
        Create | Update => {
            let parts = &req.extensions().get::<Parts>().ok_or_else(invalid)?.0;
            let item = parts
                .iter()
                .find(|p| p.name.as_deref() == Some("item"))
                .ok_or_else(|| schema("Missing request part: item"))?;
            if !item.content_type.as_deref().is_some_and(|s| {
                s.split(';')
                    .next()
                    .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/json"))
            }) {
                return Err(invalid());
            }
            file = parts
                .iter()
                .find(|p| p.name.as_deref() == Some("file"))
                .map(|p| p.bytes.to_vec());
            parse(&item.bytes)?
        }
        Import | Preview | Annotate | Correct | CorrectRewards | Draw | MailSave | MailClaim => {
            if !strict::json_media(
                req.headers(),
                matches!(op, Draw | Correct | CorrectRewards | MailSave | MailClaim),
            ) {
                return Err(err(
                    415,
                    "unsupported_media_type",
                    "Content type is not supported",
                ));
            }
            let bytes = axum::body::to_bytes(req.into_body(), 32 * 1024 * 1024)
                .await
                .map_err(|_| err(413, "payload_too_large", "Request body too large"))?;
            parse(&bytes)?
        }
        _ => Value::Null,
    };
    let id = path
        .remove("recordId")
        .or_else(|| path.remove("agentId"))
        .or_else(|| path.remove("id"))
        .unwrap_or_default();
    let c = Command {
        op,
        user,
        id,
        entry: path.remove("entryId").unwrap_or_default(),
        query,
        items,
        body,
        file,
    };
    let result = execute(store.as_ref(), &auth, c).await?;
    if op == Export {
        return Ok(Json(result).into_response());
    }
    if etag {
        return Ok(crate::catalogs::public_response(
            ApiResult::success(result),
            &tags,
        ));
    }
    let mut response = Json(ApiResult::success(result)).into_response();
    if op.mailbox() || matches!(op, Draw | DrawContext) {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            header::HeaderValue::from_static("no-store"),
        );
    }
    Ok(response)
}
