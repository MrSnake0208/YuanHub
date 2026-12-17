use serde::{Deserialize, Deserializer, de::{MapAccess, SeqAccess, Visitor, Error as _}};
use serde_json::Value;
use std::fmt;

// Parse the original map stream before Value can collapse duplicate names.
pub(crate) struct Unique(pub Value);
impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self,D::Error> {
        struct Tree;
        impl<'de> Visitor<'de> for Tree {
            type Value = Unique;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("JSON") }
            fn visit_map<M: MapAccess<'de>>(self, mut m: M) -> Result<Unique,M::Error> {
                let mut out = serde_json::Map::new();
                while let Some(k) = m.next_key::<String>()? {
                    if out.contains_key(&k) { return Err(M::Error::custom("duplicate key")); }
                    out.insert(k, m.next_value::<Unique>()?.0);
                }
                Ok(Unique(Value::Object(out)))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Unique,A::Error> {
                let mut out = Vec::new();
                while let Some(v) = a.next_element::<Unique>()? { out.push(v.0); }
                Ok(Unique(Value::Array(out)))
            }
            fn visit_unit<E>(self) -> Result<Unique,E> { Ok(Unique(Value::Null)) }
            fn visit_str<E>(self, s: &str) -> Result<Unique,E> { Ok(Unique(s.into())) }
            fn visit_bool<E>(self, v: bool) -> Result<Unique,E> { Ok(Unique(v.into())) }
            fn visit_i64<E>(self, v: i64) -> Result<Unique,E> { Ok(Unique(v.into())) }
            fn visit_u64<E>(self, v: u64) -> Result<Unique,E> { Ok(Unique(v.into())) }
            fn visit_f64<E>(self, v: f64) -> Result<Unique,E> { Ok(Unique(v.into())) }
        }
        d.deserialize_any(Tree)
    }
}

pub fn json_media(headers: &axum::http::HeaderMap, suffix: bool) -> bool {
    headers.get(axum::http::header::CONTENT_TYPE).and_then(|v|v.to_str().ok())
        .and_then(|s|s.parse::<mime::Mime>().ok()).is_some_and(|m|
            m.type_()==mime::APPLICATION && (m.subtype()==mime::JSON && m.suffix().is_none()
                || suffix && m.suffix()==Some(mime::JSON)))
}
