use super::*;
use chrono::{DateTime, Utc};
pub fn malformed() -> Error {
    invalid("请求字段或类型不符合兑换码要求")
}
pub fn conflict() -> Error {
    err(409, "redeem_code_conflict", "记录正在被修改，请刷新后重试")
}
pub fn game(g: &str) -> Result<()> {
    if !matches!(g, "代号鸢" | "如鸢") {
        return Err(invalid("game 只允许 代号鸢 或 如鸢"));
    }
    Ok(())
}
pub fn event(t: &str) -> Result<&str> {
    let t = t.trim();
    if !(1..=256).contains(&len(t)) {
        return Err(invalid("event_id 不正确"));
    }
    Ok(t)
}
pub fn status(v: &Value, now: DateTime<Utc>) -> Result<&'static str> {
    Ok(if v["enabled"] != true {
        "disabled"
    } else if !v["start_at"].is_null() && instant(&v["start_at"])? > now {
        "upcoming"
    } else if !v["expire_at"].is_null() && instant(&v["expire_at"])? <= now {
        "expired"
    } else {
        "available"
    })
}
pub fn admin(v: &Value, now: DateTime<Utc>) -> Result<Value> {
    Ok(
        json!({"item":fields(v,"id game code rewards source_note source_url start_at expire_at enabled created_by created_at updated_by updated_at version event_id"),"status":status(v,now)?}),
    )
}
pub fn check(code: &str, rewards: &str) -> Option<&'static str> {
    if !(1..=120).contains(&len(code)) || code.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        Some("兑换码须为 1 至 120 字，且不能包含空白")
    } else if len(rewards) > 1000 {
        Some("奖励说明不能超过 1000 字")
    } else {
        None
    }
}
pub fn enabled(body: &Value, default: bool) -> Result<bool> {
    match body.get("enabled") {
        None if default => Ok(true),
        Some(Value::Bool(v)) => Ok(*v),
        _ => Err(invalid("enabled 必须为布尔值")),
    }
}
pub fn details(body: &Value) -> Result<Value> {
    let text = |k: &str| -> Result<Option<&str>> {
        if body[k].is_null() {
            return Ok(None);
        }
        let v = body[k].as_str().ok_or_else(malformed)?.trim();
        Ok((!v.is_empty()).then_some(v))
    };
    let note = text("source_note")?;
    let url = text("source_url")?;
    if note.is_some_and(|x| len(x) > 1000) {
        return Err(invalid("来源备注不能超过 1000 字"));
    }
    if let Some(u) = url
        && (len(u) > 2048
            || u.chars().any(char::is_whitespace)
            || !url::Url::parse(u)
                .is_ok_and(|p| matches!(p.scheme(), "http" | "https") && p.host_str().is_some()))
    {
        return Err(invalid("来源链接须为 http/https 地址"));
    }
    let date = |k: &str| -> Result<Option<DateTime<Utc>>> {
        if body[k].is_null() {
            return Ok(None);
        }
        let t = instant(&body[k]).map_err(|_| malformed())?;
        if t < instant(&json!("0001-01-01T00:00:00Z"))?
            || t > instant(&json!("9999-12-31T15:59:59.999Z"))?
        {
            return Err(invalid("日期超出支持范围"));
        }
        Ok(DateTime::from_timestamp_millis(t.timestamp_millis()))
    };
    let (start, end) = (date("start_at")?, date("expire_at")?);
    if start.zip(end).is_some_and(|(a, b)| b <= a) {
        return Err(invalid("过期时间须晚于开始时间"));
    }
    Ok(json!({"source_note":note,"source_url":url,"start_at":start,"expire_at":end}))
}
pub fn today(now: DateTime<Utc>) -> String {
    now.with_timezone(&chrono_tz::Asia::Shanghai)
        .date_naive()
        .to_string()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expiry() {
        let now = Utc::now();
        assert_eq!(
            status(&json!({"enabled":true,"expire_at":now}), now).unwrap(),
            "expired"
        );
        assert!(details(&json!({"start_at":"2026-01-01T00:00:00.0002Z","expire_at":"2026-01-01T00:00:00.0009Z"})).is_err())
    }
}
