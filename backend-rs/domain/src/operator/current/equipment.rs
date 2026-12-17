use super::*;
pub(in crate::operator) fn disc<'a>(c: &'a Value, name: &Value) -> Option<&'a Value> {
    let ds = array(&c["discs"]);
    ds.iter()
        .find(|d| d["ot_name"] == *name)
        .or_else(|| ds.iter().find(|d| array(&d["aliases"]).contains(name)))
}
fn bad(id: &str, path: &str, msg: &str) -> Error {
    located(err(422, "invalid_disc_loadout", msg), Some(id), Some(path))
}
fn parse_discs(id: &str, raw: &Value, c: &Value, path: &str) -> Result<Value> {
    let mut names = HashSet::new();
    let list = raw.as_array().filter(|a| a.len() <= 3).ok_or_else(|| {
        bad(
            id,
            path,
            "loadout discs must be an array with at most three items",
        )
    })?;
    let mut out = vec![];
    for (i, d) in list.iter().enumerate() {
        let p = format!("{path}[{i}].ot_name");
        if !exact(d, "ot_name") || !d["ot_name"].is_string() {
            return Err(bad(id, &p, "ot_name is required"));
        }
        let x = disc(c, &d["ot_name"])
            .ok_or_else(|| bad(id, &p, "disc is not in the operator catalog"))?;
        if !names.insert(s(&x["ot_name"])) {
            return Err(bad(
                id,
                path,
                "disc ot_name must be unique within a loadout",
            ));
        }
        out.push(fields(x, "ot_name abbreviation color desp"))
    }
    Ok(Value::Array(out))
}
fn loadouts(id: &str, raw: &Value, c: &Value, existing: &[Value]) -> Result<Value> {
    let input = raw
        .as_array()
        .ok_or_else(|| bad(id, "disc_loadouts", "disc_loadouts must be an array"))?;
    if input.len() > 2 {
        return Err(bad(
            id,
            "disc_loadouts",
            "disc_loadouts supports at most two loadouts",
        ));
    }
    let mut out = vec![];
    let mut ids = HashSet::new();
    for (i, v) in input.iter().enumerate() {
        let path = format!("disc_loadouts[{i}]");
        if !only(v, "id name discs status target_discs") {
            return Err(bad(id, &path, "Invalid loadout"));
        }
        let key = s(&v["id"]).trim();
        if !(1..=64).contains(&len(key)) || !ids.insert(key) {
            return Err(bad(
                id,
                &format!("{path}.id"),
                "loadout id must be unique with length 1..64",
            ));
        }
        let name = match v["name"].as_str().map(str::trim) {
            None if !v["name"].is_null() => {
                return Err(bad(
                    id,
                    &format!("{path}.name"),
                    "loadout name must be a string",
                ));
            }
            Some("") | None => {
                if i == 0 {
                    "命盘一"
                } else {
                    "命盘二"
                }
            }
            Some(x) if len(x) <= 64 => x,
            _ => {
                return Err(bad(
                    id,
                    &format!("{path}.name"),
                    "loadout name length must be 1..64",
                ));
            }
        };
        let prior = existing.get(i).unwrap_or(&Value::Null);
        let status = match v.get("status") {
            None => prior["status"].as_str().unwrap_or("unmarked"),
            Some(x) if matches!(s(x), "unmarked" | "reroll" | "perfect") => s(x),
            _ => return Err(bad(id, &format!("{path}.status"), "Invalid disc status")),
        };
        let discs = parse_discs(id, &v["discs"], c, &format!("{path}.discs"))?;
        let targets = if let Some(x) = v.get("target_discs") {
            parse_discs(id, x, c, &format!("{path}.target_discs"))?
        } else {
            json!(array(&prior["target_discs"]))
        };
        out.push(
            json!({"id":key,"name":name,"discs":discs,"status":status,"target_discs":targets}),
        );
    }
    let tail = existing.get(input.len()..).unwrap_or_default();
    if tail
        .iter()
        .any(|x| x["status"] != "unmarked" || !array(&x["target_discs"]).is_empty())
    {
        for mut x in tail.iter().cloned() {
            x["discs"] = json!([]);
            out.push(x)
        }
    }
    Ok(Value::Array(out))
}
pub(super) fn stones_changed(a: &Value, b: &Value) -> bool {
    fn sorted(v: &Value) -> Vec<&Value> {
        let mut list = array(&v["star_stones"]).iter().collect::<Vec<_>>();
        list.sort_by_key(|x| s(&x["type"]));
        list
    }
    sorted(a) != sorted(b)
}
pub(super) fn apply(id: &str, body: &Value, c: &Value, e: &mut Value) -> Result<()> {
    if let Some(v) = body.get("disc_loadouts") {
        e["disc_loadouts"] = loadouts(id, v, c, array(&e["disc_loadouts"]))?;
        e["discs"] = array(&e["disc_loadouts"])
            .first()
            .map(|x| x["discs"].clone())
            .unwrap_or(json!([]));
    }
    if let Some(v) = body.get("star_stones") {
        let error = |path: &str, msg: &str| {
            located(
                err(422, "invalid_equipped_star_stones", msg),
                Some(id),
                Some(path),
            )
        };
        let input = v
            .as_array()
            .ok_or_else(|| error("star_stones", "star_stones must be an array"))?;
        let mut types = HashSet::new();
        let mut stones = vec![];
        for (i, x) in input.iter().enumerate() {
            let path = format!("star_stones[{i}]");
            if !only(x, "name type level") {
                return Err(error(&path, "Invalid star stone"));
            }
            let t = s(&x["type"]).trim();
            if !matches!(
                t,
                "main1" | "main2" | "main3" | "assist1" | "assist2" | "assist3"
            ) || !types.insert(t)
            {
                return Err(error(
                    &format!("{path}.type"),
                    "star stone type must be unique and one of main1..main3 or assist1..assist3",
                ));
            }
            let name = s(&x["name"]).trim();
            if !(1..=128).contains(&len(name)) {
                return Err(error(
                    &format!("{path}.name"),
                    "star stone name must be a non-empty string",
                ));
            }
            if !matches!(x["level"].as_i64(), Some(0..=2147483647)) {
                return Err(error(
                    &format!("{path}.level"),
                    "star stone level must be a non-negative integer",
                ));
            }
            let catalog = array(&c["star_stones"]);
            if !catalog.is_empty()
                && !catalog
                    .iter()
                    .any(|v| v["type"] == t || v["type"] == t[..t.len() - 1])
            {
                return Err(error(
                    &format!("{path}.type"),
                    "star stone type is not supported by the operator catalog",
                ));
            }
            stones.push(json!({"name":name,"type":t,"level":x["level"]}));
        }
        e["star_stones"] = Value::Array(stones);
    }
    Ok(())
}
