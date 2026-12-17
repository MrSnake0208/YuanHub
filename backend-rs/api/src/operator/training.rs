use super::*;
use yuanhub_application::{
    consent::Service,
    features::Value as Flag,
    operator::{
        Training,
        training::{
            Action::{self, *},
            run,
        },
    },
    system::System,
};
type StateData = (Arc<dyn Store>, Arc<Service>, Arc<System>);
pub(crate) fn routes<S: Clone + Send + Sync + 'static>(state: StateData) -> Router<S> {
    macro_rules! bind {
        ($m:ident,$a:ident) => {
            $m(
                |State(app): State<StateData>,
                 Path(path): Path<HashMap<String, String>>,
                 req: Request| async move { request(app, $a, path, req).await },
            )
        };
    }
    Router::new()
        .route(
            "/v1/operator/training-workspace",
            bind!(get, Workspace).merge(bind!(put, SaveWorkspace)),
        )
        .route(
            "/v1/operator/training-workspace/import-local",
            bind!(post, ImportLocal),
        )
        .route(
            "/v1/operator/training-plans/{planId}/stamina-schedule",
            bind!(get, Schedule).merge(bind!(put, SaveSchedule)),
        )
        .route(
            "/v1/operator/training-plans/{planId}/lifecycle",
            bind!(post, Transition),
        )
        .route(
            "/v1/operator/training-plans/{planId}/members/{operatorId}/remove",
            bind!(post, Remove),
        )
        .route(
            "/v1/operator/reserve-workspace",
            bind!(get, Reserve).merge(bind!(put, SaveReserve)),
        )
        .route(
            "/v1/operator/custom-spend-templates",
            bind!(get, Templates).merge(bind!(put, SaveTemplates)),
        )
        .route(
            "/v1/operator/training-plans/{planId}/daily-tasks",
            bind!(get, Daily).merge(bind!(put, Adopt)),
        )
        .route(
            "/v1/operator/training-plans/{planId}/daily-tasks/reserve",
            bind!(put, Supplement),
        )
        .route(
            "/v1/operator/training-plans/{planId}/daily-tasks/{entryId}",
            bind!(put, Complete),
        )
        .route(
            "/v1/operator/training-run",
            bind!(get, Run)
                .merge(bind!(put, Replace))
                .merge(bind!(delete, Cancel)),
        )
        .route(
            "/v1/operator/training-run/review-accounts",
            bind!(get, Review),
        )
        .route(
            "/v1/operator/training-run/batches/{execution_id}/resolve",
            bind!(post, Resolve),
        )
        .with_state(state)
}
async fn request(
    (store, consent, system): StateData,
    action: Action,
    mut path: HashMap<String, String>,
    req: Request,
) -> Result<Response, ApiError> {
    let user = req
        .extensions()
        .get::<Authenticated>()
        .ok_or(ApiError::Unauthorized)?
        .user_id()
        .to_owned();
    let account = if matches!(action, Review | Templates | SaveTemplates) {
        String::new()
    } else {
        strict::parameter(&req, "account_id")?
    };
    let date = if action.daily() {
        strict::parameter(&req, "date")?
    } else {
        String::new()
    };
    let plan = path.remove("planId").unwrap_or_default();
    let id = path
        .remove("entryId")
        .or_else(|| path.remove("execution_id"))
        .or_else(|| path.remove("operatorId"))
        .unwrap_or_default();
    let body = if action.writes() && action != Cancel {
        if !strict::json_media(req.headers(), true) {
            return Ok(StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response());
        }
        let bytes = axum::body::to_bytes(req.into_body(), 32 * 1024 * 1024)
            .await
            .map_err(|_| ApiError::UploadTooLarge)?;
        match serde_json::from_slice::<Value>(&bytes) {
            Ok(v) if v.is_object() || action.daily() || action.execution() => v,
            _ => return Ok(failure(invalid("Invalid request"), false)),
        }
    } else {
        Value::Null
    };
    if action == Replace {
        for k in ["taskExecution", "thirdPartyConnections"] {
            if system.features.public.features.get(k) != Some(&Flag::Flag(true)) {
                return Err(ApiError::FeatureDisabled(Some(k)));
            }
        }
        consent.require_account(&user, Some("tools")).await?;
    }
    let mut data = match store
        .training(Training {
            action,
            user: user.clone(),
            account,
            plan,
            date,
            id,
            body,
        })
        .await
    {
        Ok(x) => x,
        Err(Error(code, e)) if e["code"] == "connection_binding" => {
            return Ok(Json(ApiResult::fail(
                i32::from(code),
                e["message"].as_str().map(str::to_owned),
            ))
            .into_response());
        }
        Err(e) => return Ok(failure(e, true)),
    };
    if action.execution() {
        let status = consent.status(&user).await?;
        if status.restricted || status.review.iter().any(|k| k == "tools") {
            data["run"] = run::visible(&data["run"], true);
        }
    }
    let mut response = Json(ApiResult::success(data)).into_response();
    no_store(&mut response);
    Ok(response)
}
