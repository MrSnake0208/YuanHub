use crate::{error::ApiError, security::Authenticated, strict, wire::ApiResult};
use axum::{
    Json, Router,
    extract::{Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use std::sync::Arc;
use yuanhub_application::{admin::Authorization, yearreview::*};
type App = (Arc<dyn Store>, Arc<dyn Statistics>, Arc<Authorization>);
pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    Router::new()
        .route("/v1/year-review", get(handle))
        .with_state(app)
}
async fn handle(
    State((store, stats, auth)): State<App>,
    p: Authenticated,
    req: Request,
) -> Result<Response, ApiError> {
    let id = strict::parameter(&req, "account_id")?;
    let (_, year) = url::form_urlencoded::parse(req.uri().query().unwrap_or_default().as_bytes())
        .find(|(key, _)| key == "year")
        .ok_or_else(|| ApiError::MissingParameter("year".into()))?;
    let raw = year.trim();
    if raw.is_empty() {
        return Err(ApiError::MissingParameter("year".into()));
    }
    let year = raw
        .parse()
        .map_err(|_| ApiError::TypeMismatch("year".into()))?;
    let cache = [(header::CACHE_CONTROL, "no-store")];
    Ok(
        match review(
            &auth,
            store.as_ref(),
            stats.as_ref(),
            p.user_id(),
            &id,
            year,
        )
        .await
        {
            Ok(value) => (cache, Json(ApiResult::success(value))).into_response(),
            Err(Error::Forbidden) => (
                StatusCode::FORBIDDEN,
                cache,
                Json(ApiResult::fail(403, Some("没有该功能的访问权限".into()))),
            )
                .into_response(),
            Err(Error::Year) => {
                return Err(ApiError::ResponseStatus(
                    400,
                    Some("请选择已开始的四位数年份".into()),
                ));
            }
            Err(Error::Missing) => {
                return Err(ApiError::ResponseStatus(404, Some("游戏账号不存在".into())));
            }
            Err(Error::Storage) => return Err(ApiError::Internal { share: false }),
        },
    )
}
