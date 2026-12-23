use crate::{error::ApiError, security::Authenticated, wire::{ApiResult, KotlinUnit}};
use axum::{
    Json, Router,
    extract::{RawQuery, State, rejection::JsonRejection},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use std::sync::{Arc, LazyLock};
use yuanhub_application::{auth::{Failure, Login, User}, consent::{Confirmation, Service}, user::{Registration, Purpose}};
use crate::consent::bind;

pub fn routes<S: Clone + Send + Sync + 'static>(service: Arc<Service>) -> Router<S> {
    Router::new()
        .route("/user/login", post(login))
        .route("/user/refresh", post(refresh))
        .route("/user/logout", post(logout))
        .route("/user/register", post(register))
        .route("/user/sendRegistrationToken", post(send))
        .route("/user/password/reset", post(reset))
        .route("/user/password/reset_request", post(request))
        .route("/user/update/password", post(modify))
        .route("/user/update/info", post(rename))
        .route("/user/info", get(info))
        .route("/user/search", get(search))
        .with_state(service)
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
    #[serde(skip_serializing_if = "Option::is_none")]
    closure_deadline: Option<DateTime<Utc>>,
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
            closure_deadline: user.closure_deadline,
            user_info: user.into(),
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
        Failure::IpLimit(seconds) => return ApiError::IpLimit(seconds),
        Failure::MailLimit(seconds) => return ApiError::RateLimit {
            seconds, message: format!("尝试次数较多，请在 {seconds} 秒后重试"),
        },
        Failure::Storage => return ApiError::Storage,
    };
    ApiError::Business(401, Some(message.into()))
}

pub(crate) type Body = Result<Json<Value>, JsonRejection>;
type LoginResult = Result<Json<ApiResult<LoginResponse>>, ApiError>;

pub(crate) fn field(body: &Value, name: &str) -> Result<String, ApiError> {
    // Jackson String binding accepts scalar numbers and booleans, never null or a container.
    match &body[name] {
        Value::String(s) => Ok(s.clone()),
        value @ (Value::Bool(_) | Value::Number(_)) => Ok(value.to_string()),
        _ => Err(ApiError::Internal { share: false }),
    }
}

pub(crate) fn parse(input: Body) -> Result<Value, ApiError> {
    input.map(|Json(value)| value).map_err(|_| ApiError::Internal { share: false })
}

fn valid_email(email: &str) -> bool {
    static LOCAL: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(
        r#"^(?:[^\s@.<>(),:;\\"\[\]]+|"[^"\r\n]+")(?:\.(?:[^\s@.<>(),:;\\"\[\]]+|"[^"\r\n]+"))*$"#
    ).ok());
    let Some((name, domain)) = email.rsplit_once('@') else { return false };
    name.encode_utf16().count() <= 64 && !name.chars().any(char::is_control) && LOCAL.as_ref().is_some_and(|pattern| pattern.is_match(name))
        && domain.len() <= 255 && domain.split('.').all(|part| {
            !part.is_empty() && part.len() <= 63 && !part.starts_with('-') && !part.ends_with('-')
                && part.chars().all(|c| c.is_alphanumeric() || c == '-')
        })
}

async fn login(State(service): State<Arc<Service>>, input: Body) -> LoginResult {
    let body = parse(input)?;
    let email = field(&body, "email")?;
    let password = field(&body, "password")?;
    if !valid_email(&email) {
        return Err(ApiError::Validation("邮箱格式错误".into()));
    }
    if password.trim().is_empty() {
        return Err(ApiError::Validation("请输入用户密码".into()));
    }
    let result = service.auth.login(&email, password).await.map_err(failure)?;
    Ok(Json(ApiResult::success(result.into())))
}

async fn refresh(State(service): State<Arc<Service>>, input: Body) -> LoginResult {
    let token = field(&parse(input)?, "refresh_token")?;
    let result = service.auth.refresh(&token).await.map_err(failure)?;
    Ok(Json(ApiResult::success(result.into())))
}

async fn logout(
    State(service): State<Arc<Service>>, _access: Option<Authenticated>, input: Body,
) -> Result<Json<ApiResult<KotlinUnit>>, ApiError> {
    let token = field(&parse(input)?, "refresh_token")?;
    service.auth.logout(&token).await.map_err(failure)?;
    Ok(Json(ApiResult::unit()))
}

type App = Arc<Service>;
type Unit = Result<Json<ApiResult<KotlinUnit>>, ApiError>;

impl From<User> for UserInfo {
    fn from(user: User) -> Self {
        Self { id: user.id, user_name: user.name, activated: user.status > 0,
            following_count: user.following, fans_count: user.fans }
    }
}

fn email(body: &Value) -> Result<String, ApiError> {
    let s = field(body, "email")?;
    if !valid_email(&s) { return Err(ApiError::Validation("邮箱格式错误".into())); }
    Ok(s)
}

fn validate(s: &str, range: std::ops::RangeInclusive<usize>, message: &str) -> Result<(), ApiError> {
    if s.trim().is_empty() || !range.contains(&s.encode_utf16().count()) {
        return Err(ApiError::Validation(message.into()));
    }
    Ok(())
}

fn confirmation(body: &mut Value) -> Result<Option<Confirmation>, ApiError> {
    if body.get("confirmation").is_none_or(Value::is_null) { return Ok(None); }
    let mut value = body["confirmation"].take();
    if let Some(Value::String(n)) = value.get("generation") && let Ok(n) = n.trim().parse::<i64>() {
        value["generation"] = n.into();
    }
    bind(value).map(Some)
}

async fn register(State(app): State<App>, input: Body) -> Result<Json<ApiResult<UserInfo>>, ApiError> {
    let mut body = parse(input)?;
    let command = confirmation(&mut body)?;
    let name = field(&body, "user_name")?;
    let password = field(&body, "password")?;
    let token = if body["registration_token"].is_null() { String::new() } else { field(&body, "registration_token")? };
    let email = email(&body)?;
    validate(&name, 4..=24, "用户名长度应在4-24位之间")?;
    validate(&password, 8..=32, "密码长度必须在8-32位之间")?;
    let user = app.register(Registration { email, name, password, token }, command).await?;
    Ok(Json(ApiResult::success(user.into())))
}

async fn send(State(app): State<App>, input: Body) -> Unit {
    let mut body = parse(input)?;
    let command = confirmation(&mut body)?;
    app.send_registration(email(&body)?, command).await?;
    Ok(Json(ApiResult::unit()))
}

async fn request(State(app): State<App>, input: Body) -> Unit {
    app.request_code(email(&parse(input)?)?, Purpose::Reset).await?;
    Ok(Json(ApiResult::unit()))
}

async fn reset(State(app): State<App>, input: Body) -> Unit {
    let body = parse(input)?;
    let code = field(&body, "active_code")?;
    let password = field(&body, "password")?;
    let email = email(&body)?;
    validate(&code, 1..=usize::MAX, "请输入验证码")?;
    validate(&password, 1..=usize::MAX, "请输入用户密码")?;
    app.reset(email, code, password).await?;
    Ok(Json(ApiResult::unit()))
}

async fn modify(State(app): State<App>, p: Authenticated, input: Body) -> Unit {
    let body = parse(input)?;
    let original = field(&body, "original_password")?;
    let new = field(&body, "new_password")?;
    validate(&original, 1..=usize::MAX, "请输入原密码")?;
    validate(&new, 8..=32, "密码长度必须在8-32位之间")?;
    app.modify(p.user_id(), Some(original), new).await?;
    Ok(Json(ApiResult::unit()))
}

async fn rename(State(app): State<App>, p: Authenticated, input: Body) -> Unit {
    let name = field(&parse(input)?, "user_name")?;
    validate(&name, 4..=24, "用户名长度应在4-24位之间")?;
    app.rename(p.user_id(), &name).await?;
    Ok(Json(ApiResult::unit()))
}

pub(crate) fn parameter(query: &RawQuery, key: &str) -> Option<String> {
    let pairs = url::form_urlencoded::parse(query.0.as_deref()?.as_bytes());
    let mut values = pairs.filter(|(k, _)| k == key).map(|(_, v)| v.into_owned());
    let mut joined = values.next()?;
    for v in values { joined.push(','); joined.push_str(&v); }
    Some(joined)
}

pub(crate) fn number(query: &RawQuery, key: &str, fallback: i32) -> Result<i32, ApiError> {
    let Some(v) = parameter(query, key) else { return Ok(fallback); };
    if v.is_empty() { return Ok(fallback); }
    v.split(',').next().unwrap_or_default().trim().parse()
        .map_err(|_| ApiError::TypeMismatch(format!("Method parameter '{key}': Failed to convert value of type 'java.lang.String' to required type 'int'; For input string: \"{v}\"")))
}

fn visible(app: &Service) -> Result<(), ApiError> {
    if !app.visible { return Err(ApiError::FeatureDisabled(Some("crossUserVisibility"))); }
    Ok(())
}

async fn info(State(app): State<App>, p: Option<Authenticated>, query: RawQuery)
    -> Result<Json<ApiResult<UserInfo>>, ApiError>
{
    let id = parameter(&query, "userId").ok_or_else(|| ApiError::MissingParameter("userId".into()))?;
    visible(&app)?;
    let user = match p.filter(|p| p.user_id() == id) {
        Some(p) => p.principal().user().clone(),
        None => app.store.profile(&id).await?.ok_or_else(|| ApiError::Business(404, Some(format!("用户不存在: {id}"))))?,
    };
    Ok(Json(ApiResult::success(user.into())))
}

async fn search(State(app): State<App>, _p: Authenticated, query: RawQuery)
    -> Result<Json<ApiResult<Vec<UserInfo>>>, ApiError>
{
    let name = parameter(&query, "userName").ok_or_else(|| ApiError::MissingParameter("userName".into()))?;
    let page = number(&query, "page", 1)?;
    let size = number(&query, "size", 10)?;
    if page < 1 || size < 1 {
        let field = if page < 1 { "page" } else { "size" };
        return Err(ApiError::InvalidArgument(Some(format!("searchUsers.{field}: 必须大于或等于1"))));
    }
    if size > 50 { return Err(ApiError::InvalidArgument(Some("searchUsers.size: 查询用户量不能超过50".into()))); }
    visible(&app)?;
    let users = app.search(&name, page, size).await?;
    Ok(Json(ApiResult::success(users.into_iter().map(UserInfo::from).collect())))
}

use yuanhub_application::user::{Closure, ClosureError, ClosureResult};
type Closures = Arc<dyn Closure>;
type ClosureReply = Result<Json<ApiResult<Value>>, ApiError>;

pub fn closure_routes<S: Clone + Send + Sync + 'static>(service: Closures) -> Router<S> {
    Router::new()
        .route("/user/closure", get(overview).post(apply).delete(cancel))
        .route("/user/closure/code", post(code))
        .with_state(service)
}

fn reply(result: ClosureResult) -> ClosureReply {
    match result {
        Ok(value) => Ok(Json(ApiResult::success(value))),
        Err(ClosureError::MailUnavailable) => Err(ApiError::Consent(axum::http::StatusCode::SERVICE_UNAVAILABLE,
            "closure_mail_unavailable", "注销邮件暂未开通，请联系站务")),
        Err(ClosureError::Admin) => Err(ApiError::ClosureAdmin),
        Err(ClosureError::Account(error)) => Err(error.into()),
    }
}

async fn overview(State(app): State<Closures>, p: Authenticated) -> ClosureReply {
    reply(app.overview(p.user_id()).await)
}

async fn code(State(app): State<Closures>, p: Authenticated) -> ClosureReply {
    reply(app.code(p.user_id()).await)
}

async fn apply(State(app): State<Closures>, p: Authenticated, input: Body) -> ClosureReply {
    let body = input.map_err(|_| ApiError::Validation("请提供密码和验证码".into()))?.0;
    let password = body["password"].as_str().unwrap_or_default();
    let code = body["code"].as_str().unwrap_or_default().trim();
    validate(password, 1..=usize::MAX, "请输入用户密码")?;
    validate(code, 6..=6, "请输入六位验证码")?;
    reply(app.apply(p.principal().user(), password.into(), code.into()).await)
}

async fn cancel(State(app): State<Closures>, p: Authenticated) -> ClosureReply {
    reply(app.cancel(p.user_id()).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::response::IntoResponse;

    #[test]
    fn closure_missing_mail_template_returns_service_unavailable() {
        let error = reply(Err(ClosureError::MailUnavailable)).unwrap_err();
        assert!(matches!(error, ApiError::Consent(_, "closure_mail_unavailable", "注销邮件暂未开通，请联系站务")));
        assert_eq!(error.into_response().status(), axum::http::StatusCode::SERVICE_UNAVAILABLE);
    }

    #[test]
    fn closure_login_response_uses_millisecond_utc_and_snake_case() {
        let at = DateTime::from_timestamp_millis(123).unwrap();
        let token = || yuanhub_application::auth::Token { value: "fixture".into(), before: at, after: at };
        let result = LoginResponse::from(Login {
            access: token(), refresh: token(),
            user: yuanhub_application::auth::User {
                id: "u".into(), name: "player".into(), status: 1, closure_deadline: None, password_changed: 0, following: 2, fans: 3,
            },
        });
        let mut result = result;
        assert_eq!(serde_json::to_string(&ApiResult::success(&result)).unwrap(),
            r#"{"status_code":200,"data":{"token":"fixture","valid_before":"1970-01-01T00:00:00.123Z","valid_after":"1970-01-01T00:00:00.123Z","refresh_token":"fixture","refresh_token_valid_before":"1970-01-01T00:00:00.123Z","refresh_token_valid_after":"1970-01-01T00:00:00.123Z","user_info":{"id":"u","user_name":"player","activated":true,"following_count":2,"fans_count":3}}}"#);
        result.closure_deadline = Some(at);
        assert_eq!(serde_json::to_value(result).unwrap()["closure_deadline"], "1970-01-01T00:00:00.123Z");
    }

    #[test]
    fn validation_and_transport_statuses() {
        assert!(valid_email(&["player", "example.com"].join("@")));
        assert!(!valid_email(" "));
        assert!(!valid_email("invalid"));
        assert_eq!(failure(Failure::Credentials).into_response().status(), 200);
        let ip = failure(Failure::IpLimit(60)).into_response();
        assert_eq!(ip.status(), 429);
        assert_eq!(ip.headers()["retry-after"], "60");
        let email = failure(Failure::MailLimit(12)).into_response();
        assert_eq!(email.headers()["retry-after"], "12");
    }

    #[test]
    fn query_and_registration_constraints() {
        let query = RawQuery(Some("userName=a%2Bb&userName=cc&page=&size=50".into()));
        assert_eq!(parameter(&query, "userName").as_deref(), Some("a+b,cc"));
        assert_eq!(number(&query, "page", 1).ok(), Some(1));
        assert_eq!(number(&query, "size", 10).ok(), Some(50));
        assert!(validate("😀😀", 4..=24, "name").is_ok());
        assert!(validate("     ", 4..=24, "name").is_err());
        let mut body = serde_json::json!({"confirmation": {
            "flow": "flow", "generation": 1, "request_id": "test", "adult": 1,
            "notice": {"terms": "S", "privacy": "P", "receipt": "test"}
        }});
        assert!(confirmation(&mut body).is_err());
    }
}
