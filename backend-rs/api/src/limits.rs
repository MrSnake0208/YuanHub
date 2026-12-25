//! Servlet envelopes are content-specific. JSON routes supply their own read budgets.
use crate::error::ApiError;
use axum::{
    body::{Body, Bytes, to_bytes},
    extract::{FromRequest, Multipart, Request, State},
    http::{Method, header},
    middleware::Next,
    response::Response,
};

#[derive(Clone, Copy)]
pub struct Limits {
    pub file: usize,
    pub multipart: usize,
    pub form: usize,
    pub parts: usize,
}

#[derive(Clone)]
pub struct Part {
    pub name: Option<String>,
    pub filename: Option<String>,
    pub content_type: Option<String>,
    pub bytes: Bytes,
}

#[derive(Clone)]
pub struct Parts(pub Vec<Part>);

/// Multipart handlers receive Extension<Parts>. The request is consumed only once.
pub async fn enforce(State(limits): State<Limits>, mut req: Request, next: Next) -> Result<Response, ApiError> {
    // Website diagnostics enforce their own smaller envelope after account and quota checks.
    if req.extensions().get::<axum::extract::MatchedPath>().is_some_and(|p| p.as_str() == crate::diagnostics::REWARD_ROUTE) {
        return Ok(next.run(req).await);
    }
    let media = req.headers().get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok()).unwrap_or_default()
        .split(';').next().unwrap_or_default().trim();
    let multipart = media.eq_ignore_ascii_case("multipart/form-data");
    let form = req.method() == Method::POST && media.eq_ignore_ascii_case("application/x-www-form-urlencoded");
    if !multipart && !form {
        return Ok(next.run(req).await);
    }

    let max = if multipart { limits.multipart } else { limits.form };
    if req.headers().get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<usize>().ok()).is_some_and(|size| size > max)
    {
        return Err(ApiError::UploadTooLarge);
    }
    let body = std::mem::take(req.body_mut());
    let bytes = to_bytes(body, max).await.map_err(|_| ApiError::UploadTooLarge)?;
    if multipart {
        let mut input = Request::new(Body::from(bytes));
        axum::extract::DefaultBodyLimit::max(max).apply(&mut input);
        input.headers_mut().insert(header::CONTENT_TYPE, req.headers()[header::CONTENT_TYPE].clone());
        let mut fields = Multipart::from_request(input, &()).await.map_err(|_| ApiError::BadMultipart)?;
        let mut parts = Vec::new();
        let mut text_size = 0;
        while let Some(field) = fields.next_field().await.map_err(|_| ApiError::BadMultipart)? {
            if parts.len() == limits.parts {
                return Err(ApiError::BadMultipart);
            }
            let name = field.name().map(str::to_owned);
            let filename = field.file_name().map(str::to_owned);
            let content_type = field.content_type().map(str::to_owned);
            let data = field.bytes().await.map_err(|_| ApiError::BadMultipart)?;
            if filename.is_none() {
                text_size += data.len();
            }
            if data.len() > limits.file || text_size > limits.form {
                return Err(ApiError::UploadTooLarge);
            }
            parts.push(Part { name, filename, content_type, bytes: data });
        }
        req.extensions_mut().insert(Parts(parts));
    } else {
        *req.body_mut() = Body::from(bytes);
    }
    Ok(next.run(req).await)
}
