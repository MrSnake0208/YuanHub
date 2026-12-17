use crate::{error::ApiError, security::Authenticated, user::{Body,field,parse}, wire::ApiResult};
use axum::{Json,Router,extract::{Path,State},routing::get};
use std::sync::Arc;
use yuanhub_application::post::{Error,Post,Service};

type App = Arc<Service>;
type Reply<T> = Result<Json<ApiResult<T>>, ApiError>;

pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    Router::new().route("/hub/post",get(list).post(create))
        .route("/hub/post/{id}",get(detail))
        .route("/hub/post/user/{userId}",get(by_user)).with_state(app)
}

impl From<Error> for ApiError {
    fn from(e: Error) -> Self {
        match e {
            Error::Disabled => Self::FeatureDisabled(None),
            Error::Invalid(m) => Self::Validation(m.into()),
            Error::Missing(id) => Self::Business(404,Some(format!("帖子不存在: {id}"))),
            Error::Storage => Self::Internal { share:false },
        }
    }
}

async fn create(State(app): State<App>, p: Authenticated, body: Body) -> Reply<Post> {
    let v = parse(body)?;
    Ok(Json(ApiResult::success(app.create(p.user_id(),field(&v,"title")?,field(&v,"content")?).await?)))
}
async fn detail(State(app): State<App>, Path(id): Path<String>) -> Reply<Post> {
    Ok(Json(ApiResult::success(app.detail(&id).await?)))
}
async fn list(State(app): State<App>) -> Reply<Vec<Post>> {
    Ok(Json(ApiResult::success(app.list(None).await?)))
}
async fn by_user(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<Post>> {
    Ok(Json(ApiResult::success(app.list(Some(&id)).await?)))
}
