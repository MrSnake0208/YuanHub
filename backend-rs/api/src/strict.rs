pub(crate) use yuanhub_application::diagnostics::Unique;

pub fn json_media(headers: &axum::http::HeaderMap, suffix: bool) -> bool {
    headers.get(axum::http::header::CONTENT_TYPE).and_then(|v|v.to_str().ok())
        .and_then(|s|s.parse::<mime::Mime>().ok()).is_some_and(|m|
            m.type_()==mime::APPLICATION && (m.subtype()==mime::JSON && m.suffix().is_none()
                || suffix && m.suffix()==Some(mime::JSON)))
}
