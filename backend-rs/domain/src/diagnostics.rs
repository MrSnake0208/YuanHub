pub use crate::strict::Unique;
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, Utc};
use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, value::RawValue};
mod validation;
mod reward;
pub use reward::{REWARD, Reward};
// Frame each original part separately, before image conversion.
pub fn submission_digest(user: &str, account: &str, kind: &str, manifest: &[u8], files: &[Vec<u8>]) -> String {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    for part in [user.as_bytes(), account.as_bytes(), kind.as_bytes(), manifest].into_iter().chain(files.iter().map(Vec::as_slice)) {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part);
    }
    hex::encode(hash.finalize())
}

pub const INTENT_LIMIT: usize = 68 * 1024;
pub const MANIFEST_LIMIT: usize = 64 * 1024;
pub const LOG_LIMIT: i64 = 4 * 1024 * 1024;
pub const IMAGE_LIMIT: i64 = 524288;
#[derive(Debug)]
pub struct Reject(pub u16, pub String, pub Option<i64>);
pub type Result<T> = std::result::Result<T, Reject>;
pub fn reject(code: u16, msg: &'static str) -> Reject {
    Reject(code, msg.into(), None)
}
pub fn unavailable<E>(_: E) -> Reject {
    reject(503, "diagnostic_temporarily_unavailable")
}
fn invalid() -> Reject {
    reject(422, "Invalid diagnostic field")
}
fn one() -> i32 {
    1
}
fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> std::result::Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}

#[derive(Serialize)]
pub struct Score(Box<RawValue>);
impl<'de> Deserialize<'de> for Score {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let v = Box::<RawValue>::deserialize(d)?;
        if !matches!(v.get().as_bytes().first(), Some(b'-' | b'0'..=b'9')) {
            return Err(serde::de::Error::custom("numeric score required"));
        }
        Ok(Self(v))
    }
}
impl Score {
    pub fn raw(&self) -> &str {
        self.0.get()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema_version: i32,
    pub event_id: String,
    pub run_id: String,
    pub feature: String,
    pub client: Client,
    pub catalog: Catalog,
    pub occurred_at: String,
    pub outcome: String,
    pub issues: Vec<Issue>,
    #[serde(default)]
    pub images: Vec<Image>,
    #[serde(default)]
    pub trace: Vec<Step>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bag_cells: Option<Vec<Cell>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub star_summary: Option<Star>,
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub reward: Option<Reward>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Client {
    pub resource_version: String,
    pub maafw_version: String,
    pub resource: String,
    pub resolution: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_script: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub version: String,
    pub source: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Issue {
    pub code: String,
    pub stage: String,
    #[serde(default = "one")]
    pub count: i32,
    #[serde(default)]
    pub operator_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_type: Option<String>,
    #[serde(default)]
    pub stack: Vec<String>,
    #[serde(default)]
    pub blocking_errors: Vec<Blocking>,
    #[serde(default)]
    pub section_status: IndexMap<String, String>,
    #[serde(default)]
    pub ocr_samples: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default)]
    pub candidate_operator_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blocking {
    pub code: String,
    pub field: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub kind: String,
    pub node: String,
    pub stage: String,
    pub hit: bool,
    pub n: i32,
    pub t: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dt: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub algo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<Score>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#box: Option<Vec<i32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Image {
    pub index: i32,
    pub role: String,
    pub roi: Vec<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operator_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace_index: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_roi: Option<Vec<i32>>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cell {
    pub entity_type: String,
    pub entity_id: String,
    #[serde(deserialize_with = "nullable")]
    pub chosen: Option<i32>,
    pub reasons: Vec<String>,
    pub readings: Vec<Reading>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reading {
    pub image_index: i32,
    pub count_box: Vec<i32>,
    #[serde(deserialize_with = "nullable")]
    pub count: Option<i32>,
    pub raw: String,
    pub score: Score,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<i32>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Star {
    pub main: Scan,
    pub sub: Scan,
    pub experience: Experience,
    pub capacity: Capacity,
    pub warnings: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    pub error: Option<StarError>,
    #[serde(deserialize_with = "nullable")]
    pub timing: Option<Timing>,
    #[serde(deserialize_with = "nullable")]
    pub settle: Option<Settle>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scan {
    pub count: i32,
    pub complete: bool,
    pub pages: i32,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Experience {
    #[serde(deserialize_with = "nullable")]
    pub orange: Option<i32>,
    #[serde(deserialize_with = "nullable")]
    pub purple: Option<i32>,
    #[serde(deserialize_with = "nullable")]
    pub white: Option<i32>,
    pub captured: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capacity {
    #[serde(deserialize_with = "nullable")]
    pub current: Option<i32>,
    #[serde(deserialize_with = "nullable")]
    pub capacity: Option<i32>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StarError {
    pub stage: String,
    pub code: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub navigation_ms: i32,
    pub total_ms: i32,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settle {
    pub max_ms: i32,
    pub last_settle_ms: i32,
    pub comparisons: i32,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent {
    pub manifest: Manifest,
    pub uploads: Vec<Declaration>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<Declaration>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declaration {
    pub size: i64,
    pub content_md5: String,
}

// Check the stream before typed binding. Serde also accepts tuple-shaped structs.
fn shape(v: &Value, key: &str) -> bool {
    match v {
        Value::Null => matches!(
            key,
            "chosen"
                | "count"
                | "orange"
                | "purple"
                | "white"
                | "current"
                | "capacity"
                | "error"
                | "timing"
                | "settle"
        ),
        Value::Object(o) => o.iter().all(|(k, v)| shape(v, k)),
        Value::Array(a) => match key {
            "issues" | "blocking_errors" | "images" | "trace" | "bag_cells" | "readings"
            | "uploads" => a.iter().all(|v| v.is_object() && shape(v, "")),
            "stack"
            | "operator_ids"
            | "candidate_operator_ids"
            | "ocr_samples"
            | "box"
            | "roi"
            | "node_roi"
            | "reasons"
            | "count_box"
            | "warnings" => a.iter().all(|v| !v.is_null()),
            _ => false,
        },
        _ => true,
    }
}
fn bind<T: serde::de::DeserializeOwned>(bytes: &[u8], msg: &'static str) -> Result<T> {
    let fail = || reject(400, msg);
    let tree = serde_json::from_slice::<Unique>(bytes)
        .map_err(|_| fail())?
        .0;
    if !tree.is_object() || !shape(&tree, "") {
        return Err(fail());
    }
    serde_json::from_slice(bytes).map_err(|_| fail())
}
impl Manifest {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MANIFEST_LIMIT {
            return Err(reject(413, "manifest exceeds 64 KiB"));
        }
        let mut m: Self = bind(bytes, "Invalid manifest or unknown field")?;
        m.validate()?;
        m.event_id.make_ascii_lowercase();
        m.run_id.make_ascii_lowercase();
        Ok(m)
    }
    pub fn bytes(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(unavailable)
    }
}
impl Intent {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > INTENT_LIMIT {
            return Err(reject(413, "Intent exceeds 68 KiB"));
        }
        let mut v: Self = bind(bytes, "Invalid upload intent or unknown field")?;
        v.manifest = Manifest::parse(&v.manifest.bytes()?)?;
        if v.manifest.images.len() != v.uploads.len() {
            return Err(reject(422, "Image index/count mismatch"));
        }
        for d in &v.uploads {
            d.validate(IMAGE_LIMIT)?;
        }
        if let Some(d) = &v.log {
            d.validate(LOG_LIMIT)?;
        }
        Ok(v)
    }
}
impl Declaration {
    fn validate(&self, limit: i64) -> Result<()> {
        if !(1..=limit).contains(&self.size)
            || self.content_md5.len() != 24
            || !STANDARD
                .decode(&self.content_md5)
                .is_ok_and(|v| v.len() == 16 && STANDARD.encode(v) == self.content_md5)
        {
            return Err(invalid());
        }
        Ok(())
    }
}
pub struct Quota {
    pub keys: [String; 2],
    pub args: [i64; 6],
}
pub fn quota(user: &str, packet: Option<(&str, i64, bool)>, now: DateTime<Utc>) -> Quota {
    let day = now.date_naive();
    let ttl = 86400 - now.timestamp().rem_euclid(86400);
    match packet {
        None => Quota {
            keys: [
                format!("diag:user:{user}:minute"),
                format!("diag:user:{user}:{day}"),
            ],
            args: [6, 1, 60, 100, 1, ttl],
        },
        Some((account, bytes, star)) => {
            let root = format!(
                "diag:account:{user}:{account}:{day}{}",
                if star { ":star_backpack_scan" } else { "" }
            );
            Quota {
                keys: [format!("{root}:packets"), format!("{root}:images")],
                args: [30, 1, ttl, 20 * 1024 * 1024, bytes, ttl],
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn packet() -> Value {
        json!({"schema_version":1,"event_id":"AAAAAAAA-AAAA-AAAA-AAAA-AAAAAAAAAAAA","run_id":"00000000-0000-0000-0000-000000000000",
            "feature":"operator_info_collection","client":{"resource_version":"1","maafw_version":"1","resource":"base","resolution":"1280x720"},
            "catalog":{"version":"1","source":"builtin"},"occurred_at":"2026-01-01T00:00:00Z","outcome":"failed",
            "issues":[{"code":"identity_unresolved","stage":"read"}]})
    }
    #[test]
    fn strict_mapper_checks_original_stream() {
        let raw = packet().to_string();
        let m = Manifest::parse(raw.as_bytes()).unwrap();
        assert_eq!(m.event_id, "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa");
        assert!(Manifest::parse(&m.bytes().unwrap()).is_ok());
        for v in [
            raw.replace("\"read\"", "\"read\",\"stage\":\"other\""),
            raw.replace(
                "\"read\"",
                "\"read\",\"section_status\":{\"a\":\"ok\",\"a\":\"ok\"}",
            ),
            raw.replace("\"read\"", "\"read\",\"extra\":0"),
            raw.replace("\"read\"", "\"read\",\"reason\":null"),
            raw.replace("\"read\"", "1"),
            raw.replace("\"schema_version\":1", "\"schema_version\":1.0"),
            format!("{raw} {{}}"),
        ] {
            assert!(matches!(
                Manifest::parse(v.as_bytes()),
                Err(Reject(400, ..))
            ));
        }
    }
    #[test]
    fn ocr_and_exact_decimal_bounds() {
        let mut p = packet();
        p["trace"] = json!([{"kind":"reco","node":"(direct)","stage":"read","hit":true,"n":1,"t":0,"score":0.125,"algo":"OCR","text":"文字"}]);
        let raw = p.to_string();
        assert!(Manifest::parse(raw.as_bytes()).is_ok());
        for s in [
            raw.replace("0.125", "0.125000000000000001"),
            raw.replace("文字", "token"),
            raw.replace("0.125", "-1.001"),
        ] {
            assert!(matches!(
                Manifest::parse(s.as_bytes()),
                Err(Reject(422, ..))
            ));
        }
    }
    #[test]
    fn star_required_nullable_keys_and_log_declaration() {
        let mut p = packet();
        p["feature"] = json!("star_backpack_scan");
        p["issues"] =
            json!([{"code":"star_scan_incomplete","stage":"star_main","reason":"unread"}]);
        p["star_summary"] = json!({"main":{"count":0,"complete":false,"pages":0},"sub":{"count":0,"complete":false,"pages":0},
            "experience":{"orange":null,"purple":null,"white":null,"captured":false},"capacity":{"current":null,"capacity":null},
            "warnings":[],"error":null,"timing":null,"settle":null});
        let mut v = json!({"manifest":p,"uploads":[],"log":{"size":LOG_LIMIT,"content_md5":STANDARD.encode([0;16])}});
        assert!(Intent::parse(v.to_string().as_bytes()).is_ok());
        v["log"]["size"] = json!(LOG_LIMIT + 1);
        assert!(matches!(
            Intent::parse(v.to_string().as_bytes()),
            Err(Reject(422, ..))
        ));
        v["manifest"]["star_summary"]
            .as_object_mut()
            .unwrap()
            .shift_remove("error");
        assert!(matches!(
            Intent::parse(v.to_string().as_bytes()),
            Err(Reject(400, ..))
        ));
    }
    #[test]
    fn utc_boundary_and_separate_star_packet_counters() {
        let t = DateTime::parse_from_rfc3339("2026-01-01T23:59:59.999Z")
            .unwrap()
            .to_utc();
        assert_eq!(quota("u", None, t).args, [6, 1, 60, 100, 1, 1]);
        let q = quota(
            "u",
            Some(("a", 11, true)),
            t + chrono::Duration::milliseconds(1),
        );
        assert_eq!(
            q.keys[1],
            "diag:account:u:a:2026-01-02:star_backpack_scan:images"
        );
        assert_eq!(q.args, [30, 1, 86400, 20971520, 11, 86400]);
    }
}
