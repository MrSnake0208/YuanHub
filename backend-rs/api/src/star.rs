use crate::{error::ApiError, security::Authenticated, strict, wire::ApiResult};
use axum::{
    Json, Router,
    extract::{Path, Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, patch, post, put},
};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};
use yuanhub_application::{
    account,
    features::Value as Flag,
    star::{Op::*, *},
};
type App = (Arc<dyn Store>, Arc<account::Service>);
pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    macro_rules! route {
        ($method:ident,$op:ident) => {
            $method(
                |State(app): State<App>,
                 Path(path): Path<HashMap<String, String>>,
                 p: Option<Authenticated>,
                 req: Request| async move {
                    match handle(app, $op, path, p, req).await {
                        Ok(r) => r,
                        Err(e) => e.into_response(),
                    }
                },
            )
        };
    }
    Router::new()
        .route(
            "/v1/star-state/current",
            route!(get, Current).merge(route!(patch, Patch)),
        )
        .route("/v1/star-state/rebuild", route!(post, Rebuild))
        .route("/v1/star-state/recovery-points", route!(get, Points))
        .route(
            "/v1/star-state/recovery-points/{pointId}/restore",
            route!(post, Restore),
        )
        .route(
            "/v1/star-loadout/current",
            route!(get, Loadout).merge(route!(put, PutLoadout)),
        )
        .route(
            "/v1/star-loadout-presets/current",
            route!(get, Presets).merge(route!(put, PutPresets)),
        )
        .route("/v1/star-state/completion-context", route!(get, Context))
        .route("/v1/star-state/completions", route!(post, Complete))
        .route(
            "/v1/star-state/completions/{operationId}",
            route!(get, Receipt),
        )
        .route("/v1/star/inventory-sync/preview", route!(post, Preview))
        .route("/v1/star/inventory-sync", route!(post, Import))
        .route(
            "/v1/star-state/plan-inheritance/pending",
            route!(get, Pending),
        )
        .route(
            "/v1/star-state/plan-inheritance/confirm",
            route!(post, Confirm),
        )
        .route(
            "/v1/star-state/plan-inheritance/discard",
            route!(post, Discard),
        )
        .route("/open-api/star/inventory-sync", route!(post, FullSync))
        .route("/open-api/star/inventory-sync/scoped", route!(post, Scoped))
        .route(
            "/open-api/star/inventory-sync/{scanId}",
            route!(get, Status),
        )
        .route("/open-api/star/inventory", route!(get, Read))
        .route("/open-api/star/inventory/ops", route!(post, Ops))
        .with_state(app)
}
fn failure(e: Error) -> Response {
    let Error(status, detail) = if e.1["code"] == "service_unavailable" {
        err(500, "internal_error", "Unexpected server error")
    } else {
        e
    };
    (
        StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        Json(json!({"error":detail})),
    )
        .into_response()
}
async fn handle(
    (store, app): App,
    op: Op,
    path: HashMap<String, String>,
    p: Option<Authenticated>,
    req: Request,
) -> std::result::Result<Response, ApiError> {
    let query = if op.scope().is_none() && !matches!(op, Complete | Presets | PutPresets) {
        let Ok(a) = strict::parameter(&req, "account_id") else {
            return Ok(failure(err(
                422,
                "schema_validation_failed",
                "Missing query parameter: account_id",
            )));
        };
        a
    } else {
        String::new()
    };
    let header = req.headers().get(header::AUTHORIZATION).cloned();
    let body = if op.reads() {
        Value::Null
    } else {
        if !strict::json_media(
            req.headers(),
            matches!(op, Import | Preview | Confirm | Discard),
        ) {
            if op.scope().is_some() && strict::untyped_empty(&req) {
                return Err(ApiError::Internal { share: false });
            }
            return Ok(StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response());
        }
        let bytes = axum::body::to_bytes(req.into_body(), 32 * 1024 * 1024)
            .await
            .map_err(|_| ApiError::UploadTooLarge)?;
        match serde_json::from_slice::<Value>(&bytes) {
            Ok(v) if !v.is_null() => v,
            Ok(_) => return Ok(failure(op.schema())),
            Err(_) if bytes.trim_ascii().is_empty() => return Ok(failure(op.schema())),
            Err(_) => {
                return Ok(failure(err(
                    400,
                    "invalid_json",
                    "Request body is not valid JSON",
                )));
            }
        }
    };
    let (user, account) = if let Some(scope) = op.scope() {
        let secret = header
            .as_ref()
            .and_then(|h| h.to_str().ok())
            .and_then(|h| h.strip_prefix("Bearer "))
            .unwrap_or("")
            .trim();
        let (u, a) = match store.connection(secret, scope).await {
            Ok(x) => x,
            Err(e) => return Ok(failure(e)),
        };
        match app.beta.require_access(&u).await {
            Err(yuanhub_application::beta::Error::Business(401, _)) if matches!(op, Read | Ops) => {
                return Ok(failure(err(
                    401,
                    "unauthorized",
                    "API token owner is inactive",
                )));
            }
            other => other?,
        }
        let feature = |k: &'static str| {
            if app.system.features.public.features.get(k) == Some(&Flag::Flag(true)) {
                Ok(())
            } else {
                Err(ApiError::FeatureDisabled(Some(k)))
            }
        };
        feature("thirdPartyConnections")?;
        app.users.require_account(&u, Some("tools")).await?;
        if let Err(e) = store.bound(&u, &a).await {
            return Ok(failure(e));
        }
        feature("syncDownload")?;
        if op != Read {
            feature("dataSync")?
        }
        (u, a)
    } else {
        let a = if op == Complete {
            let Some(a) = body["account_id"].as_str() else {
                return Ok(failure(op.schema()));
            };
            a.to_owned()
        } else {
            query
        };
        (p.ok_or(ApiError::Unauthorized)?.user_id().to_owned(), a)
    };
    let id = path.into_values().next().unwrap_or_default();
    Ok(
        match store
            .execute(Command {
                op,
                user,
                account,
                id,
                body,
            })
            .await
        {
            Ok(v) => Json(ApiResult::ok(None, (!v.is_null()).then_some(v))).into_response(),
            Err(e) => failure(e),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn open_scopes_do_not_substitute_for_each_other_or_web_sessions() {
        assert_eq!(FullSync.scope(), Some(30003));
        assert_eq!(Scoped.scope(), Status.scope());
        assert_eq!(Read.scope(), Some(30004));
        assert_eq!(Ops.scope(), Some(30005));
        for op in [
            Import, Preview, Complete, Patch, Confirm, Discard, PutLoadout, PutPresets,
        ] {
            assert_eq!(op.scope(), None);
            assert!(!op.reads());
        }
    }
}
