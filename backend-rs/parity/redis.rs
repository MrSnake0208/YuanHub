// Pure vectors only. The isolated Python relay owns all Redis I/O.
use chrono::{DateTime, Utc};
use redis::{Script, from_redis_value, parse_redis_value};
use serde_json::json;
use yuanhub_application::diagnostics::quota;

#[test]
fn parity_redis_vectors() {
    let scripts = [super::ACCESS_LIMIT, super::CONSUME_EMAIL_CODE, super::DIAGNOSTIC_QUOTA, super::REMOVE_IF_EQUALS];
    let hashes = scripts.map(|s| Script::new(s).get_hash().to_owned());
    let midnight = ["2026-01-01T23:59:59.999Z", "2026-01-02T00:00:00Z"].map(|at| {
        let q = quota("x1", None, at.parse::<DateTime<Utc>>().unwrap());
        json!([q.keys, q.args])
    });
    let removed = ["$-1\r\n", ":1\r\n", "$-1\r\n"].map(|raw| {
        from_redis_value::<bool>(parse_redis_value(raw.as_bytes()).unwrap()).unwrap()
    });
    assert_eq!(removed, [false, true, false]);
    println!("PARITY {}", json!({"hashes":hashes,"midnight":midnight}));
}
