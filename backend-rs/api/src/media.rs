use crate::{error::ApiError,limits::Parts,security::Authenticated,wire::ApiResult};
use axum::{Json,Router,Extension,body::Body,extract::{MatchedPath,Path,RawQuery,State},
    http::{HeaderMap,HeaderValue,Uri,StatusCode,header},response::{IntoResponse,Response},routing::{get,post}};
use serde_json::json;
use std::{sync::Arc,time::UNIX_EPOCH};
use tokio_util::io::ReaderStream;
use tokio::io::{AsyncReadExt,AsyncSeekExt};
use yuanhub_application::media::*;

type App = Arc<Service>;
pub fn upload_route<S: Clone+Send+Sync+'static>(app: App) -> Router<S> {
    Router::new().route("/v1/media/upload",post(upload)).with_state(app)
}
pub fn static_routes<S: Clone+Send+Sync+'static>(app: App) -> Router<S> {
    Router::new()
        .route("/media/{*path}",get(resource))
        .route("/avatar/{*path}",get(resource))
        .route("/xinzhi/{*path}",get(resource))
        .route("/portraits/{*path}",get(resource))
        .with_state(app)
}
fn purpose(query: RawQuery, parts: &Parts) -> std::result::Result<Purpose,ApiError> {
    let values = |key: &str| {
        let query = url::form_urlencoded::parse(query.0.as_deref().unwrap_or_default().as_bytes())
            .filter(|(k,_)|k==key).map(|(_,v)|v.into_owned());
        let fields = parts.0.iter().filter(|f|f.filename.is_none() && f.name.as_deref()==Some(key))
            .map(|f|String::from_utf8_lossy(&f.bytes).into_owned());
        query.chain(fields).collect::<Vec<_>>()
    };
    if values("purpose").first().is_some_and(|s|s=="help") {
        let ids = values("articleId");
        return Ok(Purpose::Help((!ids.is_empty()).then(||ids.join(","))));
    }
    let feedback = values("feedback");
    let v = feedback.first().map_or("",String::as_str);
    match v.trim().to_ascii_lowercase().as_str() {
        "true"|"yes"|"on"|"1" => Ok(Purpose::Feedback),
        ""|"false"|"no"|"off"|"0" => Ok(Purpose::Public),
        _ => Err(ApiError::TypeMismatch(format!("Method parameter 'feedback': Invalid boolean value [{v}]"))),
    }
}
async fn upload(State(app): State<App>, p: Authenticated, q: RawQuery, parts: Option<Extension<Parts>>)
    -> std::result::Result<Response,ApiError> {
    let Extension(parts) = parts.ok_or(ApiError::Internal {share:false})?;
    let f = parts.0.iter().find(|f|f.name.as_deref()==Some("file") && f.filename.is_some())
        .ok_or_else(||ApiError::MissingPart("file".into()))?;
    let file = Upload {name:f.filename.as_deref().unwrap_or_default(),mime:f.content_type.as_deref().unwrap_or_default(),bytes:&f.bytes};
    match app.upload(p.user_id(),file,purpose(q,&parts)?).await {
        Ok(a) => Ok(Json(ApiResult::success(json!({"id":a.id,"kind":a.kind(),"name":a.name,
            "url":a.url(&app.base),"mime":a.mime,"size":a.size,"created_at":a.created}))).into_response()),
        Err(Error::Help(e)) => Ok(crate::help::reply(Err(e))),
        Err(Error::Disabled) => Err(ApiError::FeatureDisabled(Some("publicMediaUpload"))),
        Err(Error::Storage) => Err(ApiError::Internal {share:false}),
        Err(Error::Status(code,msg)) => Err(ApiError::ResponseStatus(code,Some(msg))),
    }
}
async fn resource(State(app): State<App>, route: MatchedPath, Path(path): Path<String>, uri: Uri, request_headers: HeaderMap)
    -> std::result::Result<Response,ApiError> {
    let (root,seconds) = match route.as_str() {
        "/media/{*path}" => (Root::Media,3600),
        "/avatar/{*path}" => (Root::Avatar,86400),
        "/xinzhi/{*path}" => (Root::Xinzhi,300),
        "/portraits/{*path}" => (Root::Portraits,300),
        _ => return Err(ApiError::Forbidden),
    };
    let path = path.trim_end_matches('/');
    let missing = ||ApiError::MissingResource(uri.path().splitn(3, '/').nth(2)
        .unwrap_or_default().trim_end_matches('/').into());
    let file = match app.store.open(root,path).await {
        Ok(file) => file,
        Err(_) if path.rsplit_once('.').is_some_and(|(_,ext)|ext.eq_ignore_ascii_case("log")) => {
            // Spring protects JSON errors on download-like paths from reflected file downloads.
            let mut response = missing().into_response();
            response.headers_mut().insert(header::CONTENT_DISPOSITION, HeaderValue::from_static("inline;filename=f.txt"));
            return Ok(response);
        }
        Err(_) => return Err(missing()),
    };
    let meta = file.metadata().map_err(|_|missing())?;
    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL,format!("max-age={seconds}").parse().map_err(|_| ApiError::Internal { share: false })?);
    if let Ok(time) = meta.modified() && time>=UNIX_EPOCH {
        headers.insert(header::LAST_MODIFIED,httpdate::fmt_http_date(time).parse().map_err(|_| ApiError::Internal { share: false })?);
        if request_headers.get(header::IF_MODIFIED_SINCE).and_then(|h|h.to_str().ok())
            .and_then(|v|httpdate::parse_http_date(v).ok()).is_some_and(|since|
                time.duration_since(since).map_or(true,|d|d.as_secs()==0)) {
            return Ok((StatusCode::NOT_MODIFIED,headers).into_response());
        }
    }
    headers.insert(header::CONTENT_TYPE,mime_guess::from_path(path).first_or_octet_stream().as_ref().parse().map_err(|_| ApiError::Internal { share: false })?);
    headers.insert(header::ACCEPT_RANGES,HeaderValue::from_static("bytes"));
    let mut file = tokio::fs::File::from_std(file);
    let len = meta.len();
    if let Some(raw) = request_headers.get(header::RANGE).and_then(|v|v.to_str().ok())
        && !raw.contains(',') {
        let Some((start,end)) = range(raw,len) else {
            headers.insert(header::CONTENT_RANGE,format!("bytes */{len}").parse().map_err(|_| ApiError::Internal { share: false })?);
            return Ok((StatusCode::RANGE_NOT_SATISFIABLE,headers).into_response());
        };
        file.seek(std::io::SeekFrom::Start(start)).await.map_err(|_|missing())?;
        headers.insert(header::CONTENT_RANGE,format!("bytes {start}-{end}/{len}").parse().map_err(|_| ApiError::Internal { share: false })?);
        headers.insert(header::CONTENT_LENGTH,(end-start+1).into());
        let stream = ReaderStream::new(file.take(end-start+1));
        return Ok((StatusCode::PARTIAL_CONTENT,headers,Body::from_stream(stream)).into_response());
    }
    headers.insert(header::CONTENT_LENGTH,len.into());
    Ok((headers,Body::from_stream(ReaderStream::new(file))).into_response())
}
pub(crate) fn range(value: &str,len: u64) -> Option<(u64,u64)> {
    let (first,last) = value.strip_prefix("bytes=")?.trim().split_once('-')?;
    let max = len.checked_sub(1)?;
    let start = if first.is_empty() { len.saturating_sub(last.parse().ok()?) } else { first.parse().ok()? };
    let end = if first.is_empty() || last.is_empty() { max } else { max.min(last.parse().ok()?) };
    (start<=end).then_some((start,end))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::Part;

    #[test]
    fn static_ranges_are_bounded_by_actual_length() {
        assert_eq!(range("bytes=-2",10),Some((8,9)));
        assert_eq!(range("bytes=5-30",10),Some((5,9)));
        assert_eq!(range("bytes=10-",10),None);
        assert_eq!(range("bytes=0-",0),None);
    }

    #[test]
    fn help_dispatch_precedes_feedback_and_reads_multipart_parameters() {
        let parts = Parts(vec![Part {name:Some("articleId".into()),filename:None,content_type:None,bytes:"guide".into()}]);
        let q = RawQuery(Some("purpose=help&feedback=true".into()));
        assert!(matches!(purpose(q,&parts),Ok(Purpose::Help(Some(id))) if id=="guide"));
        assert!(matches!(purpose(RawQuery(Some("feedback=yes".into())),&parts),Ok(Purpose::Feedback)));
        assert!(matches!(purpose(RawQuery(None),&parts),Ok(Purpose::Public)));
    }
}
