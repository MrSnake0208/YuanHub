use super::*;
use crate::openapi::digest;
pub enum Call {
    Get,
    Claim(Value),
    Dispatch(String),
    Result(String, Value),
    Submit(Value),
}
pub struct Binding<'a> {
    pub connection: &'a str,
    pub version: i64,
    pub epoch: i64,
}
impl Binding<'_> {
    pub fn run(&self, v: &Value) -> Result<()> {
        if (!v["game_epoch"].is_null() && v["game_epoch"] != self.epoch)
            || (!v["connection_id"].is_null()
                && (v["connection_id"] != self.connection
                    || v["authorization_version"] != self.version))
        {
            return Err(changed());
        }
        Ok(())
    }
    pub fn receipt(&self, r: &Value) -> Result<()> {
        if r["connection_id"] != self.connection
            || r["authorization_version"] != self.version
            || r["game_epoch"] != self.epoch
            || !matches!(r.get("manual"), None | Some(Value::Bool(false)))
        {
            return Err(changed());
        }
        Ok(())
    }
}
fn identifier(id: &str) -> Result<String> {
    if !uuid(id) {
        return Err(invalid("批次和计划 ID 须为 UUID"));
    }
    Ok(id.to_ascii_lowercase())
}
pub fn claim(b: &Value) -> Result<Value> {
    check(
        b,
        "run_id execution_id instance_id group_id stage_level runs",
    )?;
    let plan = identifier(text(b, "run_id")?)?;
    let execution = identifier(text(b, "execution_id")?)?;
    let instance = text(b, "instance_id")?;
    if !(1..=64).contains(&instance.chars().count()) {
        return Err(invalid("instance_id 需要 1–64 个字符"));
    }
    let group = text(b, "group_id")?;
    let max = max_stage(group);
    if max == 0 {
        return Err(invalid("不支持的历练类型"));
    }
    let level = n(b, "stage_level", 1, max)?;
    let runs = n(b, "runs", 1, 6)?;
    Ok(
        json!({"run_id":plan,"execution_id":execution,"instance_id":instance,"group_id":group,"stage_level":level,"runs":runs}),
    )
}
pub fn dispatch_id(connection: &str, key: &str) -> Result<String> {
    if !(1..=128).contains(&key.len())
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(invalid("Idempotency-Key 不正确"));
    }
    Ok(crate::recruitment::digest::sync_id(&[&digest(&format!(
        "{connection}:{key}"
    ))]))
}
pub struct Finish {
    pub id: Option<String>,
    pub ticket: Option<String>,
    pub status: String,
    pub actual: i64,
}
impl Finish {
    pub fn parse(id: Option<&str>, b: &Value) -> Result<Self> {
        check(
            b,
            if id.is_some() {
                "status actual_runs"
            } else {
                "ticket status actual_runs"
            },
        )?;
        let ticket = if id.is_none() {
            Some(digest(text(b, "ticket")?))
        } else {
            None
        };
        let status = text(b, "status")?;
        let (lo, hi) = match status {
            "completed" => (1, if ticket.is_some() { 1 } else { 6 }),
            "uncertain" | "not_started" => (0, 0),
            _ => return Err(invalid("回执状态无效")),
        };
        Ok(Self {
            id: id.map(identifier).transpose()?,
            ticket,
            status: status.into(),
            actual: n(b, "actual_runs", lo, hi)?,
        })
    }
    pub fn replay(&self, r: &Value, now: DateTime<Utc>) -> Result<bool> {
        if r["ticket_hash"].as_str() != self.ticket.as_deref()
            || self.ticket.is_some()
                && s(&r["expires_at"])
                    .parse::<DateTime<Utc>>()
                    .ok()
                    .is_none_or(|t| t <= now)
        {
            return Err(changed());
        }
        if r["result"].is_null() {
            return Ok(false);
        }
        if r["result"] != self.status || r["actual_runs"] != self.actual {
            return Err(changed());
        }
        Ok(true)
    }
    pub fn apply(&self, v: &mut Value, id: &str, now: DateTime<Utc>) -> Result<bool> {
        let b = &v["open_batch"];
        if b["execution_id"] != id {
            return Err(changed());
        }
        if self.actual > b["runs"].as_i64().ok_or_else(storage)? {
            return Err(invalid("实际完成次数不能超过领取次数"));
        }
        if self.status == "uncertain" {
            if b["status"] == "uncertain" {
                return Ok(false);
            }
            v["open_batch"]["status"] = json!("uncertain");
            v["updated_at"] = json!(now);
        } else {
            if b["status"] == "uncertain" {
                return Err(busy());
            }
            settle(v, id, self.actual, now, false)?;
        }
        Ok(true)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn receipts_bind_version_epoch_and_manual_resolution() {
        let b = Binding {
            connection: "test",
            epoch: 1,
            version: 2,
        };
        let mut receipt =
            json!({"connection_id":"test","game_epoch":1,"authorization_version":2,"manual":false});
        assert!(b.receipt(&receipt).is_ok());
        for (k, x) in [
            ("game_epoch", json!(2)),
            ("authorization_version", json!(1)),
            ("manual", json!(true)),
            ("connection_id", json!("other")),
        ] {
            let old = receipt[k].take();
            receipt[k] = x;
            assert!(b.receipt(&receipt).is_err());
            receipt[k] = old;
        }
    }
    #[test]
    fn uncertain_prevents_tool_settlement() {
        let mut run = json!({"open_batch":{"execution_id":"test","runs":1,"status":"uncertain"}});
        let result = Finish {
            id: None,
            ticket: None,
            status: "completed".into(),
            actual: 1,
        };
        assert!(
            result
                .apply(&mut run, "test", DateTime::<Utc>::UNIX_EPOCH)
                .is_err()
        );
    }
}
