use crate::{error::ApiError, security::Authenticated, user::{Body, field, parse}, wire::{ApiResult, KotlinUnit}};
use axum::{
    Json, Router, extract::{Path, RawQuery, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::Utc;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};
use yuanhub_application::{
    consent::{Error, Service, jackson_bytes},
    documents::{Document, Index, Time},
};

type App = Arc<Service>;
type Reply = Result<Response, ApiError>;

pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    Router::new()
        .route("/v1/public/documents", get(index))
        .route("/v1/public/documents/{kind}/versions/{id}", get(version))
        .route("/documents/S", get(read::<true>))
        .route("/documents/P", get(read::<false>))
        .route("/documents/S/versions/{id}", get(read::<true>))
        .route("/documents/P/versions/{id}", get(read::<false>))
        .route("/user/registration/start", post(start))
        .route("/user/registration/display", post(display_flow))
        .route("/user/registration/cancel", post(cancel))
        .route("/user/registration/result", post(result))
        .route("/user/choices", get(choices))
        .route("/user/notice/start", post(notice))
        .route("/user/notice/display", post(display))
        .route("/user/choices/decisions", post(decide))
        .with_state(app)
}

impl From<Error> for ApiError {
    fn from(error: Error) -> Self {
        let (status, code, message) = match error {
            Error::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, "state_unavailable", "暂时无法确认当前版本，请稍后再试。"),
            Error::Changed => (StatusCode::CONFLICT, "document_changed", "版本已变化，请查看本次更新。"),
            Error::Conflict => (StatusCode::CONFLICT, "choice_changed", "选择已变化，请重新核对。"),
            Error::Missing => (StatusCode::UNPROCESSABLE_ENTITY, "registration_precondition_missing", "请核对本次说明和选择。"),
            Error::NotFound => (StatusCode::NOT_FOUND, "document_not_found", "找不到此版本。"),
            Error::Login => (StatusCode::UNAUTHORIZED, "login_required", "请重新登录。"),
            Error::Restricted => (StatusCode::CONFLICT, "account_confirmation_required", "请先核对账号使用条件。"),
            Error::Purpose => (StatusCode::CONFLICT, "purpose_review_required", "请先查看这项用途的最新说明。"),
            Error::Delivery => (StatusCode::TOO_MANY_REQUESTS, "delivery_limited", "请稍后再获取验证码。"),
            Error::Business(code, message) => return Self::Business(code, Some(message)),
            Error::Rate(seconds) => return Self::RateLimit { seconds, message: format!("尝试次数较多，请在 {seconds} 秒后重试") },
            Error::Storage => return Self::Internal { share: false },
        };
        Self::Consent(status, code, message)
    }
}

pub(crate) fn bind<T: DeserializeOwned>(mut value: Value) -> Result<T, ApiError> {
    fn strings(value: &mut Value) -> Result<(), ApiError> {
        let fields = value.as_object_mut().ok_or(ApiError::Internal { share: false })?;
        for key in ["action", "request_id", "flow", "terms", "privacy", "challenge", "receipt"] {
            if let Some(v @ (Value::Bool(_) | Value::Number(_))) = fields.get_mut(key) {
                *v = Value::String(v.to_string());
            }
        }
        Ok(())
    }
    strings(&mut value)?;
    if let Some(notice) = value.get_mut("notice").filter(|v| !v.is_null()) { strings(notice)?; }
    serde_json::from_value(value).map_err(|_| ApiError::Internal { share: false })
}

fn success(value: impl Serialize) -> Response { Json(ApiResult::success(value)).into_response() }

fn metadata(value: impl Serialize) -> Reply {
    Ok(([(header::CONTENT_TYPE, "application/json"), (header::CACHE_CONTROL, "no-store")],
        jackson_bytes(&ApiResult::success(value))?).into_response())
}

fn no_query(query: RawQuery) -> Result<(), Error> {
    if query.0.is_some() { return Err(Error::Missing); }
    Ok(())
}

async fn index(State(app): State<App>, query: RawQuery) -> Reply {
    no_query(query)?;
    let catalog = &app.policy.catalog;
    if catalog.enabled() { metadata(catalog.index(Utc::now())?) }
    else { metadata(json!({"enabled": false})) }
}

async fn version(State(app): State<App>, Path((kind, id)): Path<(String, String)>, query: RawQuery) -> Reply {
    no_query(query)?;
    let document = app.policy.catalog.document(&kind, Some(&id), Utc::now())?;
    metadata(document)
}

fn escape(line: &str) -> String {
    line.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
        .replace('"', "&quot;").replace('\'', "&#39;")
}

fn contact_html(contact: &str) -> String {
    match contact.strip_prefix("qq-group:") {
        Some(group) => format!("QQ 群 {group}，入群后请私聊管理员。请勿在群里公开账号资料。"),
        None => format!(r#"<a href="mailto:{contact}">{contact}</a>"#),
    }
}

fn render(document: &Document, index: &Index<'_>, now: Time) -> String {
    let meta = &document.version;
    let kind = &meta.kind;
    let (title, current) = if kind == "S" { ("用户服务协议", index.terms) } else { ("隐私政策", index.privacy) };
    let label = if meta.withdrawn_at.is_some_and(|at| at <= now) { "已撤回" }
        else if current.id == meta.id { "当前生效" }
        else if meta.effective_at > now { "即将生效" } else { "历史版本" };
    let history = index.history.iter().filter(|v| v.kind == *kind)
        .map(|v| format!(r#"<a href="/documents/{kind}/versions/{0}">{0}</a>"#, v.id))
        .collect::<Vec<_>>().join("　");
    let body = document.text.replace("\r\n", "\n").replace('\r', "\n").split('\n').map(|line| {
        let text = line.strip_prefix("## ").unwrap_or(line);
        let escaped = escape(text.strip_prefix("# ").unwrap_or(text));
        if line.starts_with("# ") || line.starts_with("## ") { format!("<h2>{escaped}</h2>") }
        else if line.trim().is_empty() { String::new() } else { format!("<p>{escaped}</p>") }
    }).collect::<Vec<_>>().join("\n");
    let contact = contact_html(index.contact);
    let summary = escape(&meta.summary);
    let id = &meta.id;
    let effective = meta.effective_at.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true);
    format!(r#"<!doctype html><html lang="zh-CN"><head><meta charset="utf-8">
            <meta name="viewport" content="width=device-width,initial-scale=1">
            <title>{title} · YuanHub</title>
            <style>body{{max-width:44rem;margin:auto;padding:1.25rem;color:#493b2c;background:#fffdf6;
            font:1rem/1.8 system-ui,sans-serif;overflow-wrap:anywhere}}h1,h2{{line-height:1.4}}h2{{font-size:1.25rem;margin-top:1.6em}}
            a{{color:#79431f;text-underline-offset:.2em}}aside{{padding:1em;background:#f6edd0}}nav a{{display:inline-block;padding:.45em}}</style></head>
            <body><nav><a href="/documents/S">用户服务协议</a><a href="/documents/P">隐私政策</a></nav>
            <main><h1>{title}</h1><aside>{label} · {id} · 生效时间 {effective}<br>{summary}</aside>
            <p>联系站务　{contact}</p>{body}
            <h2>全部版本</h2><nav>{history}</nav></main></body></html>"#)
}

fn html(body: String) -> Response {
    ([
        (header::CONTENT_TYPE, "text/html;charset=UTF-8"),
        (header::CACHE_CONTROL, "no-store"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::CONTENT_SECURITY_POLICY, "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; frame-ancestors 'none'"),
    ], body).into_response()
}

async fn read<const TERMS: bool>(State(app): State<App>, Path(path): Path<HashMap<String, String>>, query: RawQuery) -> Reply {
    no_query(query)?;
    let now = Utc::now();
    let catalog = &app.policy.catalog;
    let document = catalog.document(if TERMS { "S" } else { "P" }, path.get("id").map(String::as_str), now)?;
    Ok(html(render(document, &catalog.index(now)?, now)))
}

async fn start(State(app): State<App>) -> Reply { Ok(success(app.start().await?)) }

async fn display_flow(State(app): State<App>, input: Body) -> Reply {
    let mut body = parse(input)?;
    Ok(success(app.display_flow(field(&body, "flow")?, bind(body["notice"].take())?).await?))
}

async fn cancel(State(app): State<App>, input: Body) -> Reply {
    let flow = field(&parse(input)?, "flow")?;
    app.store.cancel(app.policy.sign(("flow", flow))?).await?;
    Ok(success(KotlinUnit {}))
}

async fn result(State(app): State<App>, input: Body) -> Reply {
    let lookup = field(&parse(input)?, "lookup")?;
    let status = app.store.result(app.policy.sign(("lookup", lookup))?).await?;
    Ok(success(json!({"status": status})))
}

async fn choices(State(app): State<App>, p: Authenticated) -> Reply {
    Ok(success(app.choices(p.principal()).await?))
}

async fn notice(State(app): State<App>, p: Authenticated, input: Body) -> Reply {
    let body = parse(input)?;
    let fields = body.as_object().ok_or(ApiError::Internal { share: false })?;
    let upcoming = match fields.get("upcoming") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        Some(Value::String(s)) if s.trim().eq_ignore_ascii_case("true") => true,
        Some(Value::String(s)) if s.trim().eq_ignore_ascii_case("false") => false,
        Some(Value::Number(n)) if n.is_i64() => n.as_i64() != Some(0),
        _ => return Err(ApiError::Internal { share: false }),
    };
    Ok(success(app.notice(p.principal(), upcoming).await?))
}

async fn display(State(app): State<App>, p: Authenticated, input: Body) -> Reply {
    Ok(success(app.display(p.principal(), bind(parse(input)?)?).await?))
}

async fn decide(State(app): State<App>, p: Authenticated, headers: HeaderMap, input: Body) -> Reply {
    let mut values = headers.get_all(header::IF_MATCH).iter();
    let expected = values.next().and_then(|v| v.to_str().ok()).filter(|_| values.next().is_none());
    Ok(success(app.decide(p.principal(), expected, bind(parse(input)?)?).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contact_links_only_for_email() {
        let group = contact_html("qq-group:123456789");
        assert!(group.contains("123456789") && !group.contains("mailto:"));
        let email = ["support", "example.com"].join("@");
        assert!(contact_html(&email).contains(&format!("mailto:{email}")));
    }

    #[test]
    fn html_and_refusal_headers() {
        assert_eq!(escape("<script>&\"'"), "&lt;script&gt;&amp;&quot;&#39;");
        let response = html(String::new());
        assert_eq!(response.headers()[header::CONTENT_SECURITY_POLICY],
            "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; frame-ancestors 'none'");
        assert_eq!(response.headers()[header::CONTENT_TYPE], "text/html;charset=UTF-8");
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(response.headers()[header::REFERRER_POLICY], "no-referrer");
        for (error, status) in [(Error::Unavailable, 503), (Error::Missing, 422), (Error::Conflict, 409),
            (Error::NotFound, 404), (Error::Login, 401), (Error::Delivery, 429)] {
            let response = ApiError::from(error).into_response();
            assert_eq!(response.status(), status);
            assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        }
        assert!(no_query(RawQuery(Some(String::new()))).is_err());
    }
}
