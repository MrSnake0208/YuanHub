use super::*;
pub mod combat;
pub(super) mod equipment;
pub mod replay;
fn problem(id: &str, field: &str, msg: impl AsRef<str>) -> Error {
    located(invalid(msg), Some(id), Some(field))
}
pub fn conflict(id: &str) -> Error {
    located(
        err(
            409,
            "operator_revision_conflict",
            "Operator revision has changed",
        ),
        Some(id),
        Some("expected_revision"),
    )
}
pub fn expected(id: &str, body: &Value) -> Result<i64> {
    let mut count = 0;
    for k in body
        .as_object()
        .ok_or_else(|| invalid("Invalid request"))?
        .keys()
    {
        match k.as_str() {
            "expected_revision" | "reason" => {}
            "level"
            | "elite"
            | "level_breakthrough_stage"
            | "star_level"
            | "huaji"
            | "huaji_legacy"
            | "combat_stats"
            | "star_stones"
            | "disc_loadouts" => count += 1,
            _ => return Err(problem(id, k, format!("Unsupported field: {k}"))),
        }
    }
    let rev = body["expected_revision"].as_i64().ok_or_else(|| {
        problem(
            id,
            "expected_revision",
            "expected_revision must be an integer",
        )
    })?;
    if rev < 0 {
        return Err(problem(
            id,
            "expected_revision",
            "expected_revision must be non-negative",
        ));
    }
    let reason = body["reason"]
        .as_str()
        .ok_or_else(|| problem(id, "reason", "reason is required"))?;
    if !matches!(
        reason,
        "manual_correction" | "local_migration" | "v3_import"
    ) {
        return Err(problem(id, "reason", "Invalid correction reason"));
    }
    if count == 0 {
        return Err(problem(id, "", "At least one patch field is required"));
    }
    Ok(rev)
}
pub(super) fn valid(level: i64, stage: i64) -> bool {
    (1..=100).contains(&level) && ((level - 1) / 10..=(level / 10).min(9)).contains(&stage)
}
pub fn stage(e: &Value) -> Value {
    let level = e["level"].as_i64().unwrap_or(0);
    match e["level_breakthrough_stage"].as_i64() {
        Some(x) if valid(level, x) => json!(x),
        _ if (1..=100).contains(&level) && (level == 100 || level % 10 != 0) => {
            json!((level - 1) / 10)
        }
        _ => Value::Null,
    }
}
fn facts(owned: bool, stage: Value, awakened: Value) -> Value {
    json!({"owned":owned,"stage":stage,"awakened":awakened})
}
fn fail(code: &str) -> Error {
    located(err(422, code, code), None, Some("huaji"))
}
pub(super) fn legacy(raw: i64, c: &Value, prior: &Value) -> Result<Value> {
    if !(0..=if c["sp_of"].is_null() { 31 } else { 5 }).contains(&raw) {
        return Err(fail("invalid_star_level"));
    }
    if maximum(c) == 19 && raw > 19 {
        return Ok(facts(true, Value::Null, Value::Null));
    }
    let awake = prior["awakened"].clone();
    if raw == 0 {
        if awake == true {
            return Err(fail("huaji_conflict"));
        }
        return Ok(facts(false, json!(0), awake));
    }
    if raw == 31 || awake == true && awakening(c) {
        return Ok(facts(true, json!(25), json!(true)));
    }
    Ok(facts(
        true,
        json!(if c["sp_of"].is_null() {
            raw.min(25)
        } else {
            6 * (raw - 1) + 1
        }),
        awake,
    ))
}
fn anomalous(x: &Value, c: &Value) -> bool {
    maximum(c) == 19 && x.as_i64().is_some_and(|n| n > 19)
}
pub(super) fn display_facts(e: &Value, c: &Value) -> Value {
    if !e["huaji"].is_null() {
        let mut v = fields(&e["huaji"], "owned stage awakened");
        if anomalous(&v["stage"], c) {
            v["stage"] = Value::Null
        } else if v["owned"] == true && v["awakened"] == true && awakening(c) {
            v["stage"] = json!(25)
        }
        return v;
    }
    let raw = e["star_level"].as_i64().unwrap_or(0);
    if c.is_null()
        || raw < 0
        || raw > if c["sp_of"].is_null() { 31 } else { 5 }
        || anomalous(&e["star_level"], c)
    {
        return facts(raw > 0, json!((raw == 0).then_some(0)), Value::Null);
    }
    legacy(raw, c, &Value::Null)
        .unwrap_or_else(|_| facts(raw > 0, json!((raw == 0).then_some(0)), Value::Null))
}
pub(super) fn patch_facts(node: &Value, c: &Value, prior: &Value) -> Result<Value> {
    let bad = || fail("invalid_huaji");
    if !only(node, "owned stage awakened") || *node == json!({}) {
        return Err(bad());
    }
    let mut v = prior.clone();
    for k in ["owned", "stage", "awakened"] {
        if let Some(n) = node.get(k) {
            v[k] = n.clone()
        }
    }
    let owned = v["owned"].as_bool().ok_or_else(bad)?;
    if !v["awakened"].is_null() && !v["awakened"].is_boolean() {
        return Err(bad());
    }
    let awake = v["awakened"] == true;
    if awake && v["stage"].is_null() {
        v["stage"] = json!(25)
    }
    let n = v["stage"].as_i64();
    if !v["stage"].is_null() && n.is_none_or(|i| !(0..=maximum(c)).contains(&i))
        || !owned && (n != Some(0) || awake)
        || owned && n == Some(0)
    {
        return Err(bad());
    }
    if awake && n != Some(25) {
        return Err(fail("awakening_requires_five_star"));
    }
    if !c["sp_of"].is_null() && !matches!(n, None | Some(0 | 1 | 7 | 13 | 19 | 25)) {
        return Err(bad());
    }
    if node["awakened"] == true && !awakening(c) {
        return Err(fail("awakening_not_supported"));
    }
    Ok(v)
}
fn stars(id: &str, body: &Value, c: &Value, existed: bool, e: &mut Value) -> Result<()> {
    let base = c["sp_of"].is_null();
    let old = e["star_level"].clone();
    if let Some(v) = body.get("star_level") {
        let raw = v
            .as_i64()
            .ok_or_else(|| problem(id, "star_level", "star_level must be an integer"))?;
        if !(0..=if base { 31 } else { 5 }).contains(&raw) {
            let mut error = located(
                err(
                    422,
                    "invalid_star_level",
                    if base {
                        "star_level must be 0..31"
                    } else {
                        "SP star_level must be 0..5"
                    },
                ),
                Some(id),
                Some("star_level"),
            );
            error.1["entry_id"] = json!(id);
            return Err(error);
        }
        if anomalous(v, c) {
            return Err(located(
                err(
                    422,
                    "invalid_star_level",
                    "Hidden rarity progress requires review",
                ),
                Some(id),
                Some("star_level"),
            ));
        }
        e["star_level"] = v.clone();
        e["huaji"] = legacy(raw, c, &e["huaji"])?;
        if e["huaji_legacy"].is_null() {
            e["huaji_legacy"] = if existed {
                json!({"raw":old,"source":"legacy_current"})
            } else {
                json!({"raw":raw,"source":body["reason"]})
            }
        }
    }
    if let Some(node) = body.get("huaji") {
        let h = patch_facts(node, c, &e["huaji"])?;
        let prior = &e["huaji"];
        if body.get("star_level").is_some()
            && (h["owned"] != prior["owned"]
                || body["star_level"] != 31
                    && !prior["stage"].is_null()
                    && h["stage"] != prior["stage"]
                || body["star_level"] == 31 && h["awakened"] != true)
        {
            return Err(located(
                err(
                    422,
                    "huaji_conflict",
                    "Conflicting legacy and normalized huaji",
                ),
                Some(id),
                Some("huaji"),
            ));
        }
        if h["owned"] == false {
            e["star_level"] = json!(0)
        } else if let Some(n) = h["stage"].as_i64() {
            e["star_level"] = json!(if base { n } else { (n - 1) / 6 + 1 })
        }
        e["huaji"] = h;
        if e["huaji_legacy"].is_null() {
            e["huaji_legacy"] = json!({"raw":old,"source":"legacy_current"})
        }
    }
    if let Some(t) = body.get("huaji_legacy") {
        if body.get("huaji").is_none() {
            return Err(problem(
                id,
                "huaji_legacy",
                "Legacy trace requires independent facts",
            ));
        }
        if !exact(t, "raw source")
            || !matches!(t["raw"].as_i64(), Some(0..=31))
            || t["source"].as_str().is_none_or(|x| len(x) > 128)
        {
            return Err(problem(id, "huaji_legacy", "Invalid legacy trace"));
        }
        e["huaji_legacy"] = t.clone()
    }
    Ok(())
}
fn stale(e: &mut Value) {
    let stats = &e["combat_stats"];
    if stats["observed_status"] != "unavailable"
        && (!stats["observed_attack"].is_null() || !stats["observed_hp"].is_null())
    {
        e["combat_stats"]["observed_status"] = json!("stale")
    }
}
fn empty() -> Value {
    json!({"elite":0,"star_level":0,"level":0,"discs":[],"disc_loadouts":[],"star_stones":[],"revision":0})
}
pub fn normalize(entry: &Value, c: &Value) -> Value {
    let mut e = fields(
        entry,
        "elite star_level level discs star_stones disc_loadouts combat_stats revision listed_baseline_at updated_at huaji huaji_legacy level_breakthrough_stage",
    );
    if e["revision"].is_null() {
        e["revision"] = json!(0)
    }
    let mut loadouts = array(&entry["disc_loadouts"]).to_vec();
    if loadouts.is_empty() && !array(&entry["discs"]).is_empty() {
        loadouts.push(json!({"id":"disc_1","name":"命盘一","discs":entry["discs"]}))
    }
    for v in &mut loadouts {
        *v = fields(v, "id name discs status target_discs");
        if v["status"].is_null() {
            v["status"] = json!("unmarked")
        }
        for k in ["discs", "target_discs"] {
            v[k] = Value::Array(
                array(&v[k])
                    .iter()
                    .map(|d| {
                        let mut disc = fields(d, "ot_name abbreviation color desp");
                        if let Some(x) = equipment::disc(c, &d["ot_name"]) {
                            disc["ot_name"] = x["ot_name"].clone()
                        }
                        disc
                    })
                    .collect(),
            );
        }
    }
    e["discs"] = loadouts
        .first()
        .map(|l| l["discs"].clone())
        .unwrap_or(json!([]));
    e["disc_loadouts"] = Value::Array(loadouts);
    e["star_stones"] = Value::Array(
        array(&entry["star_stones"])
            .iter()
            .map(|stone| {
                let mut v = fields(stone, "name type level");
                match s(&stone["type"]) {
                    "main" => v["type"] = json!("main1"),
                    "assist" => v["type"] = json!("assist1"),
                    _ => {}
                }
                v
            })
            .collect(),
    );
    if !entry["combat_stats"].is_null() {
        let mut stats = fields(
            &entry["combat_stats"],
            "observed_attack observed_hp manual_attack manual_hp source observed_at observed_status combat_input_signature observed_inputs display_mode oddities",
        );
        if stats["oddities"].is_null() {
            stats["oddities"] = json!({})
        }
        if !stats["display_mode"].is_null() {
            stats["display_mode"] = fields(&stats["display_mode"], "attack hp")
        }
        if !stats["observed_inputs"].is_null() {
            stats["observed_inputs"] = fields(
                &stats["observed_inputs"],
                "level elite star_level oddities_signature equipped_star_stones_signature huaji level_breakthrough_stage",
            );
            if !stats["observed_inputs"]["huaji"].is_null() {
                stats["observed_inputs"]["huaji"] =
                    fields(&stats["observed_inputs"]["huaji"], "owned stage awakened")
            }
        }
        e["combat_stats"] = stats;
    }
    e
}
pub fn display(entry: &Value, c: &Value, read: bool) -> Value {
    let mut e = normalize(entry, c);
    e["huaji"] = display_facts(entry, c);
    if anomalous(&entry["huaji"]["stage"], c) {
        e["huaji_legacy"] =
            json!({"raw":entry["huaji"]["stage"],"source":"historical_invalid_stage"})
    } else if e["huaji_legacy"].is_null() {
        e["huaji_legacy"] = json!({"raw":entry["star_level"],"source":"legacy_current"})
    }
    e["level_breakthrough_stage"] = stage(entry);
    let inputs = &e["combat_stats"]["observed_inputs"];
    if read && e["combat_stats"]["observed_status"] == "valid" {
        if inputs["huaji"].is_null() {
            e["combat_stats"]["observed_status"] = json!("stale")
        } else if stage(inputs).is_null() {
            e["combat_stats"]["observed_status"] = json!("unverified")
        }
    }
    if let Some(values) = e
        .get_mut("combat_stats")
        .and_then(|x| x.get_mut("oddities"))
        .and_then(Value::as_object_mut)
    {
        for v in values.values_mut() {
            if let Some(x) = v["current"].as_f64().filter(|x| x.fract() == 0.0) {
                v["current"] = json!(x as i64)
            }
        }
    }
    e
}
pub struct Patch<'a> {
    pub id: &'a str,
    pub body: &'a Value,
    pub catalog: &'a Value,
    pub specific: &'a Value,
    pub generic: &'a Value,
    pub members: &'a [String],
    pub now: Value,
}
pub struct Changes {
    pub stale: bool,
    pub entry: Value,
    pub updates: Vec<(String, Value)>,
    pub correction: Value,
}
impl Patch<'_> {
    pub fn prepare(self) -> Result<Changes> {
        let Self {
            id,
            body,
            catalog: c,
            specific,
            generic,
            members,
            now,
        } = self;
        let expected = expected(id, body)?;
        let lookup = |key: &str| specific.get(key).or_else(|| generic.get(key));
        let existed = lookup(id).is_some();
        let before = if let Some(e) = lookup(id) {
            normalize(e, c)
        } else {
            let mut e = empty();
            if let Some(shared) = members.iter().find_map(|k| lookup(k)) {
                for k in ["level", "elite", "level_breakthrough_stage"] {
                    e[k] = shared[k].clone()
                }
            }
            e
        };
        if before["revision"] != expected {
            return Err(conflict(id));
        }
        let mut e = before.clone();
        e["huaji"] = display_facts(&before, c);
        e["level_breakthrough_stage"] = stage(&before);
        if e["level_breakthrough_stage"].is_null()
            && let Some(shared) = members
                .iter()
                .map(|k| &specific[k])
                .filter(|v| v["level"] == before["level"])
                .map(stage)
                .find(|v| !v.is_null())
        {
            e["level_breakthrough_stage"] = shared
        }
        for (k, max) in [("level", 100), ("elite", 17)] {
            if let Some(v) = body.get(k) {
                let n = v
                    .as_i64()
                    .ok_or_else(|| problem(id, k, format!("{k} must be an integer")))?;
                if !(0..=max).contains(&n) {
                    return Err(problem(id, k, format!("{k} must be 0..{max}")));
                }
                if k == "level" && v != &before[k] {
                    e["level_breakthrough_stage"] = Value::Null
                }
                e[k] = v.clone()
            }
        }
        if let Some(v) = body.get("level_breakthrough_stage") {
            if !v.is_null()
                && v.as_i64()
                    .is_none_or(|n| !valid(e["level"].as_i64().unwrap_or(0), n))
            {
                return Err(located(
                    err(
                        422,
                        "invalid_level_breakthrough",
                        "Breakthrough stage must match the current level and be 0..9",
                    ),
                    Some(id),
                    Some("level_breakthrough_stage"),
                ));
            }
            e["level_breakthrough_stage"] = v.clone();
        }
        stars(id, body, c, existed, &mut e)?;
        equipment::apply(id, body, c, &mut e)?;
        let changed = before["level"] != e["level"]
            || before["elite"] != e["elite"]
            || stage(&before) != stage(&e)
            || display_facts(&before, c) != e["huaji"];
        let inputs_changed = changed || equipment::stones_changed(&before, &e);
        let is_stale = combat::apply(id, body, c, &mut e, inputs_changed)?;
        let same = existed
            && !changed
            && ["disc_loadouts", "star_stones", "combat_stats"]
                .iter()
                .all(|k| before[k] == e[k]);
        if same {
            e["star_level"] = before["star_level"].clone();
            e["huaji_legacy"] = before["huaji_legacy"].clone()
        }
        if body.get("huaji").is_none()
            && body.get("star_level").is_none()
            && anomalous(&before["huaji"]["stage"], c)
        {
            e["huaji"] = before["huaji"].clone()
        }
        e["level_breakthrough_stage"] = stage(&e);
        if same {
            return Ok(Changes {
                stale: is_stale,
                entry: e,
                updates: vec![],
                correction: Value::Null,
            });
        }
        e["revision"] = json!(expected.checked_add(1).ok_or_else(storage)?);
        e["updated_at"] = now.clone();
        let mut updates = vec![(id.to_owned(), e.clone())];
        for key in members.iter().filter(|k| k.as_str() != id) {
            let source = specific.get(key);
            let mut other = if let Some(x) = source {
                x.clone()
            } else if let Some(x) = generic.get(key) {
                normalize(x, &Value::Null)
            } else {
                empty()
            };
            let differs = other["level"] != e["level"]
                || other["elite"] != e["elite"]
                || stage(&other) != stage(&e);
            if source.is_some() && !differs {
                continue;
            }
            if differs {
                for k in ["level", "elite", "level_breakthrough_stage"] {
                    other[k] = e[k].clone()
                }
                stale(&mut other)
            }
            other["revision"] = json!(if source.is_some() {
                other["revision"]
                    .as_i64()
                    .unwrap_or(0)
                    .checked_add(1)
                    .ok_or_else(storage)?
            } else {
                1
            });
            other["updated_at"] = now.clone();
            updates.push((key.clone(), other));
        }
        let mut audit = json!({"operator_id":id,"reason":body["reason"],"created_at":now,"level_breakthrough_stage":e["level_breakthrough_stage"]});
        let mut keys = vec![];
        for k in [
            "level",
            "level_breakthrough_stage",
            "elite",
            "star_level",
            "huaji",
            "disc_loadouts",
            "star_stones",
            "combat_stats",
        ] {
            if body.get(k).is_some() {
                keys.push(k);
                audit[k] = e[k].clone();
                if matches!(k, "star_level" | "huaji") {
                    for f in ["star_level", "huaji", "huaji_legacy"] {
                        audit[f] = e[f].clone()
                    }
                }
            }
        }
        audit["fields"] = json!(keys);
        Ok(Changes {
            stale: is_stale,
            entry: e,
            updates,
            correction: audit,
        })
    }
}
