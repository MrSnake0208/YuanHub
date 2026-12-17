use crate::{error::ApiError, security::Authenticated, strict::{Unique,json_media}, user::{Body,number,parameter,field},wire::ApiResult};
use axum::{Json,Router,body::to_bytes,extract::{MatchedPath,Path,RawQuery,Request,State},
    http::{HeaderMap,StatusCode,header},response::{IntoResponse,Response},routing::{get,post,put}};
use serde_json::{Value,json};
use std::sync::Arc;
use yuanhub_application::changelog::*;

type App = Arc<Service>;

pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    Router::new()
        .route("/v1/changelog",get(public))
        .route("/v1/admin/changelog",get(admin).post(create))
        .route("/v1/admin/changelog/{id}/draft",put(update))
        .route("/v1/admin/changelog/{id}/submit",post(update))
        .route("/v1/admin/changelog/{id}/approve",post(update))
        .route("/v1/admin/changelog/{id}/reject",post(update))
        .route("/v1/admin/changelog/{id}/withdraw",post(update))
        .route("/v1/release/changelog-draft",post(release))
        .with_state(app)
}

fn reply(result: Result<Value>) -> Response {
    match result {
        Ok(data) => Json(ApiResult::success(data)).into_response(),
        Err(Error::Storage) => ApiError::Internal { share:false }.into_response(),
        Err(Error::Api(status,code,message,path)) => (
            StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(json!({"error":{"code":code,"message":message,"field_path":path}})),
        ).into_response(),
    }
}

fn public_view(e: &Entry) -> Result<Value> {
    let p = e.published.as_ref().filter(|_|e.withdrawn_at.is_none()).ok_or(Error::Storage)?;
    let r = &p.revision;
    Ok(json!({"id":e.id,"revision":r.number,"title":r.title,"version_label":r.label,"body":r.body,
        "published_at":p.published_at,"release_date":p.day(),"notify":r.notify}))
}

fn admin_view(e: &Entry) -> Value {
    let working = e.working.as_ref().map(|w| {
        let r = &w.revision;
        json!({"revision":r.number,"state":if w.review {"IN_REVIEW"} else {"DRAFT"},"title":r.title,
            "version_label":r.label,"body":r.body,"authored_by":r.author,"updated_by":w.updated_by,
            "updated_at":w.updated_at,"submitted_by":w.submitted_by,"submitted_at":w.submitted_at,
            "rejection_reason":w.reason,"rejected_by":w.rejected_by,"rejected_at":w.rejected_at,
            "release_date":e.draft_day(),"notify":r.notify})
    });
    let published = e.published.as_ref().map(|p| {
        let r = &p.revision;
        json!({"revision":r.number,"title":r.title,"version_label":r.label,"body":r.body,"authored_by":r.author,
            "submitted_by":p.submitted_by,"submitted_at":p.submitted_at,"approved_by":p.approved_by,
            "published_at":p.published_at,"release_date":p.day(),"notify":r.notify})
    });
    json!({"id":e.id,"version":e.version,"created_by":e.created_by,"created_at":e.created_at,
        "updated_by":e.updated_by,"updated_at":e.updated_at,"working_revision":working,"published_revision":published,
        "withdrawn_at":e.withdrawn_at,"withdrawn_by":e.withdrawn_by})
}

async fn public(State(app): State<App>, query: RawQuery) -> std::result::Result<Response,ApiError> {
    list(app,None,query).await
}
async fn admin(State(app): State<App>, p: Authenticated, query: RawQuery) -> std::result::Result<Response,ApiError> {
    list(app,Some(p.user_id()),query).await
}
async fn list(app: App, actor: Option<&str>, query: RawQuery) -> std::result::Result<Response,ApiError> {
    let page = number(&query,"page",1)?;
    let size = number(&query,"size",if actor.is_some() {20} else {10})?;
    let notify = if actor.is_some() { false } else {
        let value = parameter(&query,"notify").unwrap_or_default();
        match value.split(',').next().unwrap_or("").trim().to_ascii_lowercase().as_str() {
            "on"|"yes"|"true"|"1" => true,
            ""|"off"|"no"|"false"|"0" => false,
            _ => return Err(ApiError::TypeMismatch(format!("Method parameter 'notify': Invalid boolean value [{value}]"))),
        }
    };
    Ok(reply(app.list(actor,page,size,notify).await.and_then(|rows| page_view(rows,page,size,actor.is_some()))))
}

fn page_view(rows: Page, page: i32, size: i32, admin: bool) -> Result<Value> {
    let data = if admin { rows.entries.iter().map(admin_view).collect::<Vec<_>>() }
        else { rows.entries.iter().map(public_view).collect::<Result<Vec<_>>>()? };
    let next = ((page-1) as u64 * size as u64 + data.len() as u64) < rows.total;
    Ok(json!({"has_next":next,"page":page,"total":rows.total,"data":data}))
}

fn malformed() -> Error { error(422,"schema_validation_failed","Invalid request") }
fn text(v: &Value, key: &str, max: usize) -> Result<String> {
    let s = field(v,key).map_err(|_|malformed())?;
    if s.trim().is_empty() || s.encode_utf16().count()>max { return Err(malformed()); }
    Ok(s)
}
fn draft(v: &Value) -> Result<Draft> {
    let notify = match &v["notify"] {
        Value::Null => None,
        Value::Bool(b) => Some(*b),
        Value::String(s) if s.trim().is_empty() => None,
        Value::String(s) => Some(s.trim().to_ascii_lowercase().parse().map_err(|_|malformed())?),
        Value::Number(n) if n.is_i64() => Some(n.as_i64()!=Some(0)),
        _ => return Err(malformed()),
    };
    Ok(Draft {
        title:text(v,"title",120)?,label:text(v,"version_label",40)?,
        body:v.get("body").ok_or_else(malformed)?.clone(),
        date:if v["release_date"].is_null() {None} else {Some(field(v,"release_date").map_err(|_|malformed())?)},
        notify,
    })
}
fn mutation(body: Body, action: &str) -> Result<Mutation> {
    let Json(v) = body.map_err(|_|malformed())?;
    if action=="create" { return Ok(Mutation::Create(draft(&v)?)); }
    let version = match &v["expected_version"] {
        Value::String(s) => s.trim().parse().map_err(|_|malformed())?,
        Value::Number(n) => n.as_i64().ok_or_else(malformed)?,
        _ => return Err(malformed()),
    };
    Ok(Mutation::Update(version,match action {
        "draft"=>Action::Save(draft(&v)?), "submit"=>Action::Submit, "approve"=>Action::Approve,
        "reject"=>Action::Reject(text(&v,"reason",500)?), "withdraw"=>Action::Withdraw,
        _=>return Err(malformed()),
    }))
}
async fn create(State(app): State<App>, p: Authenticated, headers: HeaderMap, body: Body) -> Response {
    if !json_media(&headers,false) { return ApiError::Internal { share:false }.into_response(); }
    write(app,p,None,mutation(body,"create")).await
}
async fn update(State(app): State<App>, p: Authenticated, Path(id): Path<String>, route: MatchedPath, headers: HeaderMap, body: Body) -> Response {
    if !json_media(&headers,false) { return ApiError::Internal { share:false }.into_response(); }
    write(app,p,Some(id),mutation(body,route.as_str().rsplit('/').next().unwrap_or(""))).await
}
async fn write(app: App,p: Authenticated,id: Option<String>,cmd: Result<Mutation>) -> Response {
    let result = match cmd {
        Ok(cmd) => app.write(p.user_id(),id,cmd).await.map(|e|admin_view(&e)),
        Err(e) => Err(e),
    };
    reply(result)
}

async fn release(State(app): State<App>, request: Request) -> Response {
    reply(accept(&app,request).await)
}
async fn accept(app: &Service,request: Request) -> Result<Value> {
    const MAX: usize = 384*1024;
    let (parts,body) = request.into_parts();
    let mut values = parts.headers.get_all("x-release-changelog").iter();
    let credential = values.next().filter(|_|values.next().is_none()).map(|v|v.as_bytes());
    app.authorize(credential)?;
    if !json_media(&parts.headers,false) {
        return Err(error(415,"unsupported_media_type","请求体必须使用 application/json"));
    }
    let large = ||error(413,"payload_too_large","请求体不得超过 384 KiB");
    if parts.headers.get(header::CONTENT_LENGTH).and_then(|v|v.to_str().ok())
        .and_then(|s|s.parse::<u64>().ok()).is_some_and(|n|n>MAX as u64) { return Err(large()); }
    let bytes = to_bytes(body,MAX).await.map_err(|_|large())?;
    let request = release_body(&bytes)?;
    let (label,id) = app.release(credential,request).await?;
    Ok(json!({"status":if id.is_some() {"created"} else {"exists"},"id":id,"version_label":label}))
}

fn release_body(bytes: &[u8]) -> Result<Release> {
    let bad = ||error(422,"schema_validation_failed","请求体必须符合草稿 JSON 格式");
    let Unique(v) = serde_json::from_slice(bytes).map_err(|_|bad())?;
    // Serde also accepts positional arrays for structs. Jackson requires objects here.
    if !v.is_object() || v["sections"].as_array().is_some_and(|sections|sections.iter().any(|s|
        !s.is_object() || s["items"].as_array().is_some_and(|items|items.iter().any(|i|!i.is_object())))) {
        return Err(bad());
    }
    serde_json::from_value(v).map_err(|_|bad())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_page_uses_actual_count_and_never_exposes_author() {
        let now = Time::UNIX_EPOCH;
        let entry = Entry {
            id:"chg_test".into(),version:2,created_by:"a".into(),created_at:now,updated_by:"b".into(),
            updated_at:now,withdrawn_at:None,withdrawn_by:None,working:None,
            published:Some(Published {
                revision:Revision { number:1,title:"t".into(),label:"v".into(),body:json!({}),
                    media:vec![],author:"a".into(),date:None,notify:true },
                submitted_by:"a".into(),submitted_at:now,approved_by:"b".into(),published_at:now,
            }),
        };
        let page = page_view(Page { entries:vec![entry],total:12 },2,10,false).unwrap();
        assert_eq!(page["has_next"],true);
        assert_eq!(page["data"][0],json!({"id":"chg_test","revision":1,"title":"t","version_label":"v",
            "body":{},"published_at":"1970-01-01T00:00:00Z","release_date":"1970-01-01","notify":true}));
    }
    #[test]
    fn release_requires_named_fields_at_every_level() {
        for body in [r#"{"sections":[["heading",[]]]}"#,r#"{"sections":[{"items":[["a","b"]]}]}"#,
            r#"{"sections":[{"label":"a","label":"b"}]}"#,r#"{"versionLabel":"v","version_label":"v"}"#] {
            assert!(release_body(body.as_bytes()).is_err());
        }
    }
}
