use crate::{error::ApiError, security::Authenticated, wire::{ApiResult, KotlinUnit}};
use axum::{
    Json, Router,
    extract::{State, rejection::JsonRejection},
    routing::post,
};
use chrono::{DateTime, Utc};
use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use std::sync::{Arc, LazyLock};
use yuanhub_application::auth::{Auth, Failure, Login};

pub fn routes<S: Clone + Send + Sync + 'static>(auth: Arc<Auth>) -> Router<S> {
    Router::new()
        .route("/user/login", post(login))
        .route("/user/refresh", post(refresh))
        .route("/user/logout", post(logout))
        .with_state(auth)
}

#[derive(Serialize)]
struct UserInfo {
    id: String,
    user_name: String,
    activated: bool,
    following_count: i32,
    fans_count: i32,
}

#[derive(Serialize)]
struct LoginResponse {
    token: String,
    valid_before: DateTime<Utc>,
    valid_after: DateTime<Utc>,
    refresh_token: String,
    refresh_token_valid_before: DateTime<Utc>,
    refresh_token_valid_after: DateTime<Utc>,
    user_info: UserInfo,
}

impl From<Login> for LoginResponse {
    fn from(login: Login) -> Self {
        let user = login.user;
        Self {
            token: login.access.value,
            valid_before: login.access.before,
            valid_after: login.access.after,
            refresh_token: login.refresh.value,
            refresh_token_valid_before: login.refresh.before,
            refresh_token_valid_after: login.refresh.after,
            user_info: UserInfo {
                id: user.id, user_name: user.name, activated: user.status > 0,
                following_count: user.following, fans_count: user.fans,
            },
        }
    }
}

pub(crate) fn failure(error: Failure) -> ApiError {
    let message = match error {
        Failure::Invalid => "invalid jwt",
        Failure::Expired => "expired",
        Failure::Early => "haven't take effect",
        Failure::Credentials => "用户不存在或者密码错误",
        Failure::Disabled => "用户未启用",
        Failure::PasswordChanged => "invalid token",
        Failure::Missing => "No value present",
        Failure::IpLimit => return ApiError::IpLimit,
        Failure::MailLimit(seconds) => return ApiError::RateLimit {
            seconds, message: format!("尝试次数较多，请在 {seconds} 秒后重试"),
        },
        Failure::Storage => return ApiError::Internal { share: false },
    };
    ApiError::Business(401, Some(message.into()))
}

type Body = Result<Json<Value>, JsonRejection>;
type LoginResult = Result<Json<ApiResult<LoginResponse>>, ApiError>;

fn field(body: &Value, name: &str) -> Result<String, ApiError> {
    // Jackson String binding accepts scalar numbers and booleans, never null or a container.
    match &body[name] {
        Value::String(s) => Ok(s.clone()),
        value @ (Value::Bool(_) | Value::Number(_)) => Ok(value.to_string()),
        _ => Err(ApiError::Internal { share: false }),
    }
}

fn parse(input: Body) -> Result<Value, ApiError> {
    input.map(|Json(value)| value).map_err(|_| ApiError::Internal { share: false })
}

fn valid_email(email: &str) -> bool {
    static LOCAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r#"^(?:[^\s@.<>(),:;\\"\[\]]+|"[^"\r\n]+")(?:\.(?:[^\s@.<>(),:;\\"\[\]]+|"[^"\r\n]+"))*$"#
    ).unwrap());
    let Some((name, domain)) = email.rsplit_once('@') else { return false };
    name.encode_utf16().count() <= 64 && LOCAL.is_match(name)
        && domain.len() <= 255 && domain.split('.').all(|part| {
            !part.is_empty() && part.len() <= 63 && !part.starts_with('-') && !part.ends_with('-')
                && part.chars().all(|c| c.is_alphanumeric() || c == '-')
        })
}

async fn login(State(auth): State<Arc<Auth>>, input: Body) -> LoginResult {
    let body = parse(input)?;
    let email = field(&body, "email")?;
    let password = field(&body, "password")?;
    if !valid_email(&email) {
        return Err(ApiError::Validation("邮箱格式错误".into()));
    }
    if password.trim().is_empty() {
        return Err(ApiError::Validation("请输入用户密码".into()));
    }
    let result = auth.login(&email, password).await.map_err(failure)?;
    Ok(Json(ApiResult::success(result.into())))
}

async fn refresh(State(auth): State<Arc<Auth>>, input: Body) -> LoginResult {
    let token = field(&parse(input)?, "refresh_token")?;
    let result = auth.refresh(&token).await.map_err(failure)?;
    Ok(Json(ApiResult::success(result.into())))
}

async fn logout(
    State(auth): State<Arc<Auth>>, _access: Option<Authenticated>, input: Body,
) -> Result<Json<ApiResult<KotlinUnit>>, ApiError> {
    let token = field(&parse(input)?, "refresh_token")?;
    auth.logout(&token).await.map_err(failure)?;
    Ok(Json(ApiResult::unit()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::response::IntoResponse;

    #[test]
    fn login_response_uses_millisecond_utc_and_snake_case() {
        let at = DateTime::from_timestamp_millis(123).unwrap();
        let token = || yuanhub_application::auth::Token { value: "fixture".into(), before: at, after: at };
        let result = LoginResponse::from(Login {
            access: token(), refresh: token(),
            user: yuanhub_application::auth::User {
                id: "u".into(), name: "player".into(), status: 1, password_changed: 0, following: 2, fans: 3,
            },
        });
        assert_eq!(serde_json::to_string(&ApiResult::success(result)).unwrap(),
            r#"{"status_code":200,"data":{"token":"fixture","valid_before":"1970-01-01T00:00:00.123Z","valid_after":"1970-01-01T00:00:00.123Z","refresh_token":"fixture","refresh_token_valid_before":"1970-01-01T00:00:00.123Z","refresh_token_valid_after":"1970-01-01T00:00:00.123Z","user_info":{"id":"u","user_name":"player","activated":true,"following_count":2,"fans_count":3}}}"#);
    }

    #[test]
    fn validation_and_transport_statuses() {
        assert!(valid_email(&["player", "example.com"].join("@")));
        assert!(!valid_email(" "));
        assert!(!valid_email("invalid"));
        assert_eq!(failure(Failure::Credentials).into_response().status(), 200);
        let ip = failure(Failure::IpLimit).into_response();
        assert_eq!(ip.status(), 429);
        assert_eq!(ip.headers()["retry-after"], "60");
        let email = failure(Failure::MailLimit(12)).into_response();
        assert_eq!(email.headers()["retry-after"], "12");
    }
}
