use crate::{account::{BODY_LIMIT, success, version}, error::ApiError, security::Authenticated};
use axum::{
    Json, Router, body::to_bytes, extract::{MatchedPath, Request, State}, http::{StatusCode, header},
    response::{IntoResponse, Response}, routing::{get, post},
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::json;
use std::sync::Arc;
use yuanhub_application::{account::*, sharing::Change};

type App = Arc<Service>;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/v1/star/share/view/{code}",get(public_view))
        .route("/v1/star/share/view",post(public_view))
        .route("/v1/operator/share",get(operator).put(operator).delete(operator))
        .route("/v1/operator/share/regenerate",post(operator))
        .route("/v1/operator/share/view/{shareCode}",get(public_view))
        .route("/v1/operator/share/view",post(public_view))
        .route("/v1/accounts/share", get(manage).patch(manage).delete(manage))
        .route("/v1/accounts/share/regenerate", post(manage))
        .route("/v1/accounts/share/v2", get(manage).patch(manage).delete(manage))
        .route("/v1/accounts/share/v2/confirm-view", post(manage))
        .route("/v1/accounts/share/v2/preview-content", post(manage))
        .route("/v1/accounts/share/v2/confirm-content", post(manage))
        .route("/v1/accounts/share/v2/regenerate", post(manage))
        .route("/user/share-revocation/verify", post(revoke))
        .route("/user/share-revocation/prepare", post(revoke))
        .route("/user/share-revocation/confirm", post(revoke))
        .route("/user/share-revocation/receipt", post(revoke))
}

pub(crate) fn failure(Error(status, code, message): Error) -> Response {
    if code == STORAGE.1 { return ApiError::Internal { share: true }.into_response(); }
    if code == "feature_disabled" { return ApiError::FeatureDisabled(Some(message)).into_response(); }
    (StatusCode::from_u16(status).unwrap_or(StatusCode::SERVICE_UNAVAILABLE), [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"error":{"code":code,"message":message,"record_id":null,"entry_id":null,"operator_id":null,"field_path":null}}))).into_response()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Legacy { scope: String, enabled: bool }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scope { scope: String, enabled: bool, acknowledged: bool }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct View { view: String, closed_at: i64 }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Content { preview: String }

async fn strict<T: DeserializeOwned>(req: Request, limit: usize, error: Error) -> Result<T> {
    let bytes = to_bytes(req.into_body(), limit).await.map_err(|_| error)?;
    if !bytes.trim_ascii_start().starts_with(b"{") { return Err(error); }
    serde_json::from_slice(&bytes).map_err(|_| error)
}

async fn operator(State(app):State<App>,p:Authenticated,req:Request)->Response{
    let id=match crate::strict::parameter(&req,"account_id"){Ok(id)=>id,Err(e)=>return e.into_response()};
    app.legacy_operator(p.principal(),&id,req.method().as_str()).await.map_or_else(failure,success)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PublicCode{code:String}

async fn public_view(State(app):State<App>,axum::extract::Path(path):axum::extract::Path<std::collections::HashMap<String,String>>,p:Option<Authenticated>,route:MatchedPath,req:Request)->Response{
    use axum::body::Body;
    use futures_util::StreamExt;
    let view=if route.as_str().starts_with("/v1/star/"){"star"}else{"operator"};
    let lease = match app.enter_view(view).await {
        Ok(lease) => lease,
        Err(e) => {
            let mut response = failure(e);
            // ShareWebConfiguration sets privacy headers before acquiring the read lock.
            response.headers_mut().insert(header::CACHE_CONTROL, header::HeaderValue::from_static("private, no-store"));
            return response;
        }
    };
    let response=async {
        let code=if req.method()==axum::http::Method::POST{
            if !crate::strict::json_media(req.headers(),false){return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response()}
            if req.uri().query().is_some(){return failure(NOT_SHARED)}
            match strict::<PublicCode>(req,2048,NOT_SHARED).await{Ok(v)=>v.code,Err(e)=>return failure(e)}
        }else{path.get(if view=="star"{"code"}else{"shareCode"}).cloned().unwrap_or_default()};
        match app.view(&code,&lease,p.as_ref().map(Authenticated::principal)).await{
            Ok(data)=>success(data),
            Err(e) if e==NOT_SHARED||e.1=="feature_disabled"=>failure(e),
            Err(_)=>failure(UNAVAILABLE)
        }
    }.await;
    let (mut parts,body)=response.into_parts();
    parts.headers.insert(header::CACHE_CONTROL,header::HeaderValue::from_static("private, no-store"));
    // Keep the read lease on the body through EOF or cancellation, including errors.
    let stream=body.into_data_stream().map(move|item|{let _guard=&lease;item});
    Response::from_parts(parts,Body::from_stream(stream))
}

async fn manage(State(app): State<App>, p: Authenticated, route: MatchedPath, req: Request) -> Response {
    let ids: Vec<_> = url::form_urlencoded::parse(req.uri().query().unwrap_or_default().as_bytes())
        .filter(|(key, _)| key == "account_id").map(|(_, value)| value.into_owned()).collect();
    if ids.is_empty() { return ApiError::MissingParameter("account_id".into()).into_response(); }
    let id = ids.join(",");
    let version = version(req.headers());
    let path = route.as_str();
    let legacy = !path.starts_with("/v1/accounts/share/v2");
    let result = async {
        let op = match (req.method().as_str(), path) {
            ("GET" | "HEAD", _) => return app.settings_for(p.principal(), &id, legacy).await,
            ("DELETE", _) => Change::Revoke,
            ("PATCH", _) if legacy => {
                let body: Legacy = strict(req, BODY_LIMIT, Error(422, "schema_validation_failed", "Invalid request")).await?;
                Change::Scope(body.scope, body.enabled, false)
            }
            ("PATCH", _) => {
                let body: Scope = strict(req, 2048, INVALID).await?;
                Change::Scope(body.scope, body.enabled, body.acknowledged)
            }
            ("POST", "/v1/accounts/share/v2/preview-content") => return app.preview(p.principal(), &id, version.as_deref()).await,
            ("POST", "/v1/accounts/share/v2/confirm-view") => {
                let body: View = strict(req, 2048, INVALID).await?;
                Change::ConfirmView(body.view, body.closed_at)
            }
            ("POST", "/v1/accounts/share/v2/confirm-content") => {
                Change::ConfirmContent(strict::<Content>(req, 2048, INVALID).await?.preview)
            }
            ("POST", _) if path.ends_with("/regenerate") => Change::Rotate,
            _ => return Err(INVALID),
        };
        app.change(p.principal(), &id, version.as_deref(), op, legacy).await
    }.await;
    result.map_or_else(failure, success)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Verify { password: String }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Prepare { selection: String }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirm { intent: String }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt { request: String }

const BAD: Error = Error(400, "invalid_request", "请检查请求");

async fn revoke(State(app): State<App>, p: Authenticated, route: MatchedPath, req: Request) -> Response {
    let result = async {
        if req.uri().query().is_some() || (!route.as_str().ends_with("/confirm") && req.headers().contains_key(header::IF_MATCH)) {
            return Err(BAD);
        }
        let token = p.principal();
        match route.as_str() {
            "/user/share-revocation/verify" => {
                let input: Verify = strict(req, 4096, BAD).await?;
                if input.password.is_empty() { return Err(BAD); }
                app.verify(token, input.password).await
            }
            "/user/share-revocation/prepare" => {
                let input: Prepare = strict(req, 4096, BAD).await?;
                if !reference(&input.selection) { return Err(BAD); }
                app.prepare(token, &input.selection).await
            }
            "/user/share-revocation/confirm" => {
                let header = version(req.headers());
                if strict::<Confirm>(req, 4096, BAD).await?.intent != "revoke_all" { return Err(BAD); }
                let confirmation = header.as_deref().and_then(|s| s.strip_prefix('"')?.strip_suffix('"'))
                    .filter(|s| reference(s)).ok_or(REFRESH)?;
                app.confirm(token, confirmation).await
            }
            "/user/share-revocation/receipt" => {
                let input: Receipt = strict(req, 4096, BAD).await?;
                if !reference(&input.request) { return Err(BAD); }
                app.receipt(token, &input.request).await
            }
            _ => Err(BAD),
        }
    }.await;
    match result {
        Ok(data) => success(data),
        Err(e) => {
            let (status, code) = if matches!(e, STORAGE | CONFLICT | DUPLICATE) { (503, "revocation_unavailable") }
                else { (e.0, e.1) };
            (StatusCode::from_u16(status).unwrap_or(StatusCode::SERVICE_UNAVAILABLE),
                [(header::CACHE_CONTROL, "private, no-store")], Json(json!({"error":{"code":code}}))).into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_commands_reject_duplicate_unknown_and_coerced_fields() {
        for raw in [r#"{"intent":"revoke_all","intent":"revoke_all"}"#, r#"{"intent":"x","extra":1}"#,
            r#"{"intent":"x"} {}"#, r#"{"intent":true}"#] {
            assert!(serde_json::from_str::<Confirm>(raw).is_err());
        }
        assert!(serde_json::from_str::<View>(r#"{"view":"star","closed_at":1.0}"#).is_err());
    }
}
