use super::*;
use operator::{
    Contribution, Screenshot,
    contribution::{self, Action},
    panel,
};
pub(super) fn routes() -> Router<App> {
    macro_rules! panel {
        ($action:ident) => {
            post(
                |State((store, _)): State<App>, p: Authenticated, req: Request| async move {
                    if !strict::json_media(req.headers(), false) {
                        return Ok::<_, ApiError>(
                            StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response(),
                        );
                    }
                    let bytes = axum::body::to_bytes(req.into_body(), 1024 * 1024)
                        .await
                        .map_err(|_| ApiError::UploadTooLarge)?;
                    let body = match serde_json::from_slice(&bytes) {
                        Ok(v) => v,
                        Err(_) => return Ok(failure(invalid("Invalid request"), false)),
                    };
                    let r = match panel::Request::parse(panel::Action::$action, body) {
                        Ok(r) => r,
                        Err(e) => return Ok(failure(e, true)),
                    };
                    Ok(match store.panel(p.user_id(), r).await {
                        Ok(v) => Json(ApiResult::success(v)).into_response(),
                        Err(e) => failure(e, true),
                    })
                },
            )
        };
    }
    macro_rules! route {
        ($method:ident,$action:ident) => {
            $method(
                |State(app): State<App>,
                 p: Authenticated,
                 Path(path): Path<HashMap<String, String>>,
                 req: Request| async move {
                    handle_contribution(app, p, path, Action::$action, req).await
                },
            )
        };
    }
    Router::new()
        .route("/v1/operator/panel/preview", panel!(Preview))
        .route("/v1/operator/panel/current", panel!(Current))
        .route("/v1/operator/panel/garrison-options", panel!(Garrison))
        .route("/v1/operator/panel-contribution", route!(get, Overview))
        .route(
            "/v1/operator/panel-contribution/window",
            route!(get, Window),
        )
        .route(
            "/v1/operator/panel-contribution/submissions",
            route!(get, Mine).merge(route!(post, Submit)),
        )
        .route(
            "/v1/operator/panel-contribution/submissions/uploads",
            route!(post, Uploads),
        )
        .route(
            "/v1/operator/panel-contribution/submissions/direct",
            route!(post, Direct),
        )
        .route(
            "/v1/operator/panel-contribution/submissions/{id}/withdraw",
            route!(post, Withdraw),
        )
        .route(
            "/v1/operator/panel-contribution/admin/reviews",
            route!(get, Reviews),
        )
        .route(
            "/v1/operator/panel-contribution/admin/reviews/{id}",
            route!(put, Review),
        )
        .route(
            "/v1/operator/panel-contribution/reviews/{id}/reference",
            route!(post, Reference),
        )
        .route(
            "/v1/operator/panel-contribution/admin/config",
            route!(put, Configure),
        )
        .route(
            "/v1/operator/panel-contribution/admin/progress",
            route!(put, Progress),
        )
}
async fn handle_contribution(
    (store, auth): App,
    p: Authenticated,
    mut path: HashMap<String, String>,
    action: Action,
    req: Request,
) -> std::result::Result<Response, ApiError> {
    use Action::*;
    let mut files = vec![];
    let page = if matches!(action, Mine | Reviews) {
        let raw = strict::parameter(&req, "page").unwrap_or_default();
        if raw.is_empty() {
            0
        } else {
            raw.trim()
                .parse()
                .map_err(|_| ApiError::TypeMismatch("page".into()))?
        }
    } else {
        0
    };
    let malformed = || ApiError::Internal { share: false };
    let body = match action {
        Submit => {
            let Some(parts) = req.extensions().get::<Parts>() else {
                return Ok(StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response());
            };
            let part = parts
                .0
                .iter()
                .find(|part| part.name.as_deref() == Some("submission"))
                .ok_or_else(|| ApiError::MissingPart("submission".into()))?;
            let mut headers = axum::http::HeaderMap::new();
            if let Some(v) = part.content_type.as_ref().and_then(|v| v.parse().ok()) {
                headers.insert(header::CONTENT_TYPE, v);
            }
            if !strict::json_media(&headers, true) {
                return Ok(StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response());
            }
            for part in parts
                .0
                .iter()
                .filter(|p| p.name.as_deref() == Some("images") && p.filename.is_some())
            {
                files.push(Screenshot {
                    name: part.filename.clone().unwrap_or_default(),
                    mime: part.content_type.clone().unwrap_or_default(),
                    bytes: part.bytes.to_vec(),
                });
            }
            serde_json::from_slice(&part.bytes).map_err(|_| malformed())?
        }
        Direct | Uploads | Review | Reference | Configure | Progress => {
            if !strict::json_media(req.headers(), !matches!(action, Direct | Uploads)) {
                return Ok(StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response());
            }
            strict::object(req).await?
        }
        _ => Value::Null,
    };
    let c = Contribution {
        user: p.user_id().to_owned(),
        action,
        page,
        files,
        manager: false,
        id: path.remove("id").unwrap_or_default(),
        body: contribution::bind(action, body).ok_or_else(malformed)?,
    };
    match operator::contribute(store.as_ref(), &auth, c).await {
        Ok(v) if v.is_null() => Ok(Json(ApiResult::<Value>::ok(None, None)).into_response()),
        Ok(v) => Ok(Json(ApiResult::success(v)).into_response()),
        Err(Error(_, v)) if v["code"] == "service_unavailable" => Err(malformed()),
        Err(Error(status, v)) => Err(ApiError::Business(
            status.into(),
            v["message"].as_str().map(String::from),
        )),
    }
}
