use super::*;
use current::{combat, equipment};
pub struct View<'a> {
    pub account: &'a str,
    pub game: &'a str,
    pub specific: &'a Value,
    pub generic: &'a Value,
    pub legacy: &'a Value,
    pub confirm: bool,
}
pub struct Prepared {
    pub response: Value,
    pub patch: Option<Value>,
    pub base: String,
    shared: Value,
}
impl Prepared {
    pub fn restrict_scan(&mut self, entry: &Value) {
        if ["manual_attack", "manual_hp", "display_mode"]
            .iter()
            .any(|k| entry["combat_stats"].get(*k).is_some())
        {
            self.patch = None;
            self.shared = Value::Null;
            let id = s(&entry["operator_id"]);
            reject(
                &mut self.response,
                located(
                    err(
                        422,
                        "scan_field_not_allowed",
                        "OpenAPI scan import cannot change manual values or display_mode",
                    ),
                    Some(id),
                    Some("combat_stats"),
                ),
            );
        }
    }
}
fn validate(e: &mut Value, c: &Value) -> Result<Vec<Value>> {
    let id = s(&e["operator_id"]).to_owned();
    let fail = |code, msg, k: &str| located(err(422, code, msg), Some(&id), Some(k));
    for (x, k) in [
        (&e["observed_at"], "observed_at"),
        (
            &e["combat_stats"]["observed_at"],
            "combat_stats.observed_at",
        ),
    ] {
        if !x.is_null() {
            instant(x).map_err(|_| fail("schema_validation_failed", "Invalid timestamp", k))?;
        }
    }
    if !c["sp_of"].is_null() {
        if e["star_level"] == 30 || e["star_level"] == 31 && awakening(c) {
            e["huaji"] = json!({"owned":true,"stage":25,"awakened":e["star_level"]==31});
            e.as_object_mut()
                .ok_or_else(storage)?
                .shift_remove("star_level");
        } else if e["star_level"].as_i64().is_some_and(|n| n > 5) {
            return Err(fail(
                "invalid_star_level",
                "star_level is invalid for this catalog operator",
                "star_level",
            ));
        }
    }
    let mut warnings = array(&e["warnings"])
        .iter()
        .map(|w| issue("producer_warning", s(w), None))
        .collect::<Vec<_>>();
    if !e["name"].is_null() && e["name"] != c["name"] {
        warnings.push(issue(
            "catalog_name_mismatch",
            "name differs from the public catalog",
            Some("name"),
        ))
    }
    if let Some(od) = e["combat_stats"]["oddities"].as_object() {
        if e["section_status"]["oddities"] == "ready" && od.len() != 3 {
            return Err(fail(
                "invalid_oddities",
                "ready oddities must include attack, hp, and special",
                "combat_stats.oddities",
            ));
        }
        if s(&c["special_oddity_name"]).trim().is_empty() {
            warnings.push(issue(
                "catalog_oddity_name_missing",
                "Public catalog has no special oddity display name",
                None,
            ))
        }
        for (k, max) in ["attack", "hp", "special"]
            .into_iter()
            .zip(combat::limits(c)?)
        {
            if let Some(x) = od.get(k) {
                combat::oddity(&id, k, &x["current"], max)?;
                if x.get("max").is_some_and(|n| *n != max) {
                    warnings.push(issue(
                        "oddity_max_mismatch",
                        &format!("{k}.max differs from the catalog limit"),
                        Some(&format!("combat_stats.oddities.{k}.max")),
                    ))
                }
            }
        }
    }
    if let Some(loadouts) = e.get_mut("disc_loadouts").and_then(Value::as_array_mut) {
        for (i, l) in loadouts.iter_mut().enumerate() {
            for k in ["discs", "target_discs"] {
                let mut seen = HashSet::new();
                for (j, d) in l
                    .get_mut(k)
                    .and_then(Value::as_array_mut)
                    .into_iter()
                    .flatten()
                    .enumerate()
                {
                    let cat = equipment::disc(c, &d["ot_name"]).ok_or_else(|| {
                        fail(
                            "invalid_disc_loadout",
                            "disc is not in the operator catalog",
                            &format!("disc_loadouts[{i}].{k}[{j}].ot_name"),
                        )
                    })?;
                    if !seen.insert(s(&cat["ot_name"])) {
                        return Err(fail(
                            "invalid_disc_loadout",
                            "disc ot_name must be unique within a loadout",
                            &format!("disc_loadouts[{i}].{k}"),
                        ));
                    }
                    d["ot_name"] = cat["ot_name"].clone();
                }
            }
        }
    }
    let mut seen = HashSet::new();
    for (i, x) in array(&e["equipped_star_stones"]).iter().enumerate() {
        let t = s(&x["type"]);
        let allowed = array(&c["star_stones"]);
        if !seen.insert(t)
            || !allowed.is_empty()
                && !allowed.iter().any(|v| {
                    v["type"] == t || v["type"] == t.trim_end_matches(|c: char| c.is_ascii_digit())
                })
        {
            return Err(fail(
                "invalid_equipped_star_stones",
                "star stone type is not supported by the operator catalog",
                &format!("equipped_star_stones[{i}].type"),
            ));
        }
    }
    Ok(warnings)
}
fn patch(e: &Value, scan: bool, confirm: bool, match_review: bool) -> Value {
    let include = |k: &str| {
        (confirm || !match_review)
            && match s(&e["section_status"][k]) {
                "unavailable" => false,
                "review" => confirm,
                _ => true,
            }
    };
    let mut p = json!({"reason":"v3_import"});
    for (k, section) in [
        ("level", "basic"),
        ("elite", "basic"),
        ("level_breakthrough_stage", "breakthrough"),
        ("star_level", "huaji"),
        ("huaji", "huaji"),
        ("huaji_legacy", "huaji"),
        ("disc_loadouts", "disc_loadouts"),
    ] {
        if include(section)
            && let Some(x) = e.get(k)
            && !(scan && k == "level_breakthrough_stage" && x.is_null())
            && (k != "huaji_legacy" || e.get("huaji").is_some())
        {
            p[k] = x.clone()
        }
    }
    if scan && let Some(h) = p.get_mut("huaji").and_then(Value::as_object_mut) {
        h.retain(|_, v| !v.is_null())
    }
    if include("equipment")
        && let Some(xs) = e["equipped_star_stones"].as_array()
    {
        p["star_stones"]=Value::Array(xs.iter().map(|x|json!({"type":x["type"],"name":x["name"].as_str().unwrap_or(s(&x["stone_id"])),"level":x["level"]})).collect())
    }
    if let Some(stats) = e["combat_stats"].as_object() {
        for (k, v) in stats {
            if include(if k == "oddities" {
                "oddities"
            } else {
                "combat_stats"
            }) {
                p["combat_stats"][k] = v.clone()
            }
        }
        if scan && p["combat_stats"].is_object() {
            p["combat_stats"]["source"] = json!("scan")
        }
    }
    p
}
impl View<'_> {
    pub fn prepare(
        &self,
        r: &Value,
        entry: &Value,
        c: &Value,
        members: &[String],
    ) -> Result<Prepared> {
        let id = s(&entry["operator_id"]);
        let old = self
            .specific
            .get(id)
            .or_else(|| self.generic.get(id))
            .or_else(|| self.legacy.get(id));
        let latest = old
            .map(|v| current::display(v, c, false))
            .unwrap_or_default();
        let rev = latest["revision"].as_i64().unwrap_or(0);
        let mut item = Prepared {
            response: item(self.account, id, r),
            base: c["sp_of"].as_str().unwrap_or(id).into(),
            patch: None,
            shared: Value::Null,
        };
        item.response["target_revision"] = json!(rev);
        let result = (|| -> Result<()> {
            check_subject(c, id, self.game)?;
            let mut e = entry.clone();
            let mut warnings = validate(&mut e, c)?;
            let scan = r["source_kind"] == "scan";
            let status = |k: &str| {
                e["section_status"]
                    .as_object()
                    .is_some_and(|m| m.values().any(|v| v == k))
            };
            let mismatch = e["match"].get("status").is_some_and(|x| x != "ready");
            let anomaly = maximum(c) == 19 && e["star_level"].as_i64().is_some_and(|n| n > 19);
            let review = mismatch || anomaly || status("review");
            let mut p = patch(&e, scan, self.confirm, mismatch);
            item.shared = fields_present(&p, "level elite level_breakthrough_stage");
            if anomaly {
                p.as_object_mut()
                    .ok_or_else(storage)?
                    .shift_remove("star_level");
                warnings.push(issue("legacy_huaji_requires_review","Hidden rarity legacy value retained in the source record; confirm progress separately",Some("star_level")));
            }
            let mut disc_review = false;
            if scan && let Some(msg) = scan::align(&mut p, array(&latest["disc_loadouts"]))? {
                disc_review = true;
                p.as_object_mut()
                    .ok_or_else(storage)?
                    .shift_remove("disc_loadouts");
                warnings.push(issue(
                    "disc_alignment_requires_review",
                    msg,
                    Some("disc_loadouts"),
                ))
            }
            let out = &mut item.response;
            if p.as_object().is_some_and(|m| m.len() == 1) {
                if review || disc_review {
                    out["status"] = json!("review")
                }
            } else if scan
                && !latest["updated_at"].is_null()
                && instant(&latest["updated_at"])? > instant(&r["effective_at"])?
            {
                out["status"] = json!("review");
                warnings.push(issue(
                    "newer_current_requires_review",
                    "Scan predates the current correction",
                    None,
                ));
            } else {
                if scan
                    && latest["huaji"]["awakened"] == true
                    && p.get("huaji").is_none()
                    && let Some(raw) = p["star_level"].as_i64()
                    && matches!((c["sp_of"].is_null(), raw), (true, 1..=24 | 30) | (false, 1..=4))
                {
                    // Persist the explicit correction so replaying the patch also clears awakening.
                    p["huaji"] = current::legacy(raw, c, &json!({"awakened":false}))?;
                    p.as_object_mut().ok_or_else(storage)?.shift_remove("star_level");
                }
                p["expected_revision"] = json!(rev);
                let changes = current::Patch {
                    id,
                    body: &p,
                    catalog: c,
                    specific: self.specific,
                    generic: self.generic,
                    members,
                    now: timestamp(),
                }
                .prepare()?;
                let after = current::display(&changes.entry, c, false);
                for k in [
                    "level",
                    "level_breakthrough_stage",
                    "elite",
                    "huaji",
                    "disc_loadouts",
                    "star_stones",
                    "combat_stats",
                ] {
                    if p.get(k).is_some() || k == "huaji" && p.get("star_level").is_some() {
                        change(
                            out,
                            if k == "star_stones" {
                                "equipped_star_stones"
                            } else {
                                k
                            },
                            &latest[k],
                            &after[k],
                        )
                    }
                }
                let changed = out["changes"] != json!({});
                out["status"] = json!(if disc_review {
                    "review"
                } else if !changed {
                    "unchanged"
                } else if review && !self.confirm {
                    "review"
                } else if status("partial") {
                    "partial"
                } else {
                    "accepted"
                });
                out["stale"] = json!(changes.stale);
                out["observed_status"] = after["combat_stats"]["observed_status"].clone();
                if changed {
                    out["target_revision"] = after["revision"].clone();
                    item.patch = Some(p)
                }
            }
            out["warnings"] = Value::Array(warnings);
            Ok(())
        })();
        if let Err(e) = result {
            if e.0 >= 500 {
                return Err(e);
            }
            reject(&mut item.response, e)
        }
        Ok(item)
    }
}
pub(super) fn fields_present(v: &Value, keys: &str) -> Value {
    Value::Object(
        keys.split_whitespace()
            .filter_map(|k| v.get(k).map(|x| (k.to_string(), x.clone())))
            .collect(),
    )
}
pub fn shared_conflicts(items: &mut [Prepared]) {
    let mut groups = HashMap::new();
    let mut invalid = HashSet::new();
    for item in items.iter() {
        let values = groups.entry(item.base.clone()).or_insert_with(|| json!({}));
        if item.response["status"] == "rejected" {
            invalid.insert(item.base.clone());
        }
        if let Some(map) = item.shared.as_object() {
            for (k, v) in map {
                if values.get(k).is_some_and(|x| x != v) {
                    invalid.insert(item.base.clone());
                }
                values[k] = v.clone();
            }
        }
    }
    for item in items {
        if invalid.contains(&item.base) && item.response["status"] != "rejected" {
            reject(
                &mut item.response,
                err(
                    422,
                    "shared_growth_conflict",
                    "Related forms have conflicting or invalid shared growth",
                ),
            );
            item.patch = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unambiguous_current_scans_clear_awakening() {
        let base = json!({"operator_id":"a","games":["如鸢"],"rarity":5});
        let sp = json!({"operator_id":"char_084_chendengsp","sp_of":"a","games":["如鸢"],"rarity":5});
        let awake = json!({"owned":true,"stage":25,"awakened":true});
        for (catalog, source, raw, stage) in [
            (&base, "scan", 13, Some(13)),
            (&base, "scan", 30, Some(25)),
            (&base, "scan", 25, None),
            (&base, "scan", 31, None),
            (&sp, "scan", 4, Some(19)),
            (&sp, "scan", 5, None),
            (&base, "backup", 13, None),
        ] {
            let id = s(&catalog["operator_id"]);
            let state = json!({(id):{"huaji":awake,"revision":6,"updated_at":"2026-01-02T00:00:00Z"}});
            let view = View {
                account: "acc",
                game: "如鸢",
                specific: &state,
                generic: &Value::Null,
                legacy: &Value::Null,
                confirm: false,
            };
            let mut r = json!({"record_id":"r","source_kind":source,"effective_at":"2026-01-03T00:00:00Z"});
            let entry = json!({"operator_id":id,"star_level":raw});
            let item = view.prepare(&r, &entry, catalog, &[]).unwrap();
            let Some(stage) = stage else {
                assert_eq!(item.response["status"], "unchanged");
                assert!(item.patch.is_none());
                continue;
            };
            let expected = json!({"owned":true,"stage":stage,"awakened":false});
            assert_eq!(item.response["status"], "accepted");
            assert_eq!(item.response["changes"]["huaji"], json!({"before":awake,"after":expected}));
            let body = item.patch.unwrap();
            assert!(body.get("star_level").is_none());
            assert_eq!(body["huaji"], expected);
            let replay = current::Patch {
                id,
                body: &body,
                catalog,
                specific: &state,
                generic: &Value::Null,
                members: &[],
                now: timestamp(),
            }
            .prepare()
            .unwrap();
            assert_eq!(replay.entry["huaji"], expected);

            r["effective_at"] = json!("2026-01-01T00:00:00Z");
            let older = view.prepare(&r, &entry, catalog, &[]).unwrap();
            assert_eq!(older.response["status"], "review");
            assert!(older.patch.is_none());
        }
    }

    #[test]
    fn older_scan_and_conflicting_forms_never_generate_writes() {
        let state = json!({"a":{"level":10,"level_breakthrough_stage":1,"elite":1,"star_level":1,"revision":6,"updated_at":"2026-01-02T00:00:00Z"}});
        let view = View {
            account: "acc",
            game: "如鸢",
            specific: &state,
            generic: &Value::Null,
            legacy: &Value::Null,
            confirm: false,
        };
        let mut r =
            json!({"record_id":"r","source_kind":"scan","effective_at":"2026-01-01T00:00:00Z"});
        let c = json!({"games":["如鸢"],"rarity":5});
        let forms = vec!["a".to_owned(), "b".to_owned()];
        let entry = json!({"operator_id":"a","level":11,"level_breakthrough_stage":null});
        let older = view.prepare(&r, &entry, &c, &forms).unwrap();
        assert_eq!(older.response["status"], "review");
        assert_eq!(older.response["target_revision"], 6);
        assert!(older.patch.is_none());
        r["effective_at"] = json!("2026-01-03T00:00:00Z");
        let a = view.prepare(&r, &entry, &c, &forms).unwrap();
        assert!(
            a.patch
                .as_ref()
                .unwrap()
                .get("level_breakthrough_stage")
                .is_none()
        );
        let b = view
            .prepare(
                &r,
                &json!({"operator_id":"b","level":13}),
                &json!({"games":["如鸢"],"rarity":5,"sp_of":"a"}),
                &forms,
            )
            .unwrap();
        let mut items = [a, b];
        shared_conflicts(&mut items);
        assert!(
            items
                .iter()
                .all(|x| x.patch.is_none() && x.response["status"] == "rejected")
        );
    }
}
