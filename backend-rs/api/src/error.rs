use crate::wire::ApiResult;
use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;

#[derive(Clone, Copy)]
pub(crate) struct FailureClass(pub &'static str);

impl FailureClass {
    pub fn mark(self, mut response: Response) -> Response {
        response.extensions_mut().insert(self);
        response
    }
}

pub enum ApiError {
    Storage,
    Business(i32, Option<String>),
    MissingParameter(String),
    TypeMismatch(String),
    Validation(String),
    InvalidArgument(Option<String>),
    ResponseStatus(i32, Option<String>),
    MissingPart(String),
    BadMultipart,
    UploadTooLarge,
    MissingResource(String),
    WrongMethod(String),
    FeatureDisabled(Option<&'static str>),
    RateLimit { seconds: u64, message: String },
    IpLimit(u64),
    Consent(StatusCode, &'static str, &'static str),
    Gate(StatusCode, &'static str, String),
    ClosureAdmin,
    Unauthorized,
    Forbidden,
    InventoryDenied(bool),
    Disconnected,
    Internal { share: bool },
}

#[derive(Serialize)]
struct Disabled {
    code: &'static str,
    message: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    feature: Option<&'static str>,
}

#[derive(Serialize)]
struct DisabledBody {
    error: Disabled,
}

fn failure(code: i32, message: impl Into<String>) -> Json<ApiResult<()>> {
    Json(ApiResult::fail(code, Some(message.into())))
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        // Advice returning a plain ApiResult leaves the transport status at 200.
        let body = match self {
            Self::Business(code, message) | Self::ResponseStatus(code, message) => {
                Json(ApiResult::fail(code, message))
            }
            Self::MissingParameter(name) => failure(400, format!("请求参数缺失:{name}")),
            Self::TypeMismatch(detail) => failure(400, format!("参数类型不匹配:{detail}")),
            Self::Validation(first) => failure(400, format!("参数校验错误: {first}")),
            Self::InvalidArgument(message) => Json(ApiResult::fail(400, message)),
            Self::MissingResource(path) if path.contains("/share/view") => failure(404, "分享不存在或已失效"),
            Self::MissingResource(path) => failure(404, format!("请求资源 {path} 不存在")),
            Self::WrongMethod(detail) => failure(405, format!("请求方法不正确:{detail}")),
            Self::MissingPart(name) => return (
                StatusCode::BAD_REQUEST, failure(400, format!("缺少文件字段: {name}")),
            ).into_response(),
            Self::BadMultipart => return (
                StatusCode::BAD_REQUEST, failure(400, "multipart 请求格式错误"),
            ).into_response(),
            Self::UploadTooLarge => return (
                StatusCode::PAYLOAD_TOO_LARGE, failure(413, "上传文件超过请求大小限制"),
            ).into_response(),
            Self::FeatureDisabled(feature) => return (
                StatusCode::NOT_FOUND,
                [(header::CACHE_CONTROL, "no-store")],
                Json(DisabledBody { error: Disabled {
                    code: "feature_disabled", message: "该功能在当前站点未开放", feature,
                }}),
            ).into_response(),
            Self::RateLimit { seconds, message } => return (
                StatusCode::TOO_MANY_REQUESTS,
                [(header::RETRY_AFTER, seconds.to_string())],
                failure(429, message),
            ).into_response(),
            Self::Consent(status, code, message) => return (
                status, [(header::CACHE_CONTROL, "no-store")],
                Json(serde_json::json!({"error": {"code": code, "message": message}})),
            ).into_response(),
            Self::Gate(status, code, message) => return (
                status, [(header::CACHE_CONTROL, "no-store")],
                Json(serde_json::json!({"error": {"code": code, "message": message}})),
            ).into_response(),
            Self::IpLimit(seconds) => return (
                StatusCode::TOO_MANY_REQUESTS,
                [(header::RETRY_AFTER, seconds.to_string()), (header::CONTENT_TYPE, "application/json;charset=UTF-8".into())],
                failure(429, "请求过于频繁"),
            ).into_response(),
            Self::ClosureAdmin => return (
                StatusCode::CONFLICT, [(header::CACHE_CONTROL, "no-store")],
                Json(ApiResult { status_code: 409, message: Some("请先移除管理权限，再申请注销".into()),
                    data: Some(serde_json::json!({"blocked_reason":"admin_role"})) }),
            ).into_response(),
            Self::Forbidden => return (
                StatusCode::FORBIDDEN,
                [(header::CONTENT_TYPE, "application/json;charset=UTF-8")],
                failure(403, "权限不足"),
            ).into_response(),
            Self::InventoryDenied(authenticated) => {
                let (status, code, message) = if authenticated {
                    (StatusCode::FORBIDDEN, "forbidden", "Permission denied")
                } else {
                    (StatusCode::UNAUTHORIZED, "unauthorized", "Authentication is required")
                };
                return (
                    status,
                    [(header::CONTENT_TYPE, "application/json;charset=UTF-8")],
                    Json(serde_json::json!({"error": {"code": code, "message": message}})),
                ).into_response();
            }
            Self::Unauthorized => return (
                StatusCode::UNAUTHORIZED,
                [(header::CONTENT_TYPE, "application/json;charset=UTF-8")],
                failure(401, "未登录或登录已过期"),
            ).into_response(),
            Self::Disconnected => return StatusCode::NO_CONTENT.into_response(),
            Self::Internal { share: true } => return (
                StatusCode::SERVICE_UNAVAILABLE,
                [(header::CACHE_CONTROL, "private, no-store")],
                failure(503, "分享暂时不可用，请稍后再试"),
            ).into_response(),
            Self::Storage | Self::Internal { share: false } => {
                let class = if matches!(self, Self::Storage) { "storage" } else { "internal" };
                return FailureClass(class).mark(failure(500, "服务暂时不可用，请稍后再试").into_response());
            }
        };
        if (500..600).contains(&body.status_code) {
            return FailureClass("business_5xx").mark(body.into_response());
        }
        body.into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advice_distinguishes_transport_and_business_status() {
        assert_eq!(ApiError::Business(403, None).into_response().status(), 200);
        assert_eq!(ApiError::Internal { share: false }.into_response().status(), 200);
        assert_eq!(ApiError::Internal { share: true }.into_response().status(), 503);
        assert_eq!(ApiError::UploadTooLarge.into_response().status(), 413);
        assert_eq!(ApiError::BadMultipart.into_response().status(), 400);
        let limited = ApiError::RateLimit { seconds: 60, message: "稍后".into() }.into_response();
        assert_eq!(limited.status(), 429);
        assert_eq!(limited.headers()[header::RETRY_AFTER], "60");
        let disabled = ApiError::FeatureDisabled(None).into_response();
        assert_eq!(disabled.status(), 404);
        assert_eq!(disabled.headers()[header::CACHE_CONTROL], "no-store");
    }

    #[test]
    fn security_errors_have_transport_status_and_utf8_json() {
        for (error, code) in [(ApiError::Unauthorized, 401), (ApiError::Forbidden, 403),
                              (ApiError::InventoryDenied(false), 401), (ApiError::InventoryDenied(true), 403)] {
            let response = error.into_response();
            assert_eq!(response.status(), code);
            assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json;charset=UTF-8");
        }
        assert_eq!(serde_json::to_string(&failure(401, "未登录或登录已过期").0).unwrap(),
                   r#"{"status_code":401,"message":"未登录或登录已过期"}"#);
        assert_eq!(serde_json::to_string(&failure(403, "权限不足").0).unwrap(),
                   r#"{"status_code":403,"message":"权限不足"}"#);
    }
}
