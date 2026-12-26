//! OneWayUploadController's receipt identity is a hash of the bound Jackson DTO.
// Keep date strings as supplied, including the original offset and fractional precision.
use async_trait::async_trait;
use serde_json::{Value, json};
use yuanhub_domain::recruitment::digest;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Inventory = 10002,
    Operator = 20002,
}
#[derive(PartialEq, Eq)]
pub struct Grant {
    pub user: String,
    pub account: String,
    pub connection: String,
    pub game: String,
    pub game_epoch: i64,
    pub version: i64,
}
pub struct Claim {
    pub id: String,
    pub hash: String,
}
pub type Result<T> = std::result::Result<T, u16>;

fn fields(v: &Value, names: &str) -> Result<Value> {
    if !v.is_object() {
        return Err(422);
    }
    let mut out = json!({});
    for name in names.split_whitespace() {
        out[name] = v[name].clone()
    }
    Ok(out)
}
fn list(v: &Value, f: impl Fn(&Value) -> Result<Value>) -> Result<Value> {
    v.as_array()
        .ok_or(422u16)?
        .iter()
        .map(f)
        .collect::<Result<Vec<_>>>()
        .map(Value::Array)
}
fn entry(v: &Value) -> Result<Value> {
    let mut x = fields(
        v,
        "id name alias rarity prof subProf games elite starLevel level discs starStones",
    )?;
    for (k, names) in [
        ("discs", "ot_name abbreviation color desp"),
        ("starStones", "name type level"),
    ] {
        x[k] = match v.get(k) {
            None => json!([]),
            Some(a) => list(a, |item| fields(item, names))?,
        }
    }
    Ok(x)
}
// DTO constraints run before claiming an idempotency key. Cross-field rules run after.
pub fn valid_dto(scope: Scope, v: &Value) -> bool {
    let string = |x: &Value| x.as_str().is_some();
    let length = |x: &Value, max: usize| {
        x.as_str()
            .is_some_and(|s| (1..=max).contains(&s.encode_utf16().count()))
    };
    let int = |x: &Value| x.as_i64().is_some_and(|n| i32::try_from(n).is_ok());
    let key = |x: &Value| {
        x.as_str().is_some_and(|s| {
            s.len() <= 64
                && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
    };
    let producer = &v["producer"];
    if !key(&producer["platform"])
        || producer["platform"]
            .as_str()
            .is_some_and(|s| s.bytes().any(|b| b.is_ascii_uppercase()))
        || producer.get("version").is_some_and(|x| !length(x, 128))
    {
        return false;
    }
    let Some(records) = v["records"]
        .as_array()
        .filter(|a| (1..=1000).contains(&a.len()))
    else {
        return false;
    };
    if !string(&v["format"]) || !int(&v["version"]) || !string(&v["exported_at"]) {
        return false;
    }
    if scope == Scope::Inventory {
        if v["format"] != "myshare-inventory-exchange"
            || v["version"].as_i64().is_none_or(|n| n < 2)
            || v.get("user_id").is_some()
            || v.get("catalog_version").is_some_and(|x| !length(x, 128))
            || v.get("accounts").is_some_and(|x| {
                x.as_array().is_none_or(|a| {
                    !(1..=1000).contains(&a.len())
                        || a.iter().any(|i| {
                            !key(&i["id"]) || i.get("name").is_some_and(|n| !length(n, 64))
                        })
                })
            })
        {
            return false;
        }
        if v["exported_at"]
            .as_str()
            .is_none_or(|text| text.trim().is_empty())
        {
            return false;
        }
    } else if !v["accounts"].is_null()
        && v["accounts"]
            .as_array()
            .is_none_or(|a| a.iter().any(|i| !string(&i["id"])))
    {
        return false;
    }
    records.iter().all(|r| {
        if !["account_id", "record_id", "record_type", "effective_at"]
            .iter()
            .all(|k| string(&r[*k]))
        {
            return false;
        }
        let Some(entries) = r["entries"].as_array() else {
            return false;
        };
        if scope == Scope::Inventory {
            let positive = |x: &Value| int(x) && x.as_i64().is_some_and(|n| n >= 0);
            key(&r["account_id"])
                && length(&r["record_id"], 128)
                && r["record_id"]
                    .as_str()
                    .is_some_and(|id| !id.trim().is_empty())
                && matches!(r["entity_type"].as_str(), Some("item" | "agent"))
                && matches!(
                    r["record_type"].as_str(),
                    Some("stock_snapshot" | "reward_delta")
                )
                && r.get("snapshot_scope")
                    .is_none_or(|x| x == "full" || x == "listed")
                && r.get("acquisition_channel").is_none_or(|x| length(x, 64))
                && r.get("stamina_cost").is_none_or(positive)
                && r.get("dispatch_hours")
                    .is_none_or(|x| int(x) && x.as_i64().is_some_and(|n| n > 0))
                && entries.iter().all(|e| {
                    length(&e["id"], 128)
                        && e["id"].as_str().is_some_and(|id| !id.trim().is_empty())
                        && positive(&e["count"])
                        && e.get("name").is_none_or(|n| length(n, 256))
                })
        } else {
            string(&r["snapshot_scope"])
                && entries.iter().all(|e| {
                    string(&e["id"])
                        && int(&e["elite"])
                        && int(&e["starLevel"])
                        && int(&e["level"])
                        && e.get("discs").is_none_or(|a| {
                            a.as_array()
                                .is_some_and(|a| a.iter().all(|d| string(&d["ot_name"])))
                        })
                        && e.get("starStones").is_none_or(|a| {
                            a.as_array().is_some_and(|a| {
                                a.iter().all(|d| string(&d["type"]) && int(&d["level"]))
                            })
                        })
                })
        }
    })
}
pub fn canonical(scope: Scope, v: &Value) -> Result<Value> {
    let mut dto = fields(
        v,
        "format version exported_at producer catalog_version accounts records",
    )?;
    let mut producer = fields(&v["producer"], "platform")?;
    if !v["producer"]["version"].is_null() {
        producer["version"] = v["producer"]["version"].clone()
    }
    dto["producer"] = producer;
    if !v["accounts"].is_null() {
        dto["accounts"] = list(&v["accounts"], |a| fields(a, "id name"))?
    }
    dto["records"] = list(&v["records"], |r| {
        let mut record = fields(
            r,
            match scope {
                Scope::Inventory => {
                    "account_id record_id record_type entity_type acquisition_channel stamina_cost effective_at snapshot_scope entries"
                }
                Scope::Operator => {
                    "account_id record_id record_type game effective_at snapshot_scope entries"
                }
            },
        )?;
        record["entries"] = list(&r["entries"], |e| match scope {
            Scope::Inventory => fields(e, "id name count"),
            Scope::Operator => entry(e),
        })?;
        // Omit absent hours to preserve existing upload receipt hashes.
        if scope == Scope::Inventory
            && let Some(hours) = r.get("dispatch_hours")
        {
            record["dispatch_hours"] = hours.clone();
        }
        Ok(record)
    })?;
    Ok(dto)
}
impl Claim {
    pub fn new(g: &Grant, scope: Scope, key: &str, dto: &Value) -> Result<Self> {
        if g.user.is_empty()
            || g.account.is_empty()
            || g.connection.is_empty()
            || g.game.is_empty()
            || !(1..=128).contains(&key.len())
            || !key
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        {
            return Err(422);
        }
        let hash = |v: &Value| {
            digest::sync(v)
                .map(|h| format!("sha256:{h}"))
                .map_err(|_| 422u16)
        };
        Ok(Self {
            id: hash(&json!([
                g.user,
                g.account,
                g.game_epoch,
                g.game,
                g.connection,
                scope as i32,
                key
            ]))?,
            hash: hash(dto)?,
        })
    }
    pub fn replay(&self, hash: Option<&str>, accepted: Option<bool>) -> Result<()> {
        match (hash, accepted) {
            (Some(h), _) if h != self.hash => Err(409),
            (Some(_), Some(true)) => Ok(()),
            _ => Err(422),
        }
    }
}
pub fn single<'a>(scope: Scope, g: &Grant, dto: &'a Value) -> Result<&'a Value> {
    let [r] = dto["records"].as_array().ok_or(422u16)?.as_slice() else {
        return Err(422);
    };
    let valid = match scope {
        Scope::Inventory => {
            (r["record_type"] == "reward_delta" || r["snapshot_scope"] == "listed")
                && r["record_id"]
                    .as_str()
                    .is_some_and(|id| !id.starts_with("yuanhub:"))
        }
        Scope::Operator => {
            r["snapshot_scope"] == "listed"
                && r["game"] == g.game
                && r["entries"].as_array().is_some_and(|a| a.len() == 1)
        }
    };
    if !valid {
        return Err(422);
    }
    if r["account_id"] != g.account {
        return Err(if scope == Scope::Inventory { 403 } else { 422 });
    }
    Ok(r)
}
// The adapter must validate the DTO before calling accept. No default authorization or write.
#[async_trait]
pub trait UploadWork<T: Send>: Send + Sync {
    async fn authorize(&self, scope: Scope, tx: Option<&mut T>) -> Result<Grant>;
    async fn write(&self, scope: Scope, g: &Grant, document: &Value, tx: &mut T)
    -> Result<Outcome>;
}
pub struct Outcome {
    pub mailbox: Vec<i64>,
    pub warnings: bool,
    pub superseded: i64,
    pub accepted: i64,
}
#[async_trait]
pub trait UploadStore: Send + Sync {
    type Tx: Send;
    async fn accept(
        &self,
        work: &dyn UploadWork<Self::Tx>,
        scope: Scope,
        key: &str,
        document: &Value,
    ) -> Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parity_inventory_upload_bytes() {
        parity_upload(include_str!("../../../parity/inventory.json"), Scope::Inventory, 10002);
    }

    #[test]
    fn parity_operator_upload_bytes() {
        parity_upload(include_str!("../../../parity/operator.json"), Scope::Operator, 20002);
    }

    fn parity_upload(source: &str, scope: Scope, permission: i32) {
        let fixture: Value = serde_json::from_str(source).unwrap();
        let grant = Grant {
            user: "parity".into(),
            account: "upload".into(),
            connection: "fixture".into(),
            game: "如鸢".into(),
            game_epoch: 1735689600000,
            version: 0,
        };
        for step in fixture["steps"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["route"] == "upload")
        {
            let expected = &fixture["uploads"][step["dto"].as_str().unwrap()];
            let key = step["key"].as_str().unwrap();
            let mut input = expected.clone();
            fn omit_null(v: &mut Value) {
                match v {
                    Value::Array(a) => a.iter_mut().for_each(omit_null),
                    Value::Object(m) => {
                        m.retain(|_, v| !v.is_null());
                        m.values_mut().for_each(omit_null);
                        m.sort_keys();
                    }
                    _ => {}
                }
            }
            omit_null(&mut input);
            assert!(valid_dto(scope, &input));
            let dto = canonical(scope, &input).unwrap();
            assert_eq!(dto.to_string().as_bytes(), expected.to_string().as_bytes());
            let claim = Claim::new(&grant, scope, key, &dto).unwrap();
            let id = json!([
                "parity", "upload", 1735689600000_i64, "如鸢", "fixture", permission, key
            ]);
            assert_eq!(claim.id, format!("sha256:{}", digest::raw(&id.to_string())));
            assert_eq!(
                claim.hash,
                format!("sha256:{}", digest::raw(&expected.to_string()))
            );
        }
    }

    #[test]
    fn dto_key_and_failure_reservation_are_stable() {
        let g = Grant {
            user: "u".into(),
            account: "a".into(),
            connection: "c".into(),
            game: "如鸢".into(),
            game_epoch: 123,
            version: 4,
        };
        let v = json!({"records":[{"account_id":"a","record_id":"r","entity_type":"item","record_type":"reward_delta","effective_at":"2026-01-01T08:00:00+08:00","entries":[{"count":1,"id":"i"}]}],"producer":{"platform":"test"},"version":2,"format":"myshare-inventory-exchange","exported_at":"2026-01-01T00:00:00Z"});
        let dto = canonical(Scope::Inventory, &v).unwrap();
        let claim = Claim::new(&g, Scope::Inventory, "k", &dto).unwrap();
        assert!(valid_dto(Scope::Inventory, &v));
        assert!(single(Scope::Inventory, &g, &dto).is_ok());
        let mut outside = dto.clone();
        outside["records"][0]["account_id"] = json!("another");
        assert_eq!(single(Scope::Inventory, &g, &outside), Err(403));
        let expected = r#"{"format":"myshare-inventory-exchange","version":2,"exported_at":"2026-01-01T00:00:00Z","producer":{"platform":"test"},"catalog_version":null,"accounts":null,"records":[{"account_id":"a","record_id":"r","record_type":"reward_delta","entity_type":"item","acquisition_channel":null,"stamina_cost":null,"effective_at":"2026-01-01T08:00:00+08:00","snapshot_scope":null,"entries":[{"id":"i","name":null,"count":1}]}]}"#;
        assert_eq!(claim.hash, format!("sha256:{}", digest::raw(expected)));
        assert_eq!(
            claim.id,
            format!(
                "sha256:{}",
                digest::raw(r#"["u","a",123,"如鸢","c",10002,"k"]"#)
            )
        );
        assert!(claim.replay(Some(&claim.hash), Some(false)).is_err());
        assert!(claim.replay(Some("different"), Some(true)).is_err());
        claim.replay(Some(&claim.hash), Some(true)).unwrap();
        let op = entry(&json!({"id":"o","elite":1,"starLevel":2,"level":3})).unwrap();
        assert_eq!(
            op.to_string(),
            r#"{"id":"o","name":null,"alias":null,"rarity":null,"prof":null,"subProf":null,"games":null,"elite":1,"starLevel":2,"level":3,"discs":[],"starStones":[]}"#
        )
    }
}
