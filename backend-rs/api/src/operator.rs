use crate::{error::ApiError, limits::Parts, security::Authenticated, strict, wire::ApiResult};
use axum::{
    Json, Router,
    extract::{Path, Request, State},
    http::{Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};
use yuanhub_application::{
    admin::Authorization,
    operator::{self, Command, Error, Op::*, Store, invalid},
};
type App = (Arc<dyn Store>, Arc<Authorization>);
pub(super) mod training;
mod panels;
mod inference;
pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    use operator::Image::*;
    macro_rules! route {
        ($method:ident,$op:expr) => {
            $method(
                |State(app): State<App>,
                 Path(path): Path<HashMap<String, String>>,
                 req: Request| async move { handle(app, $op, path, req).await },
            )
        };
    }
    Router::new().merge(panels::routes()).merge(inference::routes())
        .route("/v1/operator/catalog", route!(get, Public))
        .route(
            "/v1/admin/operator-catalog",
            route!(get, Admin).merge(route!(post, Create)),
        )
        .route(
            "/v1/admin/operator-catalog/{operatorId}",
            route!(put, Update).merge(route!(delete, Delete)),
        )
        .route(
            "/v1/admin/operator-catalog/{operatorId}/avatar",
            route!(put, Image(Avatar)).merge(route!(delete, Image(Avatar))),
        )
        .route(
            "/v1/admin/operator-catalog/{operatorId}/portrait",
            route!(put, Image(Portrait)).merge(route!(delete, Image(Portrait))),
        )
        .route(
            "/v1/admin/operator-catalog/{operatorId}/xinzhi",
            route!(put, Image(Xinzhi)).merge(route!(delete, Image(Xinzhi))),
        )
        .route(
            "/v1/admin/operator-catalog/portrait/preview",
            route!(post, Preview),
        )
        .route("/v1/operator/current", route!(get, Current))
        .route("/v1/operator/import", route!(post, Import))
        .route("/v1/operator/import/preview", route!(post, ImportPreview))
        .route(
            "/v1/operator/scan-reviews",
            route!(get, Reviews).merge(route!(delete, CloseReview)),
        )
        .route("/v1/operator/records", route!(get, Records))
        .route(
            "/v1/operator/records/{recordId}",
            route!(delete, DeleteRecord),
        )
        .route("/v1/operator/export", route!(get, Export))
        .route(
            "/v1/operator/current/{operatorId}",
            route!(patch, Patch).merge(route!(delete, Orphan)),
        )
        .route("/v1/operator/annotations", route!(get, Annotations))
        .route(
            "/v1/operator/annotations/{operatorId}",
            route!(put, Annotate),
        )
        .route(
            "/v1/operator/organization",
            route!(get, Organization).merge(route!(put, SaveOrganization)),
        )
        .route("/v1/operator/relationships/catalog", route!(get, Rules))
        .route(
            "/v1/operator/relationships",
            route!(get, Relationships).merge(route!(patch, ChangeRelationships)),
        )
        .route(
            "/v1/operator/{operatorId}/milestones",
            route!(get, Milestones).merge(route!(put, SaveMilestones)),
        )
        .route("/v1/operator/growth-targets", route!(get, GrowthTargets))
        .route(
            "/v1/operator/growth-targets/{operatorId}",
            route!(put, PutGrowth).merge(route!(delete, DeleteGrowth)),
        )
        .route(
            "/v1/operator/heart-pickups",
            route!(get, HeartPickups).merge(route!(put, PutHeartPickup)),
        )
        .route("/v1/operator/heart-targets", route!(get, HeartTargets))
        .route(
            "/v1/operator/heart-targets/{operatorId}",
            route!(put, PutHeart).merge(route!(delete, DeleteHeart)),
        )
        .route("/v1/operator/resets", route!(get, ResetHistory))
        .route(
            "/v1/operator/upgrades/preview",
            route!(post, UpgradePreview),
        )
        .route(
            "/v1/operator/upgrades/execute",
            route!(post, UpgradeExecute),
        )
        .route(
            "/v1/operator/upgrades/{id}/undo-preview",
            route!(post, UpgradeUndoPreview),
        )
        .route("/v1/operator/upgrades/{id}/undo", route!(post, UpgradeUndo))
        .route("/v1/operator/resets/preview", route!(post, ResetPreview))
        .route("/v1/operator/resets/execute", route!(post, ResetExecute))
        .route(
            "/v1/operator/resets/{id}/undo-preview",
            route!(post, ResetUndoPreview),
        )
        .route("/v1/operator/resets/{id}/undo", route!(post, ResetUndo))
        .with_state(app)
}
pub(crate) fn failure(Error(status, e): Error, cache: bool) -> Response {
    let mut r=(StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),Json(json!({"error":operator::fields(&e,"code message record_id entry_id operator_id field_path")}))).into_response();
    if cache {
        no_store(&mut r)
    }
    r
}
fn no_store(r: &mut Response) {
    r.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
}
async fn handle(
    (store, auth): App,
    op: operator::Op,
    mut path: HashMap<String, String>,
    req: Request,
) -> std::result::Result<Response, ApiError> {
    let user = req
        .extensions()
        .get::<Authenticated>()
        .map(|p| p.user_id().to_owned())
        .unwrap_or_default();
    let account = if op.admin()
        || op.growth_body()
        || matches!(op, Public | Rules | Import | ImportPreview | Export)
    {
        String::new()
    } else {
        strict::parameter(&req, "account_id")?
    };
    let game = match op {
        Rules | Patch | Milestones | SaveMilestones | ResetHistory | HeartPickups | PutHeartPickup => {
            Some(strict::parameter(&req, "game")?)
        }
        Current | Records => strict::parameter(&req, "game").ok(),
        _ => None,
    };
    let tags = req
        .headers()
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .collect::<Vec<_>>()
        .join(",");
    let etag = op == Public && req.method() == Method::GET;
    let mut c = Command {
        op,
        user,
        account,
        game,
        id: path
            .remove("operatorId")
            .or_else(|| path.remove("recordId"))
            .or_else(|| path.remove("id"))
            .unwrap_or_default(),
        idempotency_key: if matches!(op, UpgradeExecute | ResetExecute) {
            let headers = req
                .headers()
                .get_all("idempotency-key")
                .iter()
                .map(|v| v.to_str().map_err(|_| ApiError::Internal { share: false }))
                .collect::<Result<Vec<_>, _>>()?;
            if headers.is_empty() {
                return Err(ApiError::Internal { share: false });
            }
            Some(headers.join(","))
        } else {
            None
        },
        user_agent: req
            .headers()
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.chars().take(256).collect()),
        file: None,
        body: Value::Null,
    };
    bind_query(&mut c, &req)?;
    if matches!(op, Image(_) | Preview) && req.method() != Method::DELETE {
        let parts = req
            .extensions()
            .get::<Parts>()
            .ok_or(ApiError::BadMultipart)?;
        c.file = Some(
            parts
                .0
                .iter()
                .find(|p| p.name.as_deref() == Some("file") && p.filename.is_some())
                .ok_or_else(|| ApiError::MissingPart("file".into()))?
                .bytes
                .to_vec(),
        );
    } else if op.growth_body()
        || matches!(
            op,
            Create
                | PutGrowth
                | PutHeart | PutHeartPickup
                | Import
                | ImportPreview
                | Update
                | Patch
                | Annotate
                | SaveOrganization
                | ChangeRelationships
                | SaveMilestones
        )
    {
        if !strict::json_media(
            req.headers(),
            !matches!(
                op,
                Annotate
                    | Import
                    | ImportPreview
                    | PutGrowth
                    | PutHeart | PutHeartPickup
                    | UpgradePreview
                    | UpgradeExecute
            ),
        ) {
            return Ok(StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response());
        }
        let bytes = axum::body::to_bytes(req.into_body(), 32 * 1024 * 1024)
            .await
            .map_err(|_| ApiError::UploadTooLarge)?;
        c.body = match serde_json::from_slice::<Value>(&bytes) {
            Ok(v)
                if op.reset()
                    || v.is_object()
                    || matches!(op, ChangeRelationships | SaveMilestones) =>
            {
                v
            }
            _ if op == SaveMilestones => return Err(ApiError::Internal { share: false }),
            _ => return Ok(failure(invalid("Invalid request"), false)),
        };
    }
    if op.growth_body() {
        if op.reset() {
            if let Err(e) = operator::growth::validate_reset(
                &c.body,
                match op {
                    ResetPreview => "preview",
                    ResetExecute => "execute",
                    ResetUndo => "undo",
                    _ => "undo-preview",
                },
            ) {
                return Ok(failure(e, true));
            }
        } else if let Err(e) = operator::growth::bind_upgrade(
            &mut c.body,
            op == UpgradeExecute,
            matches!(op, UpgradeUndoPreview | UpgradeUndo),
        ) {
            return Ok(failure(e, false));
        }
        c.account = operator::s(&c.body["account_id"]).to_owned();
        c.game = c.body["game"].as_str().map(str::to_owned);
    }
    if let Err(e) = operator::authorize(&auth, &c).await {
        return Ok(failure(e, true));
    }
    if op == Preview {
        return Ok(
            match store.preview(c.file.ok_or(ApiError::BadMultipart)?).await {
                Ok(bytes) => (
                    [
                        (header::CONTENT_TYPE, "image/png"),
                        (header::CACHE_CONTROL, "no-store"),
                    ],
                    bytes,
                )
                    .into_response(),
                Err(e) => failure(e, true),
            },
        );
    }
    let warning = op == Export && c.body["version"] == 2;
    let data = match store.execute(c).await {
        Ok(x) if op == Export => {
            let mut response = Json(x).into_response();
            if warning {
                response.headers_mut().insert("x-operator-exchange-warning",header::HeaderValue::from_static("v2 cannot encode independent huaji or level breakthrough (including unknown); use operator v5"));
            }
            return Ok(response);
        }
        Ok(Value::Null) if op == PutGrowth => ApiResult::ok(None, None),
        Ok(x) => ApiResult::success(x),
        // OperatorExceptionHandler's assignableTypes excludes OperatorMilestoneController.
        Err(_) if matches!(op, Milestones | SaveMilestones) => {
            return Err(ApiError::Internal { share: false });
        }
        Err(e) => return Ok(failure(e, true)),
    };
    if op == Public || op.admin() {
        let bytes = operator::catalog::response_bytes(&data)
            .map_err(|_| ApiError::Internal { share: false })?;
        if etag {
            return Ok(crate::catalogs::public_bytes(bytes, &tags));
        }
        return Ok(([(header::CONTENT_TYPE, "application/json")], bytes).into_response());
    }
    let mut r = Json(data).into_response();
    if op.reset()
        || matches!(
            op,
            Rules | Relationships | ChangeRelationships | Milestones | SaveMilestones | HeartPickups | PutHeartPickup
        )
    {
        no_store(&mut r)
    }
    Ok(r)
}

fn bind_query(c: &mut Command, req: &Request) -> std::result::Result<(), ApiError> {
    let param = |name: &str| strict::parameter(req, name).ok();
    let number = |name: &str, default: i32| {
        param(name)
            .filter(|v| !v.is_empty())
            .map_or(Ok(default), |v| {
                v.parse::<i32>()
                    .map_err(|_| ApiError::TypeMismatch(name.into()))
            })
    };
    match c.op {
        DeleteGrowth | DeleteHeart => {
            let rev = strict::parameter(req, "expected_revision")?
                .trim()
                .parse::<i64>()
                .map_err(|_| ApiError::TypeMismatch("expected_revision".into()))?;
            c.body = json!({"expected_revision":rev})
        }
        ResetHistory => {
            c.id = strict::parameter(req, "operator_id")?;
            c.body = json!({"cursor":param("cursor")})
        }
        Export => {
            c.body = json!({"version":number("version",2)?,"scope":param("scope"),"account_id":param("account_id")})
        }
        Records => {
            c.body = json!({"limit":number("limit",50)?,"from":param("from"),"to":param("to"),"cursor":param("cursor")})
        }
        CloseReview => {
            c.id = strict::parameter(req, "operator_id")?;
            c.body = json!({"record_id":strict::parameter(req,"record_id")?});
        }
        _ => {}
    }
    Ok(())
}
