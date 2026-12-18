use super::*;
use chrono::{Datelike, NaiveDate, TimeZone, Utc};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashSet, VecDeque},
    sync::{LazyLock, Mutex},
};
use uuid::Uuid;

pub fn link(text: &str) -> bool {
    len(text) <= 2048
        && url::Url::parse(text)
            .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host().is_some())
}
pub fn valid_id(id: &str, max: usize) -> bool {
    !id.is_empty()
        && id.len() <= max
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
pub fn array(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
pub fn only(v: &Value, keys: &str) -> Result<()> {
    if v.as_object()
        .is_none_or(|o| o.keys().any(|k| !keys.split_whitespace().any(|x| x == k)))
    {
        return Err(invalid("对象包含不支持的字段"));
    }
    Ok(())
}
pub fn compact(mut v: Value) -> Value {
    if let Some(m) = v.as_object_mut() {
        m.retain(|_, x| !x.is_null())
    }
    v
}
pub fn validate_game(g: &str) -> Result<()> {
    if matches!(g, "代号鸢" | "如鸢") {
        Ok(())
    } else {
        Err(invalid("game 只允许代号鸢或如鸢"))
    }
}
pub fn date(t: &str) -> Result<NaiveDate> {
    t.parse::<NaiveDate>()
        .ok()
        .filter(|d| d.year() > 0 && d.to_string() == t && t.len() == 10)
        .ok_or_else(|| invalid("日期不正确"))
}
pub fn local_day(v: &Value) -> Result<Value> {
    if v.is_null() {
        return Ok(Value::Null);
    }
    if s(v).contains('T') {
        return Ok(json!(
            instant(v)?.with_timezone(&chrono::Local).date_naive()
        ));
    }
    Ok(json!(date(s(v))?))
}
pub fn month_date(start: NaiveDate, month: NaiveDate) -> NaiveDate {
    // Clamp to the last valid day without crossing the representable year boundary.
    (1..=start.day()).rev().find_map(|day| month.with_day(day)).unwrap_or(month)
}
pub fn event_time(day: &Value, time: &Value, zone: &Value) -> Result<Value> {
    if time.is_null() {
        return Ok(Value::Null);
    }
    let t = chrono::NaiveTime::parse_from_str(s(time), "%H:%M")
        .map_err(|_| invalid("时间须为HH:mm"))?;
    if s(time).len() != 5 {
        return Err(invalid("时间须为HH:mm"));
    }
    let z = s(zone)
        .parse::<chrono_tz::Tz>()
        .map_err(|_| invalid("时区不正确"))?;
    Ok(json!(
        z.from_local_datetime(&date(s(day))?.and_time(t))
            .earliest()
            .ok_or_else(|| invalid("时间不正确"))?
            .with_timezone(&Utc)
    ))
}
pub fn shanghai() -> chrono_tz::Tz {
    chrono_tz::Asia::Shanghai
}
pub fn category(k: &str) -> bool {
    matches!(
        k,
        "ACTIVITY" | "RECRUITMENT" | "LOGIN" | "SHOP" | "MAINTENANCE" | "OTHER"
    )
}
pub fn event_body(b: &Value) -> Result<Value> {
    only(
        b,
        "game title category start_date end_date start_time end_time time_zone description source_url source_note enabled expected_version subtype subtype_detail",
    )?;
    validate_game(s(&b["game"]))?;
    let mut v = b.clone();
    let title = s(&b["title"]).trim();
    if !(1..=120).contains(&len(title)) {
        return Err(invalid("标题须为1至120字"));
    }
    v["title"] = json!(title);
    let cat = s(&b["category"]);
    if !category(cat) || cat == "RECRUITMENT" {
        return Err(invalid("不支持的活动类别"));
    }
    if !b["subtype"].is_null()
        && !match s(&b["subtype"]) {
            "SIGN_IN" => matches!(cat, "ACTIVITY" | "LOGIN"),
            "MAINTENANCE" => matches!(cat, "OTHER" | "MAINTENANCE"),
            "STAR_POOL" | "OTHER" => cat == "OTHER",
            "RECRUITMENT_SHOP" | "ACTIVITY_SHOP" => cat == "SHOP",
            "LARGE_EVENT"
            | "SEASONAL_STAR_CHART"
            | "WHITE_PIGEON"
            | "AGENT_TRAINING"
            | "TRIAL_CAVE"
            | "MEDIUM_EVENT"
            | "UNDERGROUND"
            | "TAISHAN_FU"
            | "FIRST_MEETING_ROULETTE"
            | "FURNITURE_TRIAL"
            | "MYSTERIOUS_CAVE"
            | "FURNITURE" => cat == "ACTIVITY",
            _ => false,
        }
    {
        return Err(invalid("细分类别与活动类型不匹配"));
    }
    if !b["subtype_detail"].is_null()
        && (b["subtype_detail"] != "MYSTERIOUS_CAVE" || b["subtype"] != "FURNITURE")
    {
        return Err(invalid("神秘洞窟必须属于活动下的家具"));
    }
    let a = date(s(&b["start_date"]))?;
    let end = &b["end_date"];
    if end.is_null() && !b["end_time"].is_null()
        || !end.is_null()
            && (date(s(end))? < a
                || b["start_time"].is_null() != b["end_time"].is_null()
                || end == &b["start_date"] && s(&b["end_time"]) < s(&b["start_time"]))
    {
        return Err(invalid("活动时间范围不正确"));
    }
    if v.get("time_zone").is_none() {
        v["time_zone"] = json!("Asia/Shanghai")
    }
    s(&v["time_zone"])
        .parse::<chrono_tz::Tz>()
        .map_err(|_| invalid("时区不正确"))?;
    for p in ["start", "end"] {
        event_time(
            &v[format!("{p}_date")],
            &v[format!("{p}_time")],
            &v["time_zone"],
        )?;
    }
    for k in ["description", "source_note", "source_url"] {
        if !v[k].is_null() && (!v[k].is_string() || k != "source_url" && len(s(&v[k])) > 1000) {
            return Err(invalid("说明或来源备注不能超过1000字"));
        }
    }
    let link = s(&b["source_url"]).trim();
    if !link.is_empty()
        && (len(link) > 2048
            || !url::Url::parse(link)
                .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host().is_some()))
    {
        return Err(invalid("来源链接须为http/https地址"));
    }
    v["source_url"] = if link.is_empty() {
        Value::Null
    } else {
        json!(link)
    };
    if v.get("enabled").is_none() {
        v["enabled"] = json!(true)
    }
    if !v["enabled"].is_boolean() {
        return Err(invalid("enabled 必须为布尔值"));
    }
    v.as_object_mut().ok_or_else(storage)?.shift_remove("expected_version");
    Ok(compact(v))
}

// Jackson's tree writer preserves insertion order and uses uppercase hex for control escapes.
pub fn tree_bytes(v: &Value) -> Vec<u8> {
    fn append(v: &Value, out: &mut String) {
        match v {
            Value::Array(a) => {
                out.push('[');
                for (i, x) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',')
                    }
                    append(x, out)
                }
                out.push(']')
            }
            Value::Object(m) => {
                out.push('{');
                for (i, (k, x)) in m.iter().enumerate() {
                    if i > 0 {
                        out.push(',')
                    }
                    append(&json!(k), out);
                    out.push(':');
                    append(x, out)
                }
                out.push('}')
            }
            Value::String(t) => {
                out.push('"');
                for ch in t.chars() {
                    match ch {
                        '"' => out.push_str("\\\""),
                        '\\' => out.push_str("\\\\"),
                        '\n' => out.push_str("\\n"),
                        '\r' => out.push_str("\\r"),
                        '\t' => out.push_str("\\t"),
                        '\u{8}' => out.push_str("\\b"),
                        '\u{c}' => out.push_str("\\f"),
                        c if c < ' ' => out.push_str(&format!("\\u{:04X}", c as u32)),
                        c => out.push(c),
                    }
                }
                out.push('"')
            }
            Value::Number(n) if n.is_f64() => {
                let Some(f) = n.as_f64() else { return out.push_str(&n.to_string()) };
                if f != 0. && !(0.001..1e7).contains(&f.abs()) {
                    let text = format!("{f:e}");
                    let Some((m, e)) = text.split_once('e') else { return out.push_str(&text) };
                    out.push_str(m);
                    if !m.contains('.') {
                        out.push_str(".0")
                    }
                    out.push('E');
                    out.push_str(e)
                } else {
                    out.push_str(&format!("{f:?}"))
                }
            }
            _ => out.push_str(&v.to_string()),
        }
    }
    let mut out = String::new();
    append(v, &mut out);
    out.into_bytes()
}
// Raw number tokens are needed here. A Value alone can round large integer
// metadata to f64 before the document is bound to its confirmation token.
#[derive(Clone, Copy)]
pub struct Fingerprint {
    pub size: usize,
    digest: [u8; 32],
}
pub fn fingerprint(bytes: &[u8], bond: bool) -> Result<Fingerprint> {
    use serde_json::value::RawValue;
    let body: indexmap::IndexMap<String, &RawValue> =
        serde_json::from_slice(bytes).map_err(|_| invalid("请求必须是对象"))?;
    let doc = body
        .get("document")
        .ok_or_else(|| invalid("缺少 document"))?;
    let mut out = Vec::new();
    render(doc, bond, &mut out)?;
    Ok(Fingerprint {
        size: out.len(),
        digest: Sha256::digest(out).into(),
    })
}
fn render(raw: &serde_json::value::RawValue, bond: bool, out: &mut Vec<u8>) -> Result<()> {
    use serde_json::value::RawValue;
    let t = raw.get();
    let bad = |_| invalid("JSON 损坏");
    match t.as_bytes().first() {
        Some(b'{') => {
            let map: indexmap::IndexMap<String, &RawValue> =
                serde_json::from_str(t).map_err(bad)?;
            out.push(b'{');
            for (i, (k, v)) in map.into_iter().enumerate() {
                if i != 0 {
                    out.push(b',')
                }
                out.extend(tree_bytes(&Value::String(k)));
                out.push(b':');
                render(v, bond, out)?
            }
            out.push(b'}')
        }
        Some(b'[') => {
            let rows: Vec<&RawValue> = serde_json::from_str(t).map_err(bad)?;
            out.push(b'[');
            for (i, v) in rows.into_iter().enumerate() {
                if i != 0 {
                    out.push(b',')
                }
                render(v, bond, out)?
            }
            out.push(b']')
        }
        Some(b'"') => out.extend(tree_bytes(&serde_json::from_str(t).map_err(bad)?)),
        _ if t.contains(['.', 'e', 'E']) && t != "true" && t != "false" => {
            if bond {
                let n = t
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite())
                    .ok_or_else(|| invalid("数值超出范围"))?;
                out.extend(tree_bytes(&json!(n)))
            } else {
                out.extend(decimal(t)?.bytes())
            }
        }
        _ => out.extend(if t == "-0" { "0" } else { t }.bytes()),
    }
    Ok(())
}
// Check the original progress token before f64 rounding can turn a fraction
// into a valid integer. Import keeps the invalid row for its per-item report.
pub fn preserve_fractional_progress(bytes: &[u8], body: &mut Value, import: bool) -> Result<()> {
    use serde_json::value::RawValue;
    type Map<'a> = indexmap::IndexMap<String, &'a RawValue>;
    fn check(raw: &RawValue, v: &mut Value) -> Result<()> {
        if !v["progress"].is_number() {
            return Ok(());
        }
        let map: Map<'_> =
            serde_json::from_str(raw.get()).map_err(|_| invalid("个人记录格式不正确"))?;
        if let Some(p) = map.get("progress") {
            let text = p.get();
            if text.contains(['.', 'e', 'E']) {
                let canonical = decimal(text)?;
                let (mantissa, exp) = canonical.split_once('E').unwrap_or((&canonical, "0"));
                let scale = mantissa.split_once('.').map_or(0, |x| x.1.len()) as i64
                    - exp.parse::<i64>().map_err(|_| invalid("进度不正确"))?;
                if scale > 0 {
                    return Err(invalid(
                        "进度必须是非负安全整数；旧小数备份请先核对，不能自动截断",
                    ));
                }
            }
        }
        Ok(())
    }
    let raw: &RawValue = serde_json::from_slice(bytes).map_err(|_| invalid("JSON 损坏"))?;
    let (doc, tree) = if import {
        let envelope: Map<'_> =
            serde_json::from_str(raw.get()).map_err(|_| invalid("请求必须是对象"))?;
        let Some(doc) = envelope.get("document").copied() else {
            return Err(invalid("缺少 document"));
        };
        (doc, &mut body["document"])
    } else {
        (raw, body)
    };
    if !tree["records"].is_array() {
        return check(doc, tree);
    }
    let map: Map<'_> = serde_json::from_str(doc.get()).map_err(|_| invalid("文件格式不正确"))?;
    let rows: Vec<&RawValue> =
        serde_json::from_str(map["records"].get()).map_err(|_| invalid("记录格式不正确"))?;
    for (raw, row) in rows
        .iter()
        .zip(tree["records"].as_array_mut().ok_or_else(storage)?)
    {
        if let Err(e) = check(raw, row) {
            if !import {
                return Err(e);
            }
            row["progress"] = json!("invalid")
        }
    }
    Ok(())
}
fn decimal(t: &str) -> Result<String> {
    let sign = if t.starts_with('-') { "-" } else { "" };
    let unsigned = t.trim_start_matches('-');
    let (n, exp) = unsigned.split_once(['e', 'E']).unwrap_or((unsigned, "0"));
    let exp = exp.parse::<i32>().map_err(|_| invalid("数值超出范围"))? as i64;
    let fraction = n.split_once('.').map_or(0, |x| x.1.len()) as i64;
    let digits = n.replace('.', "");
    let d = digits.trim_start_matches('0');
    if d.is_empty() {
        return Ok("0".into());
    }
    let power = exp - fraction + d.len() as i64 - 1;
    let d = d.trim_end_matches('0');
    let scale = d.len() as i64 - 1 - power;
    if scale < 0 || power < -6 {
        let rest = if d.len() == 1 {
            String::new()
        } else {
            format!(".{}", &d[1..])
        };
        return Ok(format!("{sign}{}{rest}E{power:+}", &d[..1]));
    }
    if power < 0 {
        return Ok(format!("{sign}0.{}{d}", "0".repeat((-power - 1) as usize)));
    }
    let split = power as usize + 1;
    Ok(if split == d.len() {
        format!("{sign}{d}")
    } else {
        format!("{sign}{}.{}", &d[..split], &d[split..])
    })
}
#[derive(PartialEq)]
pub struct Binding {
    user: String,
    account: String,
    game: String,
    revision: i64,
    version: String,
    options: Value,
    digest: [u8; 32],
}
struct Preview {
    token: String,
    binding: Binding,
    until: std::time::Instant,
}
type Cache = LazyLock<Mutex<VecDeque<Preview>>>;
static BONDS: Cache = LazyLock::new(Default::default);
static ACHIEVEMENTS: Cache = LazyLock::new(Default::default);
fn cache(bond: bool) -> std::sync::MutexGuard<'static, VecDeque<Preview>> {
    (if bond { &BONDS } else { &ACHIEVEMENTS })
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}
pub fn clear_previews(table: &str, user: &str, account: &str) {
    if matches!(table, "bond_archives" | "achievement_archives") {
        cache(table == "bond_archives")
            .retain(|p| p.binding.user != user || p.binding.account != account)
    }
}
impl Binding {
    pub fn new(
        user: &str,
        b: &Value,
        game: &str,
        revision: i64,
        version: &str,
        file: Option<Fingerprint>,
    ) -> Self {
        Self {
            user: user.into(),
            account: s(&b["account_id"]).into(),
            game: game.into(),
            revision,
            version: version.into(),
            options: fields(b, "strategy source_account source_game"),
            digest: file.map_or_else(
                || Sha256::digest(tree_bytes(&b["document"])).into(),
                |f| f.digest,
            ),
        }
    }
    pub fn issue(self, bond: bool) -> String {
        let mut rows = cache(bond);
        let now = std::time::Instant::now();
        rows.retain(|p| {
            p.until > now && (p.binding.user != self.user || p.binding.account != self.account)
        });
        if rows.len() >= 512 {
            rows.pop_front();
        }
        let token = format!(
            "{}_preview_{}",
            if bond { "bond" } else { "achievement" },
            Uuid::new_v4()
        );
        rows.push_back(Preview {
            token: token.clone(),
            binding: self,
            until: now + std::time::Duration::from_secs(600),
        });
        token
    }
    pub fn matches(&self, bond: bool, token: &str) -> bool {
        cache(bond)
            .iter()
            .any(|p| p.token == token && p.until > std::time::Instant::now() && p.binding == *self)
    }
}
pub fn normalize_entry(
    row: &mut Value,
    path: &str,
    issues: &mut Vec<String>,
) -> Option<(String, String)> {
    if !row.is_object() {
        issues.push(format!("{path}：条目格式非法"));
        return None;
    }
    let id = row["achievement_id"]
        .as_str()
        .unwrap_or("未知ID")
        .to_owned();
    let legacy = row["reward"]
        .as_str()
        .filter(|x| !x.trim().is_empty())
        .map(|x| (id.clone(), x.to_owned()));
    let target = !row["target"].is_null();
    if let Some(map) = row.as_object_mut() {
        map.retain(|k, x| {
            if matches!(
                k.as_str(),
                "achievement_id"
                    | "game"
                    | "category_id"
                    | "name"
                    | "condition"
                    | "sort"
                    | "is_hidden"
                    | "rewards"
                    | "target"
                    | "linked_metric"
                    | "operator_ids"
            ) {
                return true;
            }
            if !(x.is_null()
                || x == ""
                || x.as_array().is_some_and(Vec::is_empty)
                || k == "progress_kind" && x == "integer" && target)
            {
                issues.push(format!("{path}/{id}：旧字段 {k} 非空，须核对保留方式"))
            }
            false
        });
    }
    if target {
        let n = &row["target"];
        if let Some(x) = n
            .as_f64()
            .filter(|x| (1.0..=1e12).contains(x) && x.fract() == 0.)
        {
            row["target"] = json!(x as i64)
        } else {
            issues.push(format!(
                "{path}/{id}：旧目标 {n} 无法按正整数读取，未截断原值"
            ));
            if let Some(fields) = row.as_object_mut() { fields.shift_remove("target"); }
        }
    }
    if row.get("operator_ids").is_none() {
        row["operator_ids"] = json!([])
    }
    legacy
}
pub fn bond_summary(entries: &[Value], records: &[Value]) -> Result<Value> {
    let mut seen = HashSet::new();
    let (mut triggered, mut active) = (0, 0);
    for r in records {
        let e = entries
            .iter()
            .find(|e| e["bond_id"] == r["bond_id"])
            .ok_or_else(|| {
                err(
                    409,
                    "bond_conflict",
                    "档案含缺失历史身份，请维护目录后重试；未生成零进度",
                )
            })?;
        if r["triggered"] == true && seen.insert(s(&r["bond_id"])) {
            triggered += usize::from(e["status"] != "invalid");
            active += usize::from(e["status"] == "active")
        }
    }
    Ok(
        json!({"triggered_count":triggered,"available_total":entries.iter().filter(|e|e["status"]=="active").count(),"active_triggered_count":active}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jackson_tree() {
        let v = json!({"z":"雪\u{1b}\n\\","a":[1,1.0,0.00001,true,null]});
        assert_eq!(
            tree_bytes(&v),
            "{\"z\":\"雪\\u001B\\n\\\\\",\"a\":[1,1.0,1.0E-5,true,null]}".as_bytes()
        );
        assert_ne!(
            tree_bytes(&json!({"a":1,"b":2})),
            tree_bytes(&json!({"b":2,"a":1}))
        )
    }
    #[test]
    fn raw_document() {
        let request=br#"{"document":{"z": -0,"x":18446744073709551619, "a": [1.50,1e7,1e-4,true,false,null,"\u96ea"]}}"#;
        let expected =
            r#"{"z":0,"x":18446744073709551619,"a":[1.5,1.0E7,1.0E-4,true,false,null,"雪"]}"#;
        let f = fingerprint(request, true).unwrap();
        assert_eq!(f.size, expected.len());
        assert_eq!(f.digest[..], Sha256::digest(expected.as_bytes())[..]);
        assert_eq!(
            decimal("1.00000000000000001").unwrap(),
            "1.00000000000000001"
        );
        assert_eq!(decimal("1.20e3").unwrap(), "1.2E+3");
    }
    #[test]
    fn old_targets() {
        let mut e = json!({"achievement_id":"a","target":1.5,"reward":"旧"});
        let mut issues = vec![];
        assert_eq!(
            normalize_entry(&mut e, "draft", &mut issues).unwrap().1,
            "旧"
        );
        assert_eq!(issues.len(), 2);
        assert!(e["target"].is_null())
    }
    #[test]
    fn monthly() {
        assert_eq!(
            month_date(date("2024-01-31").unwrap(), date("2024-02-01").unwrap()).to_string(),
            "2024-02-29"
        );
        assert!(date("2025-02-29").is_err())
    }
    #[test]
    fn retired_and_invalid() {
        let catalog = json!([{"bond_id":"a","status":"retired"},{"bond_id":"b","status":"invalid"},{"bond_id":"c","status":"active"}]);
        let records = json!([{"bond_id":"a","triggered":true},{"bond_id":"b","triggered":true}]);
        assert_eq!(
            bond_summary(array(&catalog), array(&records)).unwrap(),
            json!({"triggered_count":1,"available_total":1,"active_triggered_count":0})
        );
        assert_eq!(bond_summary(&[], array(&records)).unwrap_err().0, 409);
    }
    #[test]
    fn preview_scope() {
        let b = json!({"account_id":"a","document":{"x":1}});
        let bind = || Binding::new("u", &b, "如鸢", 1, "v", None);
        let t = bind().issue(true);
        assert!(bind().matches(true, &t));
        clear_previews("bond_archives", "u", "a");
        assert!(!bind().matches(true, &t))
    }
}
