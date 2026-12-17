use crate::{
    admin::bind,
    error::ApiError,
    integration::{Reply, bearer, private, required, size, success},
    security::Authenticated,
    user::{Body, number, parameter},
    wire::ApiResult,
};
use axum::{
    Json, Router,
    body::to_bytes,
    extract::{FromRequest, MatchedPath, Multipart, Path, RawQuery, Request, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use serde_json::json;
use std::sync::Arc;
use yuanhub_application::{
    diagnostics::*,
    integration::schema,
    report::{self, Scope},
};
type App = Arc<Service>;
const ROOT: &str = "/open-api/maayuan/diagnostics";
pub fn intake<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    Router::new()
        .route(ROOT, post(upload))
        .route("/open-api/maayuan/diagnostics/intents", post(upload))
        .route(
            "/open-api/maayuan/diagnostics/{eventId}/complete",
            post(upload),
        )
        .with_state(app)
}
fn error(e: Reject, filter: bool) -> Response {
    let mut r = (
        StatusCode::from_u16(e.0).unwrap_or(StatusCode::SERVICE_UNAVAILABLE),
        Json(json!({"error":if filter{"diagnostic_request_rejected"}else{e.1.as_str()}})),
    )
        .into_response();
    if filter {
        r.headers_mut().insert(
            header::CACHE_CONTROL,
            header::HeaderValue::from_static("no-store"),
        );
    }
    if let Some(ttl) = e.2 {
        r.headers_mut().insert(header::RETRY_AFTER, ttl.into());
    }
    r
}
async fn upload(
    State(app): State<App>,
    route: MatchedPath,
    Path(path): Path<Vec<String>>,
    mut req: Request,
) -> Response {
    let owner = match app.authenticate(bearer(req.headers())).await {
        Ok(p) => p,
        Err(e) => return error(e, true),
    };
    let multipart = route.as_str() == ROOT;
    let max = if multipart {
        2 * 1024 * 1024
    } else {
        INTENT_LIMIT
    };
    let headers = req.headers();
    let content = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse::<usize>().ok())
        .is_some_and(|n| n > max)
    {
        return error(reject(413, ""), true);
    }
    if if multipart {
        !content
            .to_ascii_lowercase()
            .starts_with("multipart/form-data;")
    } else {
        !content
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .eq_ignore_ascii_case("application/json")
    } {
        return error(reject(400, ""), true);
    }
    let Ok(bytes) = to_bytes(std::mem::take(req.body_mut()), max).await else {
        return error(reject(413, ""), true);
    };
    let out = if multipart {
        *req.body_mut() = bytes.into();
        match parts(req).await {
            Ok((manifest, files)) => app.receive(&owner, &manifest, files).await,
            Err(e) => Err(e),
        }
    } else if let Some(id) = path.first() {
        app.complete(&owner, id, &bytes).await
    } else {
        app.intent(&owner, &bytes).await
    };
    let cache = [(header::CACHE_CONTROL, "no-store")];
    match out {
        Ok(receipt) => (cache, Json(receipt)).into_response(),
        Err(Reject(409, msg, _)) if msg == "direct_upload_unavailable" => (
            StatusCode::CONFLICT,
            cache,
            Json(json!({"status":"direct_upload_unavailable"})),
        )
            .into_response(),
        Err(e) => error(e, false),
    }
}
async fn parts(req: Request) -> Result<(Vec<u8>, Vec<Vec<u8>>)> {
    let mut form = Multipart::from_request(req, &())
        .await
        .map_err(|_| reject(400, "Invalid multipart boundary"))?;
    let mut manifest = None;
    let mut files = vec![];
    let mut n = 0;
    let malformed = |_| reject(400, "Invalid multipart body");
    while let Some(field) = form.next_field().await.map_err(malformed)? {
        n += 1;
        if n > 4 {
            return Err(reject(400, "Invalid multipart parts"));
        }
        let h = field.headers();
        if !h
            .get(header::CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.split(';').next() == Some("form-data"))
            || h.get_all(header::CONTENT_DISPOSITION).iter().count() != 1
            || h.get("content-transfer-encoding").is_some_and(|e| {
                !e.as_bytes().eq_ignore_ascii_case(b"binary")
                    && !e.as_bytes().eq_ignore_ascii_case(b"8bit")
            })
        {
            return Err(reject(400, "Invalid multipart disposition/encoding"));
        }
        let mime = field
            .content_type()
            .unwrap_or_default()
            .split(';')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match field.name() {
            Some("manifest") => {
                if manifest.is_some() || mime != "application/json" {
                    return Err(reject(400, "Invalid manifest part"));
                }
                let bytes = field.bytes().await.map_err(malformed)?;
                if bytes.len() > MANIFEST_LIMIT {
                    return Err(reject(413, "manifest exceeds 64 KiB"));
                }
                manifest = Some(bytes.to_vec());
            }
            Some("files") => {
                if mime != "image/jpeg" {
                    return Err(reject(422, "Expected JPEG"));
                }
                let bytes = field.bytes().await.map_err(malformed)?;
                if bytes.len() > IMAGE_LIMIT as usize {
                    return Err(reject(413, "JPEG exceeds 512 KiB"));
                }
                files.push(bytes.to_vec());
            }
            _ => return Err(reject(400, "Unknown multipart field")),
        }
    }
    if n == 0 {
        return Err(reject(400, "Invalid multipart parts"));
    }
    Ok((
        manifest.ok_or_else(|| reject(400, "Missing manifest"))?,
        files,
    ))
}
pub fn routes<S: Clone + Send + Sync + 'static>(app: App) -> Router<S> {
    Router::new()
        .route("/v1/admin/maayuan-diagnostics/issues", get(list))
        .route(
            "/v1/admin/maayuan-diagnostics/issues/{id}",
            get(detail).patch(update),
        )
        .route("/v1/admin/maayuan-diagnostics/events/{eventId}", get(event))
        .route(
            "/v1/admin/maayuan-diagnostics/events/{eventId}/media/{assetId}",
            get(media),
        )
        .route(
            "/v1/admin/maayuan-diagnostics/events/{eventId}/log",
            get(log),
        )
        .route("/open-api/maayuan-diagnostics/issues", get(list))
        .route("/open-api/maayuan-diagnostics/issues/{id}", get(detail))
        .route("/open-api/maayuan-diagnostics/events/{eventId}", get(event))
        .route(
            "/open-api/maayuan-diagnostics/events/{eventId}/media/{assetId}",
            get(media),
        )
        .route(
            "/open-api/maayuan-diagnostics/issues/{id}/analysis",
            put(analysis),
        )
        .route(
            "/v1/operator/panel-contribution/submissions/{id}/images/{index}",
            get(contribution),
        )
        .route(
            "/v1/operator/panel-contribution/submissions/{id}/images/{index}/url",
            get(contribution),
        )
        .with_state(app)
}
async fn access(
    app: &App,
    path: &MatchedPath,
    h: &HeaderMap,
    p: Option<Authenticated>,
    media: bool,
) -> report::Result<Option<String>> {
    if path.as_str().starts_with("/open-api/") {
        Ok(Some(
            app.open(bearer(h), Scope::DiagnosticRead, media).await?,
        ))
    } else {
        app.center
            .require_access(p.ok_or_else(|| report::forbidden("请先登录"))?.user_id())
            .await?;
        Ok(None)
    }
}
async fn list(
    State(app): State<App>,
    path: MatchedPath,
    h: HeaderMap,
    p: Option<Authenticated>,
    q: RawQuery,
) -> Reply {
    let admin = path.as_str().starts_with("/v1/");
    let get = |k: &str| parameter(&q, k);
    let default = |k: &str, d: &str| get(k).filter(|v| !v.is_empty()).unwrap_or_else(|| d.into());
    let filter = Filter {
        status: default("status", "NEW"),
        reason: get("reason"),
        q: get("q"),
        sort: default("sort", "lastSeen"),
        page: number(&q, "page", 1)?,
        size: number(&q, if admin { "pageSize" } else { "page_size" }, 20)?,
        feature: get("feature").filter(|_| admin),
        version: get("resourceVersion").filter(|_| admin),
    };
    access(&app, &path, &h, p, false).await?;
    success(app.center.list(filter, admin).await?)
}
async fn detail(
    State(app): State<App>,
    path: MatchedPath,
    h: HeaderMap,
    p: Option<Authenticated>,
    Path(id): Path<String>,
    q: RawQuery,
) -> Reply {
    let admin = access(&app, &path, &h, p, false).await?.is_none();
    success(
        app.center
            .detail(
                &id,
                parameter(&q, "resourceVersion")
                    .as_deref()
                    .filter(|_| admin),
                admin,
            )
            .await?,
    )
}
async fn event(
    State(app): State<App>,
    path: MatchedPath,
    h: HeaderMap,
    p: Option<Authenticated>,
    Path(id): Path<String>,
) -> Reply {
    let admin = access(&app, &path, &h, p, false).await?.is_none();
    let v = app.center.event(&id, admin).await?;
    if admin { private(v) } else { success(v) }
}
async fn media(
    State(app): State<App>,
    path: MatchedPath,
    h: HeaderMap,
    p: Option<Authenticated>,
    Path((id, asset)): Path<(String, String)>,
) -> Reply {
    let actor = access(&app, &path, &h, p, true).await?;
    let f = app.center.media(&id, &asset, actor.as_deref()).await?;
    let name = f.name.replace(['\r', '\n', '"', '\\'], "_");
    Ok((
        [
            (header::CACHE_CONTROL, "no-store, private".into()),
            (header::CONTENT_TYPE, f.mime),
            (header::CONTENT_LENGTH, f.bytes.len().to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        f.bytes,
    )
        .into_response())
}
async fn log(State(app): State<App>, p: Authenticated, Path(id): Path<String>) -> Reply {
    app.center.require_access(p.user_id()).await?;
    Ok((
        [
            (header::CACHE_CONTROL, "no-store, private"),
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
        ],
        app.center.log(&id).await?,
    )
        .into_response())
}
async fn update(
    State(app): State<App>,
    p: Authenticated,
    Path(id): Path<String>,
    q: RawQuery,
    body: Body,
) -> Reply {
    let v: Update = bind(body)?;
    if !matches!(v.status.as_str(), "NEW" | "FIXED" | "IGNORED") {
        return Err(schema("must match \"NEW|FIXED|IGNORED\"").into());
    }
    if let Some(s) = &v.note {
        size(s.encode_utf16().count(), 0, 4000)?;
    }
    app.center.require_access(p.user_id()).await?;
    success(
        app.center
            .update(
                &id,
                p.user_id(),
                v,
                parameter(&q, "resourceVersion").as_deref(),
            )
            .await?,
    )
}
async fn analysis(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
    body: Body,
) -> Reply {
    let v: Analysis = bind(body)?;
    required(&v.summary, 4000)?;
    required(&v.suggested_action, 40)?;
    required(&v.source, 40)?;
    if let Some(s) = &v.model {
        size(s.encode_utf16().count(), 0, 120)?;
    }
    app.open(bearer(&h), Scope::DiagnosticWrite, false).await?;
    success(app.center.analysis(&id, v).await?)
}
async fn contribution(
    State(app): State<App>,
    p: Authenticated,
    path: MatchedPath,
    Path((id, index)): Path<(String, i32)>,
) -> std::result::Result<Response, ApiError> {
    let url = path.as_str().ends_with("/url");
    let image = app
        .center
        .contribution(p.user_id(), &id, index as usize, url)
        .await?;
    let cache = [(header::CACHE_CONTROL, "no-store")];
    Ok(match image {
        Contribution::Url(s, _) if !url => (
            StatusCode::TEMPORARY_REDIRECT,
            [
                (header::LOCATION, s),
                (header::CACHE_CONTROL, "no-store".into()),
            ],
        )
            .into_response(),
        Contribution::Url(s, t) => (
            cache,
            Json(ApiResult::success(json!({"url":s,"expires_at":t}))),
        )
            .into_response(),
        Contribution::Local(None) => (
            cache,
            Json(ApiResult::success(json!({"url":null,"expires_at":null}))),
        )
            .into_response(),
        Contribution::Local(Some(f)) => (
            [
                (header::CACHE_CONTROL, "no-store".into()),
                (header::CONTENT_DISPOSITION, "inline".into()),
                (header::CONTENT_TYPE, f.mime),
                (header::CONTENT_LENGTH, f.bytes.len().to_string()),
            ],
            f.bytes,
        )
            .into_response(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quota_response_preserves_retry_and_filter_privacy() {
        let r = error(
            Reject(429, "Diagnostic quota exceeded".into(), Some(37)),
            true,
        );
        assert_eq!(r.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(r.headers()[header::RETRY_AFTER], "37");
        assert_eq!(r.headers()[header::CACHE_CONTROL], "no-store");
    }
}
