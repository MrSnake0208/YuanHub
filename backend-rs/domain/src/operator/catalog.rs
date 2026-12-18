use super::*;
use crate::catalogs::images::{self, ImageLinks};

const LINKS: [(&str, &str); 3] = [
    ("xinzhiLink", "xinzhi_link"),
    ("portraitLink", "portrait_link"),
    ("avatarLink", "avatar_link"),
];

pub fn response_bytes(data: &impl serde::Serialize) -> serde_json::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let format = crate::jackson::Jackson { byte_generator: true };
    data.serialize(&mut serde_json::Serializer::with_formatter(&mut bytes, format))?;
    Ok(bytes)
}

use unicode_normalization::UnicodeNormalization;

pub fn response(c: &Value, admin: bool) -> Result<Value> {
    let (a, h, m) = match c["rarity"].as_i64() {
        Some(3) => (300, 1560, 9),
        Some(4) => (350, 1820, 11),
        Some(5) => (500, 2600, 15),
        _ => return Err(storage()),
    };
    let special = c["special_oddity_name"]
        .as_str()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let mut out = json!({"id":c["operator_id"].as_str().ok_or_else(storage)?,"name":c["name"],"alias":c["alias"],"rarity":c["rarity"],"special_oddity_name":special,
        "oddity_schema":{"attack":{"name":"攻击力","max":a},"hp":{"name":"生命值","max":h},"special":{"name":special.unwrap_or("第三属性（图鉴待维护）"),"max":m}},
        "incomplete_fields":if special.is_none(){vec!["special_oddity_name"]}else{vec![]},
        "prof":c["prof"],"sub_prof":c["sub_prof"],"games":c["games"],
        "discs":array(&c["discs"]).iter().map(|d|fields(d,if admin{"ot_name abbreviation color desp aliases desp_aliases"}else{"ot_name abbreviation color desp"})).collect::<Vec<_>>()});
    if admin {
        out["star_stones"] = c["star_stones"].clone()
    }
    out["sp_of"] = c["sp_of"].clone();
    out["avatar"] = c["avatar"].clone();
    out["avatarSha256"] = c["avatar_sha256"].clone();
    if admin {
        out["catalog_version"] = c["catalog_version"].clone();
        out["created_at"] = c["created_at"].clone();
    } else {
        let base = c["sp_of"].is_null();
        out["huaji_capabilities"] = json!({"max_stage":maximum(c),"has_nodes":base,"awakening_supported":awakening(c),"awakening_upgrade_supported":base && awakening(c)});
    }
    out["xinzhi"] = c["xinzhi"].clone();
    out["xinzhiSha256"] = c["xinzhi_sha256"].clone();
    out["portrait"] = match (c["portrait"].as_str(), c["portrait_sha256"].as_str()) {
        (Some(p), Some(d)) => json!(format!("{p}?v={}", d.chars().take(16).collect::<String>())),
        _ => c["portrait"].clone(),
    };
    out["portraitSha256"] = c["portrait_sha256"].clone();
    for (key, field) in LINKS {
        out[key] = json!(c[field].as_str().filter(|v| !v.trim().is_empty()));
        if key == "portraitLink" {
            let mut crop = c["portrait_crop"].clone();
            if let Some(map) = crop.as_object_mut() {
                for (from, to) in [("clip_top", "clipTop"), ("clip_bottom", "clipBottom")] {
                    if let Some(value) = map.shift_remove(from) {
                        map.insert(to.into(), value);
                    }
                }
            }
            out["portraitCrop"] = crop;
        }
    }
    out["avatarCrop"] = c["avatar_crop"].clone();
    Ok(out)
}

pub fn public_response(c: &Value, images: &ImageLinks) -> Result<Value> {
    let mut out = response(c, false)?;
    for (key, _) in LINKS {
        if out[key].as_str().is_some_and(|link| !images.allowed(link)) {
            out[key] = Value::Null;
        }
    }
    Ok(out)
}
fn key(value: &str, desc: bool) -> String {
    value
        .nfkc()
        .filter(|c| {
            if desc {
                c.is_ascii_alphanumeric() || ('一'..='鿿').contains(c)
            } else {
                !c.is_whitespace()
            }
        })
        .collect()
}
fn disc_error(msg: impl AsRef<str>) -> Error {
    err(422, "invalid_disc", msg)
}
fn discs(body: &Value, old: &Value) -> Result<Vec<Value>> {
    let input = array(&body["discs"]);
    let previous = array(&old["discs"]);
    let mut result = vec![];
    for (i, d) in input.iter().enumerate() {
        let name = s(&d["ot_name"]);
        if name.trim().is_empty()
            || ["color", "abbreviation", "desp"]
                .iter()
                .any(|k| !d[k].is_null() && !d[k].is_string())
        {
            return Err(invalid("Invalid request"));
        }
        let prior = previous.iter().find(|p| p["ot_name"] == name).or_else(|| {
            previous
                .get(i)
                .filter(|p| !input.iter().any(|x| x["ot_name"] == p["ot_name"]))
        });
        let mut next = fields(d, "ot_name abbreviation color desp");
        for (k, max, label) in [
            ("aliases", 64, "OCR 别名"),
            ("desp_aliases", 256, "描述别名"),
        ] {
            let raw = if d[k].is_null() {
                prior.map(|p| &p[k]).unwrap_or(&Value::Null)
            } else {
                &d[k]
            };
            if !raw.is_null()
                && (!raw.is_array()
                    || array(raw).len() > 20
                    || array(raw).iter().any(|x| !x.is_string()))
            {
                return Err(invalid("Invalid request"));
            }
            let mut seen = HashSet::new();
            let mut list = vec![];
            for alias in array(raw)
                .iter()
                .map(|x| s(x).trim())
                .filter(|x| !x.is_empty())
            {
                if len(alias) > max {
                    return Err(disc_error(format!(
                        "{name}：{label}最多 20 个，每个最多 {max} 字符"
                    )));
                }
                if seen.insert(key(alias, k == "desp_aliases")) {
                    list.push(alias)
                }
            }
            next[k] = json!(list);
        }
        result.push(next);
    }
    Ok(result)
}
fn conflicts(id: &str, ds: &[Value], all: &[Value]) -> Result<()> {
    let mut names = HashSet::new();
    if ds.iter().any(|d| !names.insert(s(&d["ot_name"]))) {
        return Err(disc_error("disc ot_name must be unique"));
    }
    let list = all
        .iter()
        .filter(|c| c["operator_id"] != id)
        .flat_map(|c| {
            array(&c["discs"])
                .iter()
                .map(move |d| (s(&c["operator_id"]), d))
        })
        .chain(ds.iter().map(|d| (id, d)))
        .collect::<Vec<_>>();
    for &(owner, d) in &list {
        let name = s(&d["ot_name"]);
        for alias in array(&d["aliases"]).iter().map(s) {
            let k = key(alias, false);
            for &(other, x) in &list {
                if std::ptr::eq(x, d) {
                    continue;
                }
                let n = s(&x["ot_name"]);
                if (name != n || owner == other) && key(n, false) == k
                    || owner == other && array(&x["aliases"]).iter().any(|a| key(s(a), false) == k)
                {
                    return Err(disc_error(format!(
                        "{owner} / {name} 的别名「{alias}」与 {other} / {n} 冲突"
                    )));
                }
            }
        }
    }
    for d in ds {
        for a in array(&d["desp_aliases"]).iter().map(s) {
            let k = key(a, true);
            for other in ds.iter().filter(|o| !std::ptr::eq(*o, d)) {
                for text in std::iter::once(&other["desp"])
                    .chain(array(&other["desp_aliases"]))
                    .map(s)
                {
                    let n = key(text, true);
                    if !k.is_empty() && !n.is_empty() && (k.contains(&n) || n.contains(&k)) {
                        return Err(disc_error(format!(
                            "{} 的描述别名「{a}」与 {} 的描述「{text}」冲突",
                            s(&d["ot_name"]),
                            s(&other["ot_name"])
                        )));
                    }
                }
            }
        }
    }
    Ok(())
}
pub fn validate_request(v: &Value) -> Result<()> {
    if !safe_id(s(&v["id"]))
        || s(&v["name"]).trim().is_empty()
        || len(s(&v["name"])) > 64
        || (!v["alias"].is_null() && (!v["alias"].is_string() || len(s(&v["alias"])) > 512))
        || !matches!(v["rarity"].as_i64(), Some(3..=5))
        || ["prof", "games"].iter().any(|k| array(&v[k]).is_empty())
        || ["prof", "games", "subProf"]
            .iter()
            .any(|k| array(&v[k]).iter().any(|x| s(x).trim().is_empty()))
        || ["subProf", "starStones", "discs"]
            .iter()
            .any(|k| v.get(k).is_some_and(|x| !x.is_array()))
        || ["spOf", "special_oddity_name", "specialOddityName"]
            .iter()
            .any(|k| !v[k].is_null() && !v[k].is_string())
        || array(&v["starStones"])
            .iter()
            .any(|x| s(&x["name"]).trim().is_empty() || !matches!(s(&x["type"]), "main" | "assist"))
    {
        return Err(invalid("Invalid request"));
    }
    Ok(())
}
pub fn edit(body: &Value, old: &Value, all: &[Value], images: &ImageLinks) -> Result<Value> {
    validate_request(body)?;
    let id = s(&body["id"]);
    let ds = discs(body, old)?;
    let mut v = fields(body, "name alias rarity prof games");
    for (key, field) in LINKS {
        match &body[key] {
            Value::Null => (),
            Value::String(raw) => {
                let link = raw.trim();
                if !link.is_empty() && !images.allowed(link) {
                    return Err(err(422, "invalid_image_link", images::INVALID_LINK));
                }
                v[field] = json!(link);
            }
            _ => return Err(invalid("Invalid request")),
        }
    }
    for (key, field) in [("portraitCrop", "portrait_crop"), ("avatarCrop", "avatar_crop")] {
        if !body[key].is_null() {
            v[field] = images::crop(&body[key], key == "portraitCrop")?;
        }
    }
    let games = array(&body["games"]);
    if games.iter().any(|x| !game_ok(s(x))) {
        return Err(err(422, "invalid_game", "Unsupported game"));
    }
    conflicts(id, &ds, all)?;
    let stones = array(&body["starStones"]);
    let mut seen = HashSet::new();
    if stones.iter().any(|x| !seen.insert(s(&x["type"]))) {
        return Err(err(
            422,
            "invalid_star_stone",
            "star stone type must be unique",
        ));
    }
    let forms = all.iter().filter(|x| x["sp_of"] == id).collect::<Vec<_>>();
    let relation = |msg| err(422, "invalid_sp_relation", msg);
    if forms
        .iter()
        .any(|c| array(&c["games"]).iter().any(|g| !games.contains(g)))
    {
        return Err(relation("Base games must cover its movie forms"));
    }
    if let Some(base) = body["spOf"].as_str() {
        if base == id {
            return Err(invalid("spOf cannot reference itself"));
        }
        let target = all
            .iter()
            .find(|x| x["operator_id"] == base)
            .ok_or_else(|| {
                err(
                    422,
                    "unknown_operator_id",
                    format!("spOf base operator not found: {base}"),
                )
            })?;
        if !target["sp_of"].is_null() || !forms.is_empty() {
            return Err(relation("spOf must point directly to a base operator"));
        }
        if games.iter().any(|g| !array(&target["games"]).contains(g)) {
            return Err(relation("Movie-form games must be available on the base"));
        }
    }
    let special = match body["special_oddity_name"]
        .as_str()
        .or(body["specialOddityName"].as_str())
        .map(str::trim)
    {
        Some(x) if (1..=32).contains(&len(x)) => json!(x),
        Some(_) => {
            return Err(invalid(
                "special_oddity_name length must be 1..32 after trimming",
            ));
        }
        None if old.is_null() => return Err(invalid("special_oddity_name is required")),
        None => old["special_oddity_name"].clone(),
    };
    v["operator_id"] = json!(id);
    v["special_oddity_name"] = special;
    v["sub_prof"] = json!(array(&body["subProf"]));
    v["sp_of"] = body["spOf"].clone();
    v["discs"] = json!(ds);
    v["star_stones"] = json!(
        stones
            .iter()
            .map(|x| fields(x, "name type"))
            .collect::<Vec<_>>()
    );
    Ok(v)
}
