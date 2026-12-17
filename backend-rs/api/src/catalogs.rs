use crate::{security::Authenticated, wire::ApiResult};
use axum::{
    Json, Router,
    extract::{MatchedPath, Path, Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::*,
};
use md5::{Digest, Md5};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};
use yuanhub_application::{
    admin::Authorization,
    catalogs::{Op::*, *},
};
type App = (Arc<dyn Store>, Arc<Authorization>);
pub fn routes<S: Clone + Send + Sync + 'static>(
    store: Arc<dyn Store>,
    auth: Arc<Authorization>,
) -> Router<S> {
    Router::new()
        .route("/v1/level/catalog", get(handle))
        .route("/v1/level/catalog/{levelKey}", get(handle))
        .route("/v1/admin/level-catalog", get(handle).post(handle))
        .route("/v1/admin/level-catalog/{levelKey}", put(handle))
        .route("/v1/admin/level-catalog/{levelKey}/archive", post(handle))
        .route("/v1/admin/level-catalog/{levelKey}/restore", post(handle))
        .route("/v1/admin/level-catalog/{levelKey}/history", get(handle))
        .route("/v1/admin/level-catalog/import/preview", post(handle))
        .route("/v1/admin/level-catalog/import/commit", post(handle))
        .route("/v1/admin/level-catalog/export", get(handle))
        .route("/hub/ledger/catalog", get(handle))
        .route("/v1/admin/ledger", get(handle))
        .route("/v1/admin/ledger/packages", post(handle))
        .route("/v1/admin/ledger/packages/{id}", put(handle))
        .route("/v1/admin/ledger/campaigns", post(handle))
        .route("/v1/admin/ledger/campaigns/preview", post(handle))
        .route("/v1/admin/ledger/campaigns/{id}", put(handle))
        .route("/v1/admin/ledger/settings", put(handle))
        .route("/hub/ledger/plan", get(handle).post(handle))
        .route(
            "/hub/ledger/plan/{id}",
            get(handle).put(handle).delete(handle),
        )
        .route("/hub/ledger/purchases", get(handle).put(handle))
        .route("/v1/redeem-codes", get(handle))
        .route(
            "/v1/redeem-codes/{id}/redemption",
            put(handle).delete(handle),
        )
        .route("/v1/admin/redeem-codes", get(handle).post(handle))
        .route("/v1/admin/redeem-codes/batch/preview", post(handle))
        .route("/v1/admin/redeem-codes/batch", post(handle))
        .route("/v1/admin/redeem-codes/{id}", put(handle))
        .route("/v1/admin/redeem-codes/{id}/enabled", put(handle))
        .with_state((store, auth))
}
fn operation(path: &str, method: &str) -> Option<Op> {
    Some(match (path, method) {
        ("/v1/level/catalog", "GET" | "HEAD") => Levels,
        ("/v1/level/catalog/{levelKey}", "GET" | "HEAD") => Level,
        ("/v1/admin/level-catalog", "GET" | "HEAD") => AdminLevels,
        ("/v1/admin/level-catalog", "POST") => CreateLevel,
        ("/v1/admin/level-catalog/{levelKey}", "PUT") => UpdateLevel,
        ("/v1/admin/level-catalog/{levelKey}/archive", "POST") => Archive,
        ("/v1/admin/level-catalog/{levelKey}/restore", "POST") => Restore,
        ("/v1/admin/level-catalog/{levelKey}/history", "GET" | "HEAD") => History,
        ("/v1/admin/level-catalog/import/preview", "POST") => PreviewImport,
        ("/v1/admin/level-catalog/import/commit", "POST") => CommitImport,
        ("/v1/admin/level-catalog/export", "GET" | "HEAD") => Export,
        ("/hub/ledger/catalog", "GET" | "HEAD") => Catalog,
        ("/v1/admin/ledger", "GET" | "HEAD") => AdminCatalog,
        ("/v1/admin/ledger/packages", "POST") => CreatePackage,
        ("/v1/admin/ledger/packages/{id}", "PUT") => UpdatePackage,
        ("/v1/admin/ledger/campaigns", "POST") => CreateCampaign,
        ("/v1/admin/ledger/campaigns/preview", "POST") => PreviewCampaign,
        ("/v1/admin/ledger/campaigns/{id}", "PUT") => UpdateCampaign,
        ("/v1/admin/ledger/settings", "PUT") => Settings,
        ("/hub/ledger/plan", "GET" | "HEAD") => Plans,
        ("/hub/ledger/plan", "POST") => CreatePlan,
        ("/hub/ledger/plan/{id}", "GET" | "HEAD") => Plan,
        ("/hub/ledger/plan/{id}", "PUT") => UpdatePlan,
        ("/hub/ledger/plan/{id}", "DELETE") => DeletePlan,
        ("/hub/ledger/purchases", "GET" | "HEAD") => Purchases,
        ("/hub/ledger/purchases", "PUT") => SetQuantity,
        ("/v1/redeem-codes", "GET" | "HEAD") => Codes,
        ("/v1/redeem-codes/{id}/redemption", "PUT") => Mark,
        ("/v1/redeem-codes/{id}/redemption", "DELETE") => Unmark,
        ("/v1/admin/redeem-codes", "GET" | "HEAD") => AdminCodes,
        ("/v1/admin/redeem-codes", "POST") => CreateCode,
        ("/v1/admin/redeem-codes/batch/preview", "POST") => PreviewCodes,
        ("/v1/admin/redeem-codes/batch", "POST") => BatchCodes,
        ("/v1/admin/redeem-codes/{id}", "PUT") => UpdateCode,
        ("/v1/admin/redeem-codes/{id}/enabled", "PUT") => Enable,
        _ => return None,
    })
}
pub fn registered(path: &str) -> bool {
    ["GET", "PUT", "POST", "DELETE"]
        .iter()
        .any(|m| operation(path, m).is_some())
}
fn failure(op: Op, Error(status, e): Error) -> Response {
    let http = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let fail = Json(ApiResult::fail(
        status.into(),
        Some(s(&e["message"]).into()),
    ));
    if e["code"] == "type_mismatch" {
        return fail.into_response();
    }
    match op {
        Plans | Plan | CreatePlan | DeletePlan | UpdatePlan | Purchases | SetQuantity => {
            fail.into_response()
        }
        Catalog | AdminCatalog | CreatePackage | UpdatePackage | CreateCampaign
        | UpdateCampaign | PreviewCampaign | Settings => (http, fail).into_response(),
        Codes | AdminCodes | Mark | Unmark | CreateCode | UpdateCode | PreviewCodes
        | BatchCodes | Enable => (
            http,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({"error":e})),
        )
            .into_response(),
        _ => (http, Json(json!({"error":e}))).into_response(),
    }
}
fn tag(bytes: &[u8]) -> String {
    format!("W/\"0{}\"", md5_hex(bytes))
}
fn md5_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut h = String::new();
    for b in Md5::digest(bytes) {
        let _ = write!(h, "{b:02x}");
    }
    h
}
async fn handle(
    State((store, auth)): State<App>,
    path: MatchedPath,
    p: Option<Authenticated>,
    Path(params): Path<HashMap<String, String>>,
    req: Request,
) -> Response {
    let Some(op) = operation(path.as_str(), req.method().as_str()) else {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    };
    let mut query = HashMap::<String, String>::new();
    for (k, v) in url::form_urlencoded::parse(req.uri().query().unwrap_or_default().as_bytes()) {
        query
            .entry(k.into_owned())
            .and_modify(|x| {
                x.push(',');
                x.push_str(&v)
            })
            .or_insert(v.into_owned());
    }
    let etag = op == Levels && req.method() == "GET";
    let tags = req
        .headers()
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .collect::<Vec<_>>()
        .join(",");
    let body = if matches!(req.method().as_str(), "POST" | "PUT") && op != Mark {
        let optional = matches!(op, Archive | Restore);
        let media = crate::strict::json_media(
            req.headers(),
            !matches!(
                op,
                CreateLevel
                    | UpdateLevel
                    | PreviewImport
                    | CommitImport
                    | CreateCode
                    | UpdateCode
                    | Enable
                    | BatchCodes
                    | PreviewCodes
            ),
        );
        let Ok(bytes) = axum::body::to_bytes(req.into_body(), 16 * 1024 * 1024).await else {
            return StatusCode::PAYLOAD_TOO_LARGE.into_response();
        };
        if optional && bytes.is_empty() {
            Value::Null
        } else if !media {
            return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
        } else {
            match serde_json::from_slice::<Value>(&bytes) {
                Ok(v)
                    if matches!(op, CreateLevel | UpdateLevel | Archive | Restore)
                        && !v.is_object()
                        && !(optional && v.is_null()) =>
                {
                    return failure(op, invalid("Invalid request"));
                }
                Ok(v) if optional || !v.is_null() => v,
                _ => {
                    return failure(
                        op,
                        invalid(
                            if matches!(
                                op,
                                CreateCode | UpdateCode | Enable | BatchCodes | PreviewCodes
                            ) {
                                "请求字段或类型不符合兑换码要求"
                            } else {
                                "JSON字段或类型不正确"
                            },
                        ),
                    );
                }
            }
        }
    } else {
        Value::Null
    };
    let c = Command {
        op,
        actor: p.map(|p| p.user_id().to_owned()).unwrap_or_default(),
        id: params.into_values().next().unwrap_or_default(),
        query,
        body,
    };
    match execute(store.as_ref(), &auth, c).await {
        Err(e) => failure(op, e),
        Ok(v) => {
            let data = ApiResult::success(v);
            if etag {
                let Ok(bytes) = serde_json::to_vec(&data) else {
                    return StatusCode::INTERNAL_SERVER_ERROR.into_response();
                };
                let weak = tag(&bytes);
                let unchanged = tags
                    .split(',')
                    .map(str::trim)
                    .any(|t| t == "*" || t == weak || t == &weak[2..]);
                let headers = [
                    (header::CACHE_CONTROL, "public, max-age=300"),
                    (header::ETAG, &weak),
                ];
                if unchanged {
                    return (StatusCode::NOT_MODIFIED, headers).into_response();
                }
                return (headers, [(header::CONTENT_TYPE, "application/json")], bytes)
                    .into_response();
            }
            if matches!(op, Catalog | AdminCatalog | Purchases | Codes | AdminCodes) {
                return ([(header::CACHE_CONTROL, "no-store")], Json(data)).into_response();
            }
            Json(data).into_response()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weak_etag() {
        assert_eq!(tag(b"abc"), "W/\"0900150983cd24fb0d6963f7d28e17f72\"");
    }
}
