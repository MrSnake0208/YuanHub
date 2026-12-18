// The runner passes one synthetic vector set on stdin. No files or network clients send data.
use super::{Cipher, STANDARD, digest};
use base64::Engine;
use chrono::DateTime;
use serde_json::{Value, json};
use yuanhub_application::{consent::{Policy, jackson_bytes}, documents::Catalog};

#[test]
#[ignore = "requires the one-use input from parity/run.py signatures"]
fn parity_signatures() {
    let mut input = String::new();
    std::io::stdin().read_line(&mut input).unwrap();
    let data: Value = serde_json::from_str(&input).unwrap();
    let id = data["id"].as_str().unwrap();
    let key = data["key"].as_str().unwrap();
    let cipher = Cipher::new(data["aes"].as_str().unwrap()).unwrap();
    let mut tokens = vec![];
    for item in data["tokens"].as_array().unwrap() {
        let value = item["plain"].as_str().unwrap();
        let token = item["token"].as_str().unwrap();
        let owner = item["owner"].as_str().unwrap();
        let sealed = item["sealed"].as_str().unwrap();
        let bytes = STANDARD.decode(sealed).unwrap();
        let hash = digest(value);
        let same = cipher.seal_with_nonce(value, token, owner, bytes[..12].try_into().unwrap()).ok().unwrap();
        let own = cipher.seal(value, token, owner).ok().unwrap();
        let wrong = cipher.read(&hash, Some(sealed), token, "other").is_none()
            && cipher.read(&hash, Some(sealed), "other", owner).is_none()
            && cipher.read(&digest("other"), Some(sealed), token, owner).is_none();
        tokens.push(json!({"hash":hash, "same":same,"sealed":own,"reject":wrong,
            "plain":cipher.read(&hash,Some(sealed),token,owner),"legacy":cipher.read(value,None,token,owner)}));
    }
    let tc3: Vec<_> = data["tc3"].as_array().unwrap().iter().map(|case| {
        let now = DateTime::from_timestamp(case["time"].as_i64().unwrap(),0).unwrap();
        [crate::mail::SES_JSON, "application/json; charset=utf-8"].map(|content_type|
            crate::mail::authorization(id,key,now,case["body"].as_str().unwrap(),content_type).unwrap())
    }).collect();
    let cos: Vec<_> = data["cos"].as_array().unwrap().iter()
        .map(|case| crate::media::parity_cos(id,key,case)).collect();
    let catalog = Catalog::parse(data["package"].as_str().unwrap().as_bytes(),chrono::Utc::now()).unwrap();
    let policy = Policy::new(catalog, data["jwt"].as_str().unwrap()).unwrap();
    let choice: Vec<_> = data["choice"].as_array().unwrap().iter().map(|fields| {
        let raw = jackson_bytes(&("yuanhub-choice-v1", &policy.catalog.site, fields)).unwrap();
        json!([STANDARD.encode(raw),policy.sign(fields).unwrap()])
    }).collect();
    println!("\nPARITY {}",json!({"tokens":tokens,"tc3":tc3,"cos":cos,"choice":choice}));
}
