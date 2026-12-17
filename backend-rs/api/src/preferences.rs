use crate::{error::ApiError, security::Authenticated, wire::ApiResult};
use axum::{Json, Router, body::to_bytes, extract::{Path, Request, State}, http::{Method, StatusCode, header},
    response::{IntoResponse, Response}, routing::get};
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;
use crate::strict::Unique;
use yuanhub_application::preferences::*;

type App = (Arc<dyn Store>, Kind);

pub fn routes<S: Clone + Send + Sync + 'static>(store: Arc<dyn Store>) -> Router<S> {
    Router::new().route("/v1/nav/preferences/{mode}", get(handle).put(handle).with_state((store.clone(),Kind::Nav)))
        .route("/v1/today/preferences/{mode}", get(handle).put(handle).with_state((store,Kind::Today)))
}

fn fail(status: StatusCode, message: &str) -> Response {
    (status, Json(ApiResult::fail(status.as_u16().into(), Some(message.into())))).into_response()
}

async fn handle(State((store,kind)): State<App>, p: Authenticated, Path(layout): Path<String>, req: Request) -> Response {
    let body = if req.method() == Method::PUT {
        if !crate::strict::json_media(req.headers(),kind == Kind::Today) {
            return ApiError::Internal { share:false }.into_response();
        }
        let large = || fail(StatusCode::PAYLOAD_TOO_LARGE, "设置请求不得超过4KiB");
        if req.headers().get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok()).is_some_and(|n| n > 4096) { return large(); }
        let Ok(bytes) = to_bytes(req.into_body(),4096).await else { return large(); };
        let bad = || fail(StatusCode::UNPROCESSABLE_ENTITY,"设置请求必须为合法JSON");
        if bytes.is_empty() { return bad(); }
        if kind == Kind::Nav {
            if let Err(e) = mode(&layout) { return fail(StatusCode::UNPROCESSABLE_ENTITY,e); }
            let Ok(v) = serde_json::from_slice::<Unique>(&bytes) else {
                return fail(StatusCode::UNPROCESSABLE_ENTITY,"导航设置必须为合法且无重复字段的JSON");
            };
            Some(v.0)
        } else {
            let Ok(v) = Value::deserialize(&mut serde_json::Deserializer::from_slice(&bytes)) else { return bad(); };
            Some(v)
        }
    } else { None };
    match preferences(store.as_ref(), Owner { user:p.user_id(),layout:&layout,kind }, body).await {
        Ok(v) => ([(header::CACHE_CONTROL,"no-store")],Json(ApiResult::success(v))).into_response(),
        Err(Error::Invalid(e)) => fail(StatusCode::UNPROCESSABLE_ENTITY,e),
        Err(Error::Conflict(e)) => fail(StatusCode::CONFLICT,e),
        Err(Error::Storage) => ApiError::Internal { share:false }.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nav_requires_one_unique_tree() {
        for s in [r#"{"x":1,"\u0078":2}"#, r#"[{"a":1,"a":2}]"#, "{} {}"] {
            assert!(serde_json::from_str::<Unique>(s).is_err());
        }
        let v = serde_json::from_str::<Unique>(r#"{"expected_version":0,"schema_version":1,"hidden_items":[]}"#).unwrap();
        assert!(validate(Kind::Nav,"mobile",&v.0).is_ok());
    }
}
