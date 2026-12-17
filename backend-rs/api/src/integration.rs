use crate::{
    admin::bind,
    error::ApiError,
    report::{attachment, flag},
    security::Authenticated,
    user::{Body, number, parameter},
    wire::ApiResult,
};
use axum::{
    Json, Router,
    extract::{Path, RawQuery, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use yuanhub_application::{
    integration::{Create, SCOPES, Service, schema},
    report::{
        Automation, Error, Query, Review, Scope, Time,
        review::{Analysis, Classification, Implementation},
    },
};
type App = Arc<Service>;
pub(crate) type Reply = Result<Response, Failure>;
pub(crate) enum Failure {
    Api(ApiError),
    External(u16, &'static str, String),
}
impl From<ApiError> for Failure {
    fn from(e: ApiError) -> Self {
        Self::Api(e)
    }
}
impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        match e {
            Error::External(c, k, m) => Self::External(c, k, m),
            Error::Business(c, m) => {
                let code = match c {
                    409 if m == "ticket_changed" => "ticket_changed",
                    409 => "feedback_conflict",
                    403 => "feedback_forbidden",
                    404 => "feedback_not_found",
                    _ => "feedback_invalid_request",
                };
                Self::External(c as u16, code, m)
            }
            e => ApiError::from(e).into(),
        }
    }
}
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        match self {
            Self::Api(e) => e.into_response(),
            Self::External(c, k, m) => (
                StatusCode::from_u16(c).unwrap_or(StatusCode::BAD_REQUEST),
                Json(json!({"error":{"code":k,"message":m}})),
            )
                .into_response(),
        }
    }
}
pub(crate) fn bearer(h: &HeaderMap) -> &str {
    h.get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
}
pub(crate) fn success(v: Value) -> Reply {
    Ok(Json(ApiResult::success(v)).into_response())
}
pub(crate) fn private(v: Value) -> Reply {
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(ApiResult::success(v)),
    )
        .into_response())
}
pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    Router::new()
        .route("/user/integration-tokens/scopes", get(scopes))
        .route("/user/integration-tokens", get(list).post(create))
        .route("/user/integration-tokens/{tokenId}", delete(revoke))
        .route("/open-api/feedback/queue", get(queue))
        .route("/open-api/feedback/{id}", get(detail))
        .route("/open-api/feedback/{id}/events", get(events))
        .route(
            "/open-api/feedback/{id}/attachments/{mediaId}",
            get(download),
        )
        .route("/open-api/feedback/{id}/analysis", get(latest).put(save))
        .with_state(app)
}
async fn scopes(_: Authenticated) -> Reply {
    success(Value::Array(
        SCOPES
            .iter()
            .map(|(k, v)| json!({"scope":k,"description":v}))
            .collect(),
    ))
}
async fn list(State(app): State<App>, p: Authenticated) -> Reply {
    success(Value::Array(
        app.store
            .list(p.user_id())
            .await?
            .iter()
            .map(|t| t.response(None))
            .collect(),
    ))
}
async fn revoke(State(app): State<App>, p: Authenticated, Path(id): Path<String>) -> Reply {
    success(app.store.revoke(p.user_id(), &id).await?.response(None))
}
pub(crate) fn size(len: usize, min: usize, max: usize) -> Result<(), Error> {
    if !(min..=max).contains(&len) {
        return Err(schema(format!("size must be between {min} and {max}")));
    }
    Ok(())
}
pub(crate) fn required(s: &str, max: usize) -> Result<(), Error> {
    if s.trim().is_empty() {
        return Err(schema("must not be blank"));
    }
    size(s.encode_utf16().count(), 0, max)
}
async fn create(State(app): State<App>, p: Authenticated, body: Body) -> Reply {
    let c: Create = bind(body)?;
    required(&c.name, 80)?;
    size(c.scopes.len(), 1, 8)?;
    success(app.create(p.user_id(), c).await?)
}
async fn authorize(app: &App, h: &HeaderMap, scope: Scope) -> Result<Automation, Error> {
    Automation::authorize(app.as_ref(), bearer(h), scope).await
}
async fn queue(State(app): State<App>, h: HeaderMap, q: RawQuery) -> Reply {
    let get = |k: &str| parameter(&q, k);
    let default = |k: &str, d: &str| get(k).filter(|s| !s.is_empty()).unwrap_or_else(|| d.into());
    let query = Query {
        mine: false,
        page: number(&q, "page", 1)?,
        size: number(&q, "page_size", 20)?,
        queue: Some(default("queue", "UNASSIGNED")),
        needs_reply: flag(&q, "needs_reply", false)?,
        sort: default("sort_by", "updatedAt"),
        order: default("sort_order", "desc"),
        status: None,
        ty: get("type"),
        category: get("work_area"),
        area: None,
        reporter: None,
        product: None,
        q: get("q"),
        counts: flag(&q, "diagnostic_counts", false)?,
        source: get("source"),
        diagnostic: [
            ("feature", "feature"),
            ("outcome", "outcome"),
            ("issue_code", "issueCodes"),
            ("operator_id", "operatorIds"),
            ("resource_version", "resourceVersion"),
            ("reason", "issues.reason"),
        ]
        .into_iter()
        .filter_map(|(k, path)| get(k).map(|v| (path, v)))
        .collect(),
    };
    success(
        app.reports
            .queue(authorize(&app, &h, Scope::Read).await?, query)
            .await?,
    )
}
async fn detail(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
    q: RawQuery,
) -> Reply {
    let email = flag(&q, "include_reporter_email", false)?;
    private(
        app.reports
            .detail_without_read(authorize(&app, &h, Scope::Read).await?, &id, email)
            .await?,
    )
}
async fn events(State(app): State<App>, h: HeaderMap, Path(id): Path<String>) -> Reply {
    success(
        app.reports
            .events(authorize(&app, &h, Scope::Read).await?, &id)
            .await?,
    )
}
async fn download(
    State(app): State<App>,
    h: HeaderMap,
    Path((id, media)): Path<(String, String)>,
) -> Reply {
    Ok(attachment(
        app.reports
            .attachment(authorize(&app, &h, Scope::Read).await?, &id, &media)
            .await?,
        &h,
    ))
}
fn review(v: Review) -> Value {
    let a = v.analysis;
    json!({"id":v.id,"ticket_id":v.ticket,"ticket_updated_at":v.ticket_updated,"source":a.source,"model":a.model,"summary":a.summary,
        "classification":{"suggested_type":a.classification.suggested_type,"suggested_area":a.classification.suggested_area,"severity":a.classification.severity},
        "suspected_modules":a.suspected_modules,"suspected_files":a.suspected_files,"suggested_action":a.suggested_action,"confidence":a.confidence,
        "evidence":a.evidence,"implementation_result":a.implementation_result.map(|i|json!({"status":i.status,"commit":i.commit,"files":i.files,"validation":i.validation})),
        "stale":v.stale,"created_at":v.created,"updated_at":v.updated})
}
async fn latest(State(app): State<App>, h: HeaderMap, Path(id): Path<String>) -> Reply {
    let v = app
        .reviews
        .latest(authorize(&app, &h, Scope::Read).await?, &id)
        .await?;
    Ok(Json(ApiResult::ok(None, v.map(review))).into_response())
}
#[derive(Deserialize, Default)]
struct Class {
    suggested_type: Option<String>,
    suggested_area: Option<String>,
    severity: Option<String>,
}
#[derive(Deserialize)]
struct ImplementationInput {
    status: Option<String>,
    commit: Option<String>,
    #[serde(default)]
    files: Vec<String>,
    #[serde(default)]
    validation: Vec<String>,
}
#[derive(Deserialize)]
struct Input {
    ticket_updated_at: Time,
    source: String,
    model: Option<String>,
    summary: String,
    #[serde(default)]
    classification: Class,
    #[serde(default)]
    suspected_modules: Vec<String>,
    #[serde(default)]
    suspected_files: Vec<String>,
    suggested_action: String,
    confidence: Option<f64>,
    #[serde(default)]
    evidence: Vec<String>,
    implementation_result: Option<ImplementationInput>,
}
async fn save(State(app): State<App>, h: HeaderMap, Path(id): Path<String>, body: Body) -> Reply {
    let v: Input = bind(body)?;
    required(&v.source, 40)?;
    required(&v.summary, 4000)?;
    required(&v.suggested_action, 40)?;
    if let Some(s) = &v.model {
        size(s.encode_utf16().count(), 0, 120)?;
    }
    for l in [&v.suspected_modules, &v.suspected_files, &v.evidence] {
        size(l.len(), 0, 20)?;
    }
    let c = v.classification;
    let input = Analysis {
        source: v.source,
        model: v.model,
        summary: v.summary,
        classification: Classification {
            suggested_type: c.suggested_type,
            suggested_area: c.suggested_area,
            severity: c.severity.unwrap_or_else(|| "UNKNOWN".into()),
        },
        suspected_modules: v.suspected_modules,
        suspected_files: v.suspected_files,
        suggested_action: v.suggested_action,
        confidence: v.confidence,
        evidence: v.evidence,
        implementation_result: v.implementation_result.map(|i| Implementation {
            status: i.status,
            commit: i.commit,
            files: i.files,
            validation: i.validation,
        }),
    };
    success(review(
        app.reviews
            .save(
                authorize(&app, &h, Scope::AnalysisWrite).await?,
                &id,
                v.ticket_updated_at,
                input,
            )
            .await?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn review_conflicts_keep_transport_and_machine_code() {
        let e = Failure::from(Error::Business(409, "ticket_changed".into()));
        assert!(matches!(e, Failure::External(409, "ticket_changed", _)));
        assert_eq!(e.into_response().status(), StatusCode::CONFLICT);
    }
}
