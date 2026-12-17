use crate::{error::ApiError,security::Authenticated,user::{Body,field,number,parameter},wire::ApiResult};
use axum::{Json,Router,extract::{MatchedPath,Path,RawQuery,State},http::{HeaderMap,StatusCode},
    response::{IntoResponse,Response},routing::{get,post,put}};
use serde_json::{Value,json};
use std::{collections::HashMap,sync::Arc};
use yuanhub_application::help::*;

type App = Arc<Service>;
type Params = HashMap<String,String>;
pub fn routes<S: Clone+Send+Sync+'static>(app: App) -> Router<S> {
    Router::new()
        .route("/v1/help/articles",get(public))
        .route("/v1/help/articles/{id}",get(public))
        .route("/v1/help/pages/{key}",get(public))
        .route("/v1/help/search",get(public))
        .route("/v1/admin/help/articles",get(admin).post(write))
        .route("/v1/admin/help/articles/{id}",get(admin))
        .route("/v1/admin/help/articles/{id}/draft",put(write))
        .route("/v1/admin/help/articles/{id}/publish",post(write))
        .route("/v1/admin/help/articles/{id}/withdraw",post(write))
        .route("/v1/admin/help/articles/{id}/delete",post(write))
        .route("/v1/admin/help/articles/{id}/restore",post(write))
        .route("/v1/admin/help/articles/{id}/history",get(admin))
        .route("/v1/admin/help/articles/{id}/history/{version}",get(admin))
        .route("/v1/admin/help/articles/{id}/history/{version}/restore",post(write))
        .route("/v1/admin/help/options",get(admin))
        .route("/v1/admin/help/categories",post(write))
        .route("/v1/admin/help/categories/{id}",put(write).delete(delete_category))
        .route("/v1/admin/help/categories/{id}/move",post(write))
        .with_state(app)
}
pub fn reply(result: Result<Value>) -> Response {
    match result {
        Ok(v) => Json(ApiResult::success(v)).into_response(),
        Err(Error::Storage) => ApiError::Internal { share:false }.into_response(),
        Err(Error::Permission(code,msg)) => (StatusCode::from_u16(code as u16).unwrap_or(StatusCode::FORBIDDEN),
            Json(ApiResult::fail(code,Some(msg)))).into_response(),
        Err(Error::Api(status,code,message,lines)) => (StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(json!({"error":{"code":code,"message":message,"lines":lines}}))).into_response(),
    }
}
async fn public(State(app): State<App>, route: MatchedPath, Path(params): Path<Params>, query: RawQuery)
    -> std::result::Result<Response,ApiError> {
    let q = match route.as_str() {
        "/v1/help/articles" => Query::All,
        "/v1/help/articles/{id}" => Query::Detail(params["id"].clone()),
        "/v1/help/pages/{key}" => Query::Page(params["key"].clone()),
        _ => Query::Search(parameter(&query,"q").ok_or_else(||ApiError::MissingParameter("q".into()))?),
    };
    let list = matches!(q,Query::All);
    let single = matches!(q,Query::Detail(_));
    Ok(reply(app.public(q).await.and_then(|rows| {
        let mut views = vec![];
        for (a,index,category) in rows {
            let p = a.published.ok_or_else(missing)?;
            let c = p.content;
            let mut view = if list {
                json!({"id":a.id,"title":c.title,"aliases":c.aliases,"revision":p.revision,"published_at":p.published_at})
            } else {
                json!({"id":a.id,"title":c.title,"markdown":c.markdown,"path":format!("/help/{}",a.id),
                    "revision":p.revision,"published_at":p.published_at,"aliases":c.aliases})
            };
            view["category_id"] = category.id.into();
            view["category_name"] = category.name.into();
            view["category_order"] = index.into();
            view["page_keys"] = json!(c.page_keys);
            view["sort_order"] = c.sort_order.into();
            views.push(view);
        }
        if single { views.pop().ok_or_else(missing) } else { Ok(Value::Array(views)) }
    })))
}
fn detail(a: &Article) -> Value {
    let published = a.published.as_ref().map(|p|json!({"revision":p.revision,"published_at":p.published_at,
        "published_by":p.published_by,"history_version":p.history_version}));
    json!({"id":a.id,"status":a.status(),"version":a.version,"working":a.working,"published":published,
        "deleted_by":a.deleted_by,"deleted_at":a.deleted_at,"updated_by":a.updated_by,"updated_at":a.updated_at})
}
fn version(params: &Params) -> std::result::Result<Option<i64>,ApiError> {
    params.get("version").map(|v|v.parse().map_err(|_|ApiError::TypeMismatch(format!(
        "Method parameter 'version': Failed to convert value of type 'java.lang.String' to required type 'long'; For input string: \"{v}\"")))).transpose()
}
async fn admin(State(app): State<App>, p: Authenticated, route: MatchedPath, Path(params): Path<Params>, q: RawQuery)
    -> std::result::Result<Response,ApiError> {
    let source = version(&params)?;
    let history = route.as_str().ends_with("/history");
    let (page,size) = if history {(number(&q,"page",1)?,number(&q,"size",20)?)} else {(1,20)};
    Ok(reply(async {
        app.authorize(p.user_id()).await?;
        if route.as_str().ends_with("/options") {
            let mut categories = app.store.categories().await?;
            categories.push(uncategorized());
            return Ok(json!({"categories":categories,"pages":PAGES.map(|(key,name)|json!({"key":key,"name":name}))}));
        }
        let Some(id) = params.get("id") else {
            return Ok(Value::Array(app.store.articles(None).await?.iter().map(|a| {
                let c = &a.working;
                json!({"id":a.id,"title":c.title,"status":a.status(),"aliases":c.aliases,"category_id":c.category_id,
                    "page_keys":c.page_keys,"sort_order":c.sort_order,"version":a.version,"deleted_by":a.deleted_by,"deleted_at":a.deleted_at})
            }).collect()));
        };
        if let Some(v) = source { return Ok(json!(app.store.revision(id,v).await?)); }
        let article = app.store.find(id).await?;
        if !history { return Ok(detail(&article)); }
        if page<1 || !(1..=100).contains(&size) { return Err(invalid("请提供有效的页码和每页条数")); }
        let offset = (page-1) as u64 * size as u64;
        let (total,rows) = app.store.history(id,offset,size).await?;
        let data = rows.iter().map(|r|json!({"version":r.version,"action":r.action,"actor":r.actor,"created_at":r.created_at})).collect::<Vec<_>>();
        Ok(json!({"has_next":offset+(data.len() as u64)<total,"page":page,"total":total,"data":data}))
    }.await))
}

fn malformed() -> Error { invalid("请求字段缺失或格式不正确") }
fn integer(v: &Value) -> Result<Option<i64>> {
    match v {
        Value::Null => Ok(None),
        Value::String(s) if s.trim().is_empty() => Ok(None),
        Value::String(s) => s.trim().parse().map(Some).map_err(|_|malformed()),
        _ => v.as_i64().map(Some).ok_or_else(malformed),
    }
}
fn draft(v: &Value, create: bool) -> Result<Draft> {
    let text = |k|field(v,k).map_err(|_|malformed());
    let aliases = match v.get("aliases") {
        None => vec![],
        Some(Value::Array(a)) => a.iter().map(|s|match s {
            Value::Null => Ok(None), Value::String(s) => Ok(Some(s.clone())),
            Value::Bool(_) | Value::Number(_) => Ok(Some(s.to_string())), _ => Err(malformed()),
        }).collect::<Result<_>>()?,
        _ => return Err(malformed()),
    };
    let page_keys = match v.get("page_keys") {
        None => None, Some(Value::Null) if !create => None,
        Some(a) => Some(serde_json::from_value(a.clone()).map_err(|_|malformed())?),
    };
    let category_id = match v.get("category_id") {
        None => None, Some(Value::Null) if !create => None, _ => Some(text("category_id")?),
    };
    Ok(Draft {title:text("title")?,aliases,markdown:text("markdown")?,category_id,page_keys,
        sort_order:integer(&v["sort_order"])?.map(i32::try_from).transpose().map_err(|_|malformed())?})
}
fn command(route: &str, id: String, source: Option<i64>, v: Value) -> Result<Command> {
    if !v.is_object() { return Err(malformed()); }
    let text = |k|field(&v,k).map_err(|_|malformed());
    if route.contains("/categories") {
        return Ok(Command::Category(match route.rsplit('/').next() {
            Some("categories") => CategoryChange::Create(text("name")?),
            Some("move") => CategoryChange::Move(id,i32::try_from(integer(&v["delta"])?.unwrap_or(0)).map_err(|_|malformed())?),
            _ => CategoryChange::Rename(id,text("name")?),
        }));
    }
    if route.ends_with("/articles") { return Ok(Command::Create(text("id")?,draft(&v,true)?)); }
    let change = match route.rsplit('/').next() {
        Some("draft") => Change::Save(draft(&v,false)?),
        Some("publish") => Change::Publish,
        Some("withdraw") => Change::Withdraw,
        Some("delete") => Change::Delete,
        Some("restore") => source.map_or(Change::Restore,Change::History),
        _ => return Err(malformed()),
    };
    Ok(Command::Edit(id,integer(&v["expected_version"])?,change))
}
async fn apply(app: App, p: Authenticated, cmd: Result<Command>) -> Response {
    reply(async {
        match app.write(p.user_id(),cmd?).await? {
            Saved::Article(a) => Ok(detail(&a)),
            Saved::Categories(entries) => Ok(json!(entries)),
        }
    }.await)
}
async fn write(State(app): State<App>, p: Authenticated, route: MatchedPath, Path(params): Path<Params>, headers: HeaderMap, body: Body)
    -> std::result::Result<Response,ApiError> {
    let strict = matches!(route.as_str().rsplit('/').next(),Some("articles"|"draft"|"publish"|"withdraw"));
    if !crate::strict::json_media(&headers,!strict) { return Err(ApiError::Internal {share:false}); }
    let source = version(&params)?;
    let cmd = body.map_err(|_|malformed()).and_then(|Json(v)|command(route.as_str(),params.get("id").cloned().unwrap_or_default(),source,v));
    Ok(apply(app,p,cmd).await)
}
async fn delete_category(State(app): State<App>, p: Authenticated, Path(id): Path<String>) -> Response {
    apply(app,p,Ok(Command::Category(CategoryChange::Delete(id)))).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draft_keeps_nullable_fields_and_preserves_long_version() {
        let body = json!({"title":"t","markdown":"x","expected_version":9007199254740993_i64,"unknown":false});
        let cmd = command("/v1/admin/help/articles/{id}/draft","abc".into(),None,body).unwrap();
        assert!(matches!(cmd,Command::Edit(_,Some(9007199254740993),Change::Save(d)) if d.category_id.is_none()));
        assert!(draft(&json!({"title":"x","markdown":"x","aliases":null}),true).is_err());
    }
}
