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
        if hash == Some(&self.hash) && accepted == Some(true) {
            Ok(())
        } else {
            Err(422)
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
    if valid { Ok(r) } else { Err(422) }
}
// The adapter must validate the DTO before calling accept. No default authorization or write.
#[async_trait]
pub trait UploadWork<T: Send>: Send + Sync {
    async fn authorize(&self, scope: Scope, tx: Option<&mut T>) -> Result<Grant>;
    async fn write(&self, scope: Scope, g: &Grant, document: &Value, tx: &mut T)
    -> Result<Outcome>;
}
pub struct Outcome {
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
