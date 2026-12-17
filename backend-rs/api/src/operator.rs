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
    Router::new()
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
        .with_state(app)
}
fn failure(Error(status, e): Error, cache: bool) -> Response {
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
    let account = if op.admin() || matches!(op, Public | Rules) {
        String::new()
    } else {
        strict::parameter(&req, "account_id")?
    };
    let game = match op {
        Rules | Patch | Milestones | SaveMilestones => Some(strict::parameter(&req, "game")?),
        Current => strict::parameter(&req, "game").ok(),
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
        id: path.remove("operatorId").unwrap_or_default(),
        file: None,
        body: Value::Null,
    };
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
    } else if matches!(
        op,
        Create
            | Update
            | Patch
            | Annotate
            | SaveOrganization
            | ChangeRelationships
            | SaveMilestones
    ) {
        if !strict::json_media(req.headers(), op != Annotate) {
            return Ok(StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response());
        }
        let bytes = axum::body::to_bytes(req.into_body(), 32 * 1024 * 1024)
            .await
            .map_err(|_| ApiError::UploadTooLarge)?;
        c.body = match serde_json::from_slice::<Value>(&bytes) {
            Ok(v) if v.is_object() || matches!(op, ChangeRelationships | SaveMilestones) => v,
            _ if op == SaveMilestones => return Err(ApiError::Internal { share: false }),
            _ => return Ok(failure(invalid("Invalid request"), false)),
        };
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
    let data = match store.execute(c).await {
        Ok(x) => ApiResult::success(x),
        // OperatorExceptionHandler's assignableTypes excludes OperatorMilestoneController.
        Err(_) if matches!(op, Milestones | SaveMilestones) => {
            return Err(ApiError::Internal { share: false });
        }
        Err(e) => return Ok(failure(e, true)),
    };
    if etag {
        return Ok(crate::catalogs::public_response(data, &tags));
    }
    let mut r = Json(data).into_response();
    if matches!(
        op,
        Rules | Relationships | ChangeRelationships | Milestones | SaveMilestones
    ) {
        no_store(&mut r)
    }
    Ok(r)
}
