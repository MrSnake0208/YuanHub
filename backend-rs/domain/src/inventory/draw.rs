use super::*;

pub const ITEMS: [(&str, &str); 5] = [
    ("baijinbi", "白金币"),
    ("fuchuan", "符传"),
    ("tianjifuchuan", "天机符传"),
    ("zhuyu", "茱萸"),
    ("jizhi", "鸡炙"),
];
pub fn bad(msg: impl Into<String>) -> Error {
    err(422, "draw_resource_invalid_request", msg)
}
fn invalid_draw() -> Error {
    bad("请完整填写有效的资源操作，数量和版本必须为整数")
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Use {
    pub id: String,
    pub quantity: i64,
}
/// Field order and omission of item defaults are part of the saved retry identity.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawRequest {
    pub account_id: String,
    pub game: String,
    pub operation_id: String,
    pub expected_inventory_revision: i64,
    pub action: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub ticket_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub quantity: Option<i64>,
    pub channel: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub occurred_at: Option<Time>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub entity_type: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub entries: Option<Vec<Use>>,
}
impl DrawRequest {
    pub fn parse(v: Value, now: Time) -> Result<Self> {
        if let Some(at) = v.get("occurred_at") {
            let s = at.as_str().ok_or_else(invalid_draw)?;
            if !regex::Regex::new(
                r"^\d{4}-\d{2}-\d{2}[Tt]\d{2}:\d{2}:\d{2}(?:\.\d{1,9})?(?:[Zz]|[+-]\d{2}:\d{2})$",
            )
            .map_err(|_| invalid_draw())?
            .is_match(s)
            {
                return Err(bad("发生时间须为带时区的 RFC 3339 日期时间"));
            }
            instant(s, "occurred_at").map_err(|_| bad("发生日期或时间无效"))?;
        }
        let mut req: Self = serde_json::from_value(v).map_err(|_| invalid_draw())?;
        if [
            &req.account_id,
            &req.game,
            &req.operation_id,
            &req.action,
            &req.channel,
        ]
        .iter()
        .any(|s| !valid_text(s, 128))
        {
            return Err(invalid_draw());
        }
        match req.entity_type.as_deref() {
            None | Some("item") => {
                req.entity_type = None;
                if req.entries.is_some()
                    || req.quantity.is_none()
                    || !req.ticket_id.as_ref().is_some_and(|s| valid_text(s, 128))
                {
                    return Err(invalid_draw());
                }
            }
            Some("agent") => {
                if req.ticket_id.is_some() || req.quantity.is_some() {
                    return Err(invalid_draw());
                }
                let entries = req
                    .entries
                    .as_ref()
                    .filter(|v| (1..=100).contains(&v.len()))
                    .ok_or_else(|| bad("请选择 1–100 位密探"))?;
                let mut ids = HashSet::new();
                for e in entries {
                    if !valid_text(&e.id, 128) {
                        return Err(invalid_draw());
                    }
                    if !ids.insert(&e.id) {
                        return Err(bad(format!("密探 {} 重复", e.id)));
                    }
                }
            }
            _ => return Err(bad("资源类型必须为 item 或 agent")),
        }
        if let Some(at) = req.occurred_at {
            if !matches!(req.action.as_str(), "use" | "exchange") {
                return Err(bad("仅使用和兑换支持补录时间"));
            }
            if at > now {
                return Err(bad("发生时间不能晚于现在"));
            }
            req.occurred_at = Time::from_timestamp_millis(at.timestamp_millis());
        }
        if req.operation_id.len() > 100
            || !req
                .operation_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
            || !(0..=9007199254740990).contains(&req.expected_inventory_revision)
        {
            return Err(bad("操作编号或库存版本无效"));
        }
        Ok(req)
    }
    pub fn item_changes(&self) -> Result<(String, Vec<Entry>)> {
        let id = self.ticket_id.as_deref().ok_or_else(invalid_draw)?;
        let n = self.quantity.ok_or_else(invalid_draw)?;
        let action = self.action.as_str();
        let channel = self.channel.as_str();
        let fail = || bad("请选择适用于该操作的资源，数量必须为有效正整数");
        let (_, name) = ITEMS.iter().find(|(k, _)| *k == id).ok_or_else(fail)?;
        if !(1..=MAX).contains(&n)
            || match id {
                "baijinbi" => action != "use",
                "jizhi" => action != "use" || !matches!(channel, "use" | "待办公务"),
                "zhuyu" => action != "exchange" || channel != "standard",
                _ => false,
            }
        {
            return Err(fail());
        }
        let ticket = |count| Entry {
            id: id.into(),
            name: Some((*name).into()),
            count,
            original: None,
        };
        let coins = |count| Entry {
            id: "baijinbi".into(),
            name: Some("白金币".into()),
            count,
            original: None,
        };
        match action {
            "gain" => {
                if !valid_text(channel, 64) || channel.contains("派遣") {
                    return Err(bad("请填写有效的奖励来源"));
                }
                Ok((channel.into(), vec![ticket(n)]))
            }
            "use" => {
                let label = match id {
                    "baijinbi" if !valid_text(channel, 64) => {
                        return Err(bad("请填写 1–64 字的白金币用途"));
                    }
                    "baijinbi" => format!("白金币使用 · {}", channel.trim()),
                    "jizhi" if channel == "待办公务" => "鸡炙使用 · 待办公务".into(),
                    "jizhi" => "鸡炙使用".into(),
                    _ if channel != "use" => return Err(bad("符传使用渠道无效")),
                    _ => "符传使用".into(),
                };
                Ok((label, vec![ticket(-n)]))
            }
            "exchange" if id == "zhuyu" => {
                if n * 50 > MAX {
                    return Err(bad("兑换所得超过支持上限"));
                }
                Ok(("茱萸兑换白金币".into(), vec![ticket(-n), coins(n * 50)]))
            }
            "exchange" => {
                let (label, cost) = match channel {
                    "standard" => ("白金币兑换", n * 200),
                    "monthly-shop" if id == "fuchuan" && n % 10 == 0 => {
                        ("月卡商店兑换", n / 10 * 1600)
                    }
                    "monthly-shop" => return Err(bad("月卡商店仅支持每份10张普通符传")),
                    _ => return Err(bad("兑换渠道无效")),
                };
                if cost > MAX {
                    return Err(bad("兑换花费超过支持上限"));
                }
                Ok((label.into(), vec![coins(-cost), ticket(n)]))
            }
            _ => Err(bad("操作类型无效")),
        }
    }
}
