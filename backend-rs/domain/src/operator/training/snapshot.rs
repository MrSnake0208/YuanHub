use super::*;
use settings::*;

fn strategy(v: &Value) -> Result<()> {
    if !matches!(s(&v["strategy"]), "overall" | "priority") {
        return Err(bad("strategy", "Invalid strategy"));
    }
    Ok(())
}
fn state(v: &Value) -> Result<()> {
    for x in obj(v, "state")?.values() {
        quantities(x)?;
    }
    Ok(())
}
fn daily(v: &Value, prefs: &Value, d: &str, cat: &Catalog) -> Result<()> {
    allowed(v, "gains spends custom_spend_overrides")?;
    if let Some(x) = v.get("custom_spend_overrides") {
        for id in ids(x, "custom_spend_overrides")? {
            custom_id(id)?;
        }
    }
    for gain in list(&v["gains"], "gains")? {
        string(&gain["id"], "gain.id")?;
        string(&gain["label"], "gain.label")?;
        number(&gain["value"], "gain.value")?;
        if !matches!(s(&gain["kind"]), "count" | "energy") {
            return Err(bad("gain.kind", "Invalid gain kind"));
        }
    }
    for x in list(&v["spends"], "spends")? {
        string(&x["id"], "spend.id")?;
        string(&x["label"], "spend.label")?;
        number(&x["value"], "spend.value")?;
        number(&x["cost_per"], "spend.cost_per")?;
        dispatch(x, prefs, d)?;
        if !matches!(s(&x["kind"]), "count" | "training" | "stage624" | "custom") {
            return Err(bad("spend.kind", "Invalid spend kind"));
        }
        quantities(&x["yield"])?;
        if truth(&x["custom"]) {
            outputs(&x["yield"], "spend.yield", cat)?;
        }
    }
    Ok(())
}
pub(super) fn days(v: &Value) -> impl Iterator<Item = &Value> {
    array(&v["history"])
        .iter()
        .chain(array(&v["result"]["timeline"]))
}
fn fixed(v: &mut Value, cat: &Catalog) -> Result<()> {
    allowed(
        v,
        "version start_date baseline_date context history result pause_periods",
    )?;
    int(&v["version"], "schedule.version", 1, 1)?;
    let start = date(string(&v["start_date"], "start_date")?)?.to_owned();
    let baseline = date(string(&v["baseline_date"], "baseline_date")?)?.to_owned();
    if start > baseline {
        return Err(bad("start_date", "start_date is after baseline_date"));
    }
    let c = &mut v["context"];
    obj(c, "context")?;
    if date(string(&c["date"], "context.date")?)? != baseline {
        return Err(bad("context.date", "Context date must match baseline"));
    }
    state(&c["initial_state"])?;
    state(&c["required_state"])?;
    quantities(&c["stock"])?;
    for g in obj(&c["goals"], "goals")?.values() {
        if g.as_array().is_none_or(|a| a.len() != 3) {
            return Err(bad(
                "goals",
                "Goal must contain level, elite and star level",
            ));
        }
        int(&g[0], "goals.level", 0, 100)?;
        int(&g[1], "goals.elite", 0, 17)?;
        int(&g[2], "goals.star_level", 0, 31)?;
    }
    levels(&c["levels"])?;
    strategy(c)?;
    ids(&c["agent_order"], "context.agent_order")?;
    preferences(&mut c["preferences"], cat)?;
    if let Some(baselines) = c["plan_baselines"].as_object() {
        for (d, b) in baselines {
            date(d)?;
            for x in array(&b["spends"]) {
                dispatch(x, &c["preferences"], d)?;
            }
        }
    }
    let prefs = &v["context"]["preferences"];
    let history = list(&v["history"], "history")?;
    let r = &v["result"];
    obj(r, "result")?;
    list(&r["timeline"], "timeline")?;
    if !matches!(
        s(&r["status"]),
        "complete" | "invalid" | "blocked" | "horizon" | "paused"
    ) {
        return Err(bad("result.status", "Invalid simulation status"));
    }
    if r.get("eta_days") != Some(&Value::Null) {
        int(&r["eta_days"], "eta_days", 0, 90)?;
    }
    state(&r["remaining"])?;
    list(&r["blocked"], "blocked")?;
    let mut last = "";
    for (i, x) in days(v).enumerate() {
        let d = date(string(&x["date"], "day.date")?)?;
        if d <= last || d < start.as_str() {
            return Err(bad("timeline", "Day dates must be unique and ordered"));
        }
        if (i < history.len()) != (d < baseline.as_str()) {
            return Err(bad(
                "baseline_date",
                "History and future dates must match the baseline",
            ));
        }
        last = d;
        state(&x["start"])?;
        state(&x["end"])?;
        for k in ["planned", "recommended"] {
            daily(&x[k], prefs, d, cat)?;
        }
        let mut progress = x["end"] != x["start"];
        for k in ["yield", "used", "surplus"] {
            quantities(&x[k])?;
            progress |= obj(&x[k], k)?.values().any(|v| v.as_f64() != Some(0.));
        }
        for k in ["errors", "warnings", "progress_rows"] {
            list(&x[k], k)?;
        }
        if progress && (!array(&x["errors"]).is_empty() || truth(&x["paused"])) {
            return Err(bad(
                "timeline",
                "Paused or invalid days cannot produce progress",
            ));
        }
    }
    Ok(())
}
fn zone(id: &str) -> bool {
    if id.parse::<chrono_tz::Tz>().is_ok() || id == "Z" {
        return true;
    }
    let offset = ["UTC", "GMT", "UT"]
        .iter()
        .find_map(|prefix| id.strip_prefix(prefix))
        .unwrap_or(id);
    if offset.is_empty() {
        return true;
    }
    let Some(raw) = offset.strip_prefix(['+', '-']) else {
        return false;
    };
    let digits = raw.replace(':', "");
    if !digits.bytes().all(|b| b.is_ascii_digit()) || !matches!(digits.len(), 1 | 2 | 4 | 6) {
        return false;
    }
    if raw.contains(':') && (!matches!(raw.len(), 5 | 8) || raw.split(':').any(|x| x.len() != 2)) {
        return false;
    }
    let n = digits.parse::<u32>().unwrap_or_default();
    let n = match digits.len() {
        1 | 2 => n * 10000,
        4 => n * 100,
        _ => n,
    };
    n <= 180000 && n % 100 < 60 && (n / 100) % 100 < 60
}
pub fn schedule(mut v: Value, cat: &Catalog) -> Result<Value> {
    allowed(
        &v,
        "schema_version rules_version timezone strategy agent_order preferences manual_plans schedule expected_revision client_features",
    )?;
    version(&v)?;
    int(&v["rules_version"], "rules_version", 13, 13)?;
    if !zone(s(&v["timezone"])) || s(&v["timezone"]).is_empty() {
        return Err(bad("timezone", "Invalid timezone"));
    }
    strategy(&v)?;
    for id in ids(&v["agent_order"], "agent_order")? {
        cat.operator(id)?;
    }
    preferences(&mut v["preferences"], cat)?;
    for (d, p) in obj(&v["manual_plans"], "manual_plans")? {
        daily(p, &v["preferences"], date(d)?, cat)?;
    }
    if v.get("schedule").is_none() {
        return Err(bad(
            "schedule",
            "schedule is required (null for an unfixed plan)",
        ));
    }
    if !v["schedule"].is_null() {
        fixed(&mut v["schedule"], cat)?;
    }
    strip(&mut v, "expected_revision");
    Ok(v)
}
