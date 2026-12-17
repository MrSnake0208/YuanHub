pub(crate) use yuanhub_application::diagnostics::Unique;

// Without Content-Type or a body Spring fails consumes matching before controller advice.
// Endpoints without consumes instead report a missing required body through their own advice.
pub fn untyped_empty(req: &axum::extract::Request) -> bool {
    use axum::body::HttpBody;
    !req.headers().contains_key(axum::http::header::CONTENT_TYPE) && req.body().is_end_stream()
}

pub fn json_media(headers: &axum::http::HeaderMap, suffix: bool) -> bool {
    headers.get(axum::http::header::CONTENT_TYPE).and_then(|v|v.to_str().ok())
        .and_then(|s|s.parse::<mime::Mime>().ok()).is_some_and(|m|
            m.type_()==mime::APPLICATION && (m.subtype()==mime::JSON && m.suffix().is_none()
                || suffix && m.suffix()==Some(mime::JSON)))
}

pub async fn object(req: axum::extract::Request) -> Result<serde_json::Value, crate::error::ApiError> {
    use crate::error::ApiError;
    let invalid = || ApiError::Internal { share: false };
    if !json_media(req.headers(), true) { return Err(invalid()); }
    let bytes = axum::body::to_bytes(req.into_body(), 1024 * 1024).await.map_err(|_| ApiError::UploadTooLarge)?;
    serde_json::from_slice::<serde_json::Value>(&bytes).ok().filter(|v| v.is_object()).ok_or_else(invalid)
}

pub fn parameter(req: &axum::extract::Request, key: &str) -> Result<String, crate::error::ApiError> {
    let values: Vec<_> = url::form_urlencoded::parse(req.uri().query().unwrap_or_default().as_bytes())
        .filter(|(name, _)| name == key).map(|(_, v)| v.into_owned()).collect();
    if values.is_empty() { return Err(crate::error::ApiError::MissingParameter(key.into())); }
    Ok(values.join(","))
}
