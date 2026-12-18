use crate::{admin::bind,error::ApiError,security::Authenticated,user::{Body,field,number,parameter,parse},wire::ApiResult};
use axum::{
    Json,Router,Extension,extract::{Path,RawQuery,State,MatchedPath},
    http::{HeaderMap,StatusCode,header},response::{IntoResponse,Response},routing::{get,post,put,patch},
};
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;
use yuanhub_application::report::{Append,CategoryChange,Command,Create,Error,Query,Store,Workflow};

type App=Arc<dyn Store>;
type Reply=Result<Json<ApiResult<Value>>,ApiError>;
#[derive(Clone)]
pub(crate) struct Address(pub Option<String>);

pub fn routes<S: Clone+Send+Sync+'static>(app: App) -> Router<S> {
    Router::new()
        .route("/v1/reports",get(list).post(create))
        .route("/v1/reports/unread-products",get(simple))
        .route("/v1/reports/access",get(simple))
        .route("/v1/reports/{id}",get(detail))
        .route("/v1/reports/{id}/attachments/{mediaId}",get(download))
        .route("/v1/reports/{id}/messages",post(append))
        .route("/v1/reports/{id}/status",patch(status))
        .route("/v1/admin/feedback/{id}",get(admin_detail))
        .route("/v1/admin/feedback/queue",get(list))
        .route("/v1/admin/feedback/queue/unread-summary",get(simple))
        .route("/v1/admin/feedback/{id}/work-area",post(change))
        .route("/v1/admin/feedback/{id}/events",get(events))
        .route("/v1/admin/feedback/{id}/park",post(park))
        .route("/v1/admin/feedback/{id}/unpark",post(unpark))
        .route("/v1/admin/feedback/{id}/read",post(read))
        .route("/v1/admin/feedback/{id}/publish",patch(change))
        .route("/v1/admin/feedback/{id}/unpublish",patch(unpublish))
        .route("/v1/admin/feedback/{id}/public-status",patch(change))
        .route("/v1/admin/feedback/{id}/merge",post(change))
        .route("/v1/admin/feedback/{id}/type",patch(change))
        .route("/v1/admin/feedback/version-options",get(simple))
        .route("/v1/admin/feedback/{id}/versions",patch(change))
        .route("/v1/admin/feedback-access",get(simple))
        .route("/v1/admin/feedback-access/users",get(candidates))
        .route("/v1/admin/feedback-access/{userId}",put(update).delete(delete))
        .route("/v1/admin/feedback-categories",post(category))
        .route("/v1/admin/feedback-categories/order",put(order))
        .route("/v1/admin/feedback-categories/{key}",put(rename))
        .route("/v1/admin/feedback-categories/{key}/visibility",put(visibility))
        .with_state(app)
}

impl From<Error> for ApiError {
    fn from(e: Error) -> Self {
        match e {
            Error::Business(c,m)=>Self::Business(c,Some(m)),
            Error::Disabled(k)=>Self::FeatureDisabled(Some(k)),
            Error::Consent(e)=>e.into(),
            Error::External(..)|Error::Storage=>Self::Internal {share:false},
        }
    }
}
async fn run(app: App,p: Authenticated,c: Command) -> Reply {
    Ok(Json(ApiResult::success(app.execute(p.user_id(),c).await?)))
}
async fn simple(State(app): State<App>,p: Authenticated,path: MatchedPath) -> Reply {
    let cmd=match path.as_str() {
        "/v1/reports/unread-products"=>Command::Products,
        "/v1/reports/access"=>Command::Access,
        "/v1/admin/feedback/queue/unread-summary"=>Command::Summary,
        "/v1/admin/feedback/version-options"=>Command::Versions,
        "/v1/admin/feedback-access"=>Command::Grants,
        _=>return Err(ApiError::Forbidden),
    };
    run(app,p,cmd).await
}
pub(crate) fn flag(q: &RawQuery,k: &str,default: bool) -> Result<bool,ApiError> {
    let pairs=url::form_urlencoded::parse(q.0.as_deref().unwrap_or_default().as_bytes());
    let Some((_,v))=pairs.into_iter().find(|(name,_)|name==k) else {return Ok(default);};
    match v.trim().to_ascii_lowercase().as_str() {
        ""=>Ok(default),"true"|"yes"|"on"|"1"=>Ok(true),"false"|"no"|"off"|"0"=>Ok(false),
        _=>Err(ApiError::TypeMismatch(format!("Method parameter '{k}': Failed to convert value of type 'java.lang.String' to required type 'boolean'"))),
    }
}
fn query(q: RawQuery,admin: bool) -> Result<Query,ApiError> {
    let get=|k: &str|parameter(&q,k);
    let default=|k: &str,d: &str|get(k).filter(|s|!s.is_empty()).unwrap_or_else(||d.into());
    Ok(Query {
        page:number(&q,"page",1)?,size:number(&q,"pageSize",20)?,mine:!admin && flag(&q,"mine",true)?,
        queue:admin.then(||default("queue","PENDING")),needs_reply:admin && flag(&q,"needsReply",false)?,
        sort:default("sortBy",if admin {"updatedAt"} else {"createdAt"}),order:default("sortOrder","desc"),
        status:if admin {None} else {get("status")},ty:get("type"),category:get(if admin {"workArea"} else {"category"}),
        area:if admin {None} else {get("area")},reporter:if admin {None} else {get("reporterUserId")},
        q:get("q"),product:get("product"),counts:flag(&q,"diagnosticCounts",false)?,source:get("source"),
        diagnostic:[("feature","feature"),("outcome","outcome"),("issueCode","issueCodes"),("operatorId","operatorIds"),
            ("resourceVersion","resourceVersion"),("reason","issues.reason")].into_iter().filter_map(|(k,path)|get(k).map(|v|(path,v))).collect(),
    })
}
async fn list(State(app): State<App>,p: Authenticated,path: MatchedPath,q: RawQuery) -> Reply {
    run(app,p,Command::List(query(q,path.as_str()=="/v1/admin/feedback/queue")?)).await
}
fn size(v: Option<&str>,max: usize,msg: &str) -> Result<(),ApiError> {
    if v.is_some_and(|s|s.encode_utf16().count()>max) { return Err(ApiError::Validation(msg.into())); }
    Ok(())
}
fn required(v: String,empty: &str,max: usize,msg: &str) -> Result<String,ApiError> {
    if v.trim().is_empty() { return Err(ApiError::Validation(empty.into())); }
    size(Some(&v),max,msg)?;
    Ok(v)
}
fn attachments(ids: &[String]) -> Result<(),ApiError> {
    if ids.len()>10 { return Err(ApiError::Validation("附件数量不能超过 10 个".into())); }
    Ok(())
}
async fn create(State(app): State<App>,p: Authenticated,headers: HeaderMap,Extension(address): Extension<Address>,body: Body) -> Reply {
    let mut c: Create=bind(body)?;
    size(c.title.as_deref(),120,"标题长度不能超过 120 字符")?;
    c.content=required(c.content,"正文不能为空",1000,"正文长度不能超过 1000 字符")?;
    attachments(&c.media_ids)?;
    if let Some(d)=&c.diagnostics {
        size(d.product_version.as_deref(),64,"产品版本长度不能超过 64 字符")?;
        size(d.frontend_commit.as_deref(),64,"前端 commit 长度不能超过 64 字符")?;
        size(d.build_time.as_deref(),64,"构建时间长度不能超过 64 字符")?;
    }
    if c.client_info_consent {
        c.agent=headers.get(header::USER_AGENT).and_then(|h|h.to_str().ok()).map(String::from);
        c.address=address.0;
    }
    run(app,p,Command::Create(c)).await
}
async fn append(State(app): State<App>,p: Authenticated,Path(id): Path<String>,body: Body) -> Reply {
    let mut input: Append=bind(body)?;
    input.content=required(input.content,"消息不能为空",1000,"消息长度不能超过 1000 字符")?;
    attachments(&input.media_ids)?;
    run(app,p,Command::Append(id,input)).await
}
async fn status(State(app): State<App>,p: Authenticated,Path(id): Path<String>,body: Body) -> Reply {
    run(app,p,Command::Status(id,bind(body)?)).await
}
async fn detail(State(app): State<App>,p: Authenticated,Path(id): Path<String>) -> Reply {
    run(app,p,Command::Detail(id,false)).await
}
async fn admin_detail(State(app): State<App>,p: Authenticated,Path(id): Path<String>) -> Result<Response,ApiError> {
    Ok(([(header::CACHE_CONTROL,"no-store")],run(app,p,Command::Detail(id,true)).await?).into_response())
}
async fn events(State(app): State<App>,p: Authenticated,Path(id): Path<String>) -> Reply {
    run(app,p,Command::Events(id)).await
}
async fn read(State(app): State<App>,p: Authenticated,Path(id): Path<String>,body: Body) -> Reply {
    run(app,p,Command::Read(id,field(&parse(body)?,"message_id")?)).await
}
async fn unpark(State(app): State<App>,p: Authenticated,Path(id): Path<String>) -> Reply {
    run(app,p,Command::Change(id,Workflow::Unpark)).await
}
async fn unpublish(State(app): State<App>,p: Authenticated,Path(id): Path<String>) -> Reply {
    run(app,p,Command::Change(id,Workflow::Unpublish)).await
}
#[derive(Deserialize,Default)]
struct Park { reason: Option<String>, reply: Option<String> }
async fn park(State(app): State<App>,p: Authenticated,Path(id): Path<String>,headers: HeaderMap,body: axum::body::Bytes) -> Reply {
    let input=if body.is_empty() {Park::default()} else {
        if !headers.get(header::CONTENT_TYPE).and_then(|v|v.to_str().ok()).is_some_and(|v|v.split(';').next()==Some("application/json")) {
            return Err(ApiError::Internal {share:false});
        }
        serde_json::from_slice::<Option<Park>>(&body).map_err(|_|ApiError::Internal {share:false})?.unwrap_or_default()
    };
    size(input.reply.as_deref(),1000,"个数必须在0和1000之间")?;
    run(app,p,Command::Change(id,Workflow::Park(input.reason,input.reply))).await
}
async fn change(State(app): State<App>,p: Authenticated,path: MatchedPath,Path(id): Path<String>,input: Body) -> Reply {
    let body=parse(input)?;
    if !body.is_object() { return Err(ApiError::Internal {share:false}); }
    let get=|key: &str|field(&body,key);
    let optional=|key: &str|if body[key].is_null() {Ok(None)} else {get(key).map(Some)};
    let op=match path.as_str().rsplit('/').next().unwrap_or_default() {
        "work-area"=>Workflow::Area(get("work_area")?,get("note")?),
        "merge"=>Workflow::Merge(required(get("target_feedback_id")?,"目标反馈不能为空",64,"目标反馈 id 长度不合法")?),
        "type"=>Workflow::Type(required(get("type")?,"反馈类型不能为空",32,"反馈类型长度不合法")?),
        "public-status"=>Workflow::PublicStatus(required(get("public_status")?,"公开状态不能为空",32,"公开状态长度不合法")?),
        "publish"=>{
            let title=required(get("public_title")?,"公开标题不能为空",120,"公开标题长度不能超过 120 字符")?;
            let summary=optional("public_summary")?;
            let status=optional("public_status")?;
            size(summary.as_deref(),1000,"公开摘要长度不能超过 1000 字符")?;
            size(status.as_deref(),32,"公开状态长度不合法")?;
            Workflow::Publish(title,summary,status)
        }
        "versions"=>{
            let target=optional("target_version_id")?;
            let completed=optional("completed_version_id")?;
            size(target.as_deref(),64,"目标版本 id 长度不合法")?;
            size(completed.as_deref(),64,"完成版本 id 长度不合法")?;
            Workflow::Versions(target,completed)
        }
        _=>return Err(ApiError::Forbidden),
    };
    run(app,p,Command::Change(id,op)).await
}
async fn candidates(State(app): State<App>,p: Authenticated,q: RawQuery) -> Reply {
    let search=parameter(&q,"q").ok_or_else(||ApiError::MissingParameter("q".into()))?;
    run(app,p,Command::Candidates(search,number(&q,"page",1)?,number(&q,"size",10)?)).await
}
async fn update(State(app): State<App>,p: Authenticated,Path(id): Path<String>,body: Body) -> Reply {
    run(app,p,Command::Update(id,bind(body)?)).await
}
async fn delete(State(app): State<App>,p: Authenticated,Path(id): Path<String>,q: RawQuery) -> Reply {
    run(app,p,Command::Delete(id,parameter(&q,"expected_revision"))).await
}
async fn category(State(app): State<App>,p: Authenticated,body: Body) -> Reply {
    run(app,p,Command::Category(CategoryChange::Add(field(&parse(body)?,"label")?))).await
}
async fn rename(State(app): State<App>,p: Authenticated,Path(k): Path<String>,body: Body) -> Reply {
    run(app,p,Command::Category(CategoryChange::Rename(k,field(&parse(body)?,"label")?))).await
}
async fn visibility(State(app): State<App>,p: Authenticated,Path(k): Path<String>,body: Body) -> Reply {
    let hidden=parse(body)?["hidden"].as_bool().ok_or(ApiError::Internal {share:false})?;
    run(app,p,Command::Category(CategoryChange::Visibility(k,hidden))).await
}
#[derive(Deserialize)]
struct Order { keys: Vec<String>,expected_keys: Vec<String> }
async fn order(State(app): State<App>,p: Authenticated,body: Body) -> Reply {
    let v: Order=bind(body)?;
    run(app,p,Command::Category(CategoryChange::Order(v.keys,v.expected_keys))).await
}

fn disposition(original: &str) -> String {
    let name=original.rsplit(['/','\\']).next().filter(|s|!s.trim().is_empty()).unwrap_or("attachment").replace(['\r','\n'],"_");
    let mut quoted=String::new();
    let mut encoded=String::new();
    for b in name.bytes() {
        if b==b' ' { quoted.push('_'); }
        else if (33..=126).contains(&b) && !b"=?_\"\\".contains(&b) { quoted.push(b as char); }
        else { quoted.push_str(&format!("={b:02X}")); }
        if b.is_ascii_alphanumeric() || b"!#$&+-.^_`|~".contains(&b) { encoded.push(b as char); }
        else { encoded.push_str(&format!("%{b:02X}")); }
    }
    format!("attachment; filename=\"=?UTF-8?Q?{quoted}?=\"; filename*=UTF-8''{encoded}")
}
async fn download(State(app): State<App>,p: Authenticated,Path((id,media)): Path<(String,String)>,h: HeaderMap) -> Result<Response,ApiError> {
    let file=match app.download(p.user_id(),&id,&media).await {
        Ok(v)=>v,
        Err(Error::Business(c,m))=>return Ok((StatusCode::from_u16(c as u16).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(ApiResult::fail(c,Some(m)))).into_response()),
        Err(e)=>return Err(e.into()),
    };
    Ok(attachment(file,&h))
}
pub(crate) fn attachment(file: yuanhub_application::report::Download,h: &HeaderMap) -> Response {
    let mime=file.mime.parse::<mime::Mime>().map(|v|v.to_string()).unwrap_or("application/octet-stream".into());
    private_file(file.bytes,mime,disposition(&file.name),h)
}
pub(crate) fn private_file(bytes: Vec<u8>,mime: String,name: String,h: &HeaderMap) -> Response {
    let len=bytes.len() as u64;
    let mut data=axum::body::Bytes::from(bytes);
    let mut status=StatusCode::OK;
    let mut headers=HeaderMap::new();
    if let Some(value)=h.get(header::RANGE).and_then(|v|v.to_str().ok()).filter(|v|!v.contains(',')) {
        let range = if let Some((first,last))=crate::media::range(value,len) {
            status=StatusCode::PARTIAL_CONTENT;
            data=data.slice(first as usize..=last as usize);
            format!("bytes {first}-{last}/{len}")
        } else {
            status=StatusCode::RANGE_NOT_SATISFIABLE;
            data=axum::body::Bytes::new();
            format!("bytes */{len}")
        };
        let Ok(value) = range.parse() else { return ApiError::Internal { share:false }.into_response() };
        headers.insert(header::CONTENT_RANGE, value);
    }
    (status,headers,[(header::CONTENT_TYPE,mime),(header::CONTENT_LENGTH,data.len().to_string()),
        (header::ACCEPT_RANGES,"bytes".into()),
        (header::CACHE_CONTROL,"no-store, private".into()),(header::X_CONTENT_TYPE_OPTIONS,"nosniff".into()),
        (header::CONTENT_DISPOSITION,name)],data).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queue_does_not_accept_mine_or_reporter_override() {
        let q=query(RawQuery(Some("mine=true&reporterUserId=other&pageSize=&workArea=UI&queue=CLAIMED&needsReply=yes".into())),true)
            .map_err(|_| "invalid queue").expect("valid queue");
        assert!(!q.mine && q.needs_reply && q.reporter.is_none());
        assert_eq!(q.size,20);
        assert_eq!(q.category.as_deref(),Some("UI"));
        assert_eq!(q.sort,"updatedAt");
    }
    #[test]
    fn attachment_disposition_is_single_line_and_strips_parent() {
        let header=disposition("ignored\\folder/附 件\r\n.json");
        assert!(!header.contains(['\r','\n','/','\\']));
        assert!(header.ends_with("filename*=UTF-8''%E9%99%84%20%E4%BB%B6__.json"));
    }
}
