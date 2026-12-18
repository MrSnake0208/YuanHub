use super::{Result, err, invalid};
use indexmap::IndexSet;
use serde_json::{Value, json};

pub const INVALID_LINK: &str = "请填写允许域名下的 HTTPS 图片链接";

pub struct ImageLinks {
    pub hosts: IndexSet<String>,
    defaults: Value,
}

impl ImageLinks {
    pub fn new(hosts: &str) -> serde_json::Result<Self> {
        Ok(Self {
            hosts: hosts.split(',').map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty()).collect(),
            defaults: serde_json::from_str(include_str!(
                "../../../../backend/src/main/resources/catalog-image-links.json"
            ))?,
        })
    }

    // Match the original authority, before any URL normalization or percent decoding.
    pub fn allowed(&self, value: &str) -> bool {
        let Some((scheme, rest)) = value.split_once("://") else { return false };
        if !scheme.eq_ignore_ascii_case("https")
            || value.chars().any(|c| c.is_control() || c.is_whitespace() || "<>\"{}|\\^`".contains(c))
            || value.matches('#').count() > 1
            || value.split('%').skip(1).any(|s| !s.as_bytes().get(..2).is_some_and(|p| p.iter().all(u8::is_ascii_hexdigit)))
        {
            return false;
        }
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..end];
        if authority.contains('@') || rest[end..].split(['?', '#']).next().is_some_and(|p| p.contains(['[', ']'])) {
            return false;
        }
        let host = match authority.rsplit_once(':') {
            Some((name, port)) if !authority.ends_with(']') => {
                if !port.is_empty() && (!port.bytes().all(|b| b.is_ascii_digit()) || port.parse::<i32>().is_err()) {
                    return false;
                }
                name
            }
            _ => authority,
        };
        if !self.hosts.contains(&host.to_ascii_lowercase()) {
            return false;
        }
        if host.starts_with('[') && host.ends_with(']') {
            return host[1..host.len()-1].parse::<std::net::Ipv6Addr>().is_ok();
        }
        let name = host.strip_suffix('.').unwrap_or(host);
        name.split('.').all(|label| !label.is_empty() && !label.starts_with('-') && !label.ends_with('-')
            && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
            && (!name.contains('.') || name.rsplit('.').next().is_some_and(|s| s.starts_with(|c: char| c.is_ascii_alphabetic()))
                || name.parse::<std::net::Ipv4Addr>().is_ok())
    }

    pub fn initial(&self, group: &str, id: &str) -> Option<&str> {
        self.defaults[group][id].as_str().filter(|link| self.allowed(link))
    }

    pub fn initial_crop(&self, group: &str, id: &str) -> Result<Value> {
        crop(&self.defaults[format!("{group}Crop")][id], group == "portrait")
    }
}

pub fn crop(input: &Value, portrait: bool) -> Result<Value> {
    let bad = || err(422, "invalid_image_crop", "请检查图片裁切宽高、留白、羽化和遮罩");
    if !input.is_object() {
        return Err(invalid("Invalid request"));
    }
    let number = |key: &str, default: f64| -> Result<f64> {
        match input.get(key) {
            None => Ok(default),
            Some(Value::Null) => Ok(0.0),
            Some(v) => v.as_f64().or_else(|| v.as_str()?.trim().parse().ok())
                .ok_or_else(|| invalid("Invalid request")),
        }
    };
    let (x, y, w, h) = (number("x", 0.0)?, number("y", 0.0)?, number("w", 0.0)?, number("h", 0.0)?);
    if ![x, y, w, h].into_iter().all(f64::is_finite) || w <= 0.0 || h <= 0.0 {
        return Err(bad());
    }
    let mut out = json!({"x":x,"y":y,"w":w,"h":h});
    if portrait {
        let feather = number("feather", 0.18)?;
        let (left, right) = (number("left", 0.0)?, number("right", 0.0)?);
        let (top, bottom) = (number("clipTop", 0.0)?, number("clipBottom", 0.0)?);
        if !((0.0..=0.5).contains(&feather) && left >= 0.0 && right >= 0.0 && left + right < 1.0
            && top >= 0.0 && bottom >= 0.0 && top + bottom < 1.0) {
            return Err(bad());
        }
        out["feather"] = json!(feather);
        out["left"] = json!(left);
        out["right"] = json!(right);
        out["clipTop"] = json!(top);
        out["clipBottom"] = json!(bottom);
    } else {
        let mask = input.get("mask").map_or(Some("228x366"), Value::as_str)
            .ok_or_else(|| invalid("Invalid request"))?;
        if !matches!(mask, "228x366" | "192x192") {
            return Err(bad());
        }
        out["mask"] = json!(mask);
        out["custom"] = match &input["custom"] {
            Value::Null => json!(false),
            Value::Bool(b) => json!(b),
            _ => return Err(invalid("Invalid request")),
        };
    }
    Ok(out)
}
