use super::*;
use operator::inference::Action;

pub(super) fn routes() -> Router<App> {
    let mut router = Router::new();
    for action in [Action::Context, Action::Resolve, Action::Preview, Action::Export] {
        router = router.route(
            &format!("/v1/admin/operator-growth/{}", action.name()),
            post(move |State(app): State<App>, user: Authenticated, req: Request| {
                handle_inference(app, user, req, action)
            }),
        );
    }
    router
}

async fn handle_inference(
    (store, auth): App,
    user: Authenticated,
    req: Request,
    action: Action,
) -> Result<Response, ApiError> {
    let body = if action == Action::Context {
        Value::Null
    } else {
        if !strict::json_media(req.headers(), true) && !strict::untyped_empty(&req) {
            return Ok(StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response());
        }
        let bytes = axum::body::to_bytes(req.into_body(), 1024 * 1024)
            .await.map_err(|_| ApiError::UploadTooLarge)?;
        match serde_json::from_slice(&bytes) {
            Ok(value) => value,
            Err(_) => return Ok(failure(invalid("Invalid request"), false)),
        }
    };
    Ok(match operator::infer(store.as_ref(), &auth, user.user_id(), action, body).await {
        Ok(value) => {
            let mut response = Json(ApiResult::success(value)).into_response();
            no_store(&mut response);
            response
        }
        Err(e) => failure(e, true),
    })
}
