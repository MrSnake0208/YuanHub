use super::*;
use regex::Regex;
use std::{collections::HashSet, sync::LazyLock};

macro_rules! pattern {
    ($name:ident,$re:literal) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| crate::fixed_pattern(concat!("^", $re, "$")));
    };
}
pattern!(VERSION, r"[A-Za-z0-9._+() -]+");
pattern!(SYMBOL, r"[A-Za-z0-9_.\[\]-]+");
pattern!(STAGE, r"[\p{L}\p{N} _.-]+");
pattern!(NODE, r"[\p{L}\p{N}_\-·@ ]+");
pattern!(ALGO, r"[A-Za-z0-9_]+");
pattern!(REASON, r"[a-z][a-z0-9_]{0,63}");
pattern!(STAR, r"[a-z0-9_]{1,64}");
pattern!(OPERATOR, r"char_[A-Za-z0-9_]{1,80}");
pattern!(
    STACK,
    r"[A-Za-z0-9_][A-Za-z0-9_/.-]*:[A-Za-z0-9_.<>]+:[1-9][0-9]{0,6}"
);
pattern!(
    OCR,
    r"[\p{L}\p{N}\p{Zs}·・，。！？、（）()【】《》+%％:：._-]+"
);
pattern!(RESOLUTION, r"([1-9][0-9]{0,3})x([1-9][0-9]{0,3})");
pattern!(RAW, r"[0-9]{0,8}");
static SENSITIVE: LazyLock<Regex> = LazyLock::new(|| {
    crate::fixed_pattern("(?i)(bearer|token|cookie|https?|acc_|[a-f0-9]{24,}|[0-9]{9,})")
});
fn unique(v: &[String]) -> bool {
    v.iter().collect::<HashSet<_>>().len() == v.len()
}
pub(super) fn valid(b: bool) -> Result<()> {
    if b { Ok(()) } else { Err(invalid()) }
}
fn text(s: &str, max: usize, re: &Regex) -> bool {
    s.encode_utf16().count() <= max && re.is_match(s)
}
fn node(s: &str) -> bool {
    s == "(direct)" || text(s, 64, &NODE)
}
pub(super) fn ocr(s: &str, max: usize) -> bool {
    text(s, max, &OCR) && !SENSITIVE.is_match(s)
}
fn count(v: i32) -> bool {
    (0..=99999999).contains(&v)
}
fn small(v: i32) -> bool {
    (0..=999).contains(&v)
}
fn ms(v: i32) -> bool {
    (0..=600000).contains(&v)
}
fn bag_reason(s: &str) -> bool {
    matches!(
        s,
        "page_conflict" | "threshold_disagree" | "edge_zone" | "count_unresolved"
    )
}
pub(super) fn valid_box(v: &[i32], w: i32, h: i32) -> bool {
    matches!(v,[x,y,a,b] if *x>=0 && *y>=0 && *a>0 && *b>0 && *x<=w-*a && *y<=h-*b)
}
impl Star {
    fn valid(&self) -> bool {
        let e = &self.experience;
        [&self.main, &self.sub]
            .iter()
            .all(|s| small(s.count) && small(s.pages))
            && [e.orange, e.purple, e.white]
                .into_iter()
                .flatten()
                .all(count)
            && [self.capacity.current, self.capacity.capacity]
                .into_iter()
                .flatten()
                .all(small)
            && self.warnings.len() <= 16
            && self.warnings.iter().all(|v| STAR.is_match(v))
            && self
                .error
                .as_ref()
                .is_none_or(|e| STAR.is_match(&e.stage) && STAR.is_match(&e.code))
            && self
                .timing
                .as_ref()
                .is_none_or(|t| ms(t.navigation_ms) && ms(t.total_ms))
            && self
                .settle
                .as_ref()
                .is_none_or(|s| ms(s.max_ms) && ms(s.last_settle_ms) && ms(s.comparisons))
    }
}
// Compare significant digits to powers of ten without rounding through f64.
impl Score {
    pub(super) fn valid(&self, trace: bool) -> bool {
        let raw = self.raw();
        let negative = raw.starts_with('-');
        let abs = raw.trim_start_matches('-');
        let (num, exp) = abs.split_once(['E', 'e']).unwrap_or((abs, "0"));
        let Ok(exp) = exp.parse::<i32>() else {
            return false;
        };
        let (whole, frac) = num.split_once('.').unwrap_or((num, ""));
        let digits = format!("{whole}{frac}");
        let digits = digits.trim_start_matches('0');
        if digits.is_empty() {
            return true;
        }
        if negative && !trace {
            return false;
        }
        let scale = frac.len() as i64 - i64::from(exp);
        let power = digits.len() as i64 - scale - 1;
        let max = if trace && !negative { 5 } else { 0 };
        let trimmed = digits.trim_end_matches('0');
        (power < max || power == max && trimmed == "1")
            && (!trace || trimmed.len() as i64 - power - 1 <= 3)
    }
}
impl Issue {
    fn validate(&self, bag: bool, star: bool, cells: usize) -> Result<()> {
        let reason = self.reason.as_deref().unwrap_or_default();
        let stage = self.stage.as_str();
        let code = self.code.as_str();
        if star || bag {
            valid(
                self.operator_ids.is_empty()
                    && self.candidate_operator_ids.is_empty()
                    && self.error_type.is_none()
                    && self.node.is_none()
                    && self.stack.is_empty()
                    && self.blocking_errors.is_empty()
                    && self.section_status.is_empty()
                    && self.ocr_samples.is_empty(),
            )?;
            valid(
                self.count == 1
                    || bag && code == "bag_count_suspect" && self.count as usize == cells,
            )?;
        }
        if star {
            valid(
                STAR.is_match(reason)
                    && match code {
                        "star_scan_incomplete" => matches!(
                            stage,
                            "star_navigation" | "star_main" | "star_sub" | "star_experience"
                        ),
                        "star_capacity_mismatch" => {
                            stage == "star_capacity"
                                && matches!(reason, "count_mismatch" | "capacity_unread")
                        }
                        "star_sync_failed" => {
                            stage == "star_sync"
                                && matches!(
                                    reason,
                                    "http_401" | "http_403" | "http_409" | "http_422" | "network"
                                )
                        }
                        _ => false,
                    },
            )?;
        } else if bag {
            valid(
                matches!(stage, "bag_tab1" | "bag_tab3_1" | "bag_tab3_2")
                    && match code {
                        "bag_item_missing" => {
                            stage == "bag_tab1"
                                && matches!(
                                    reason,
                                    "tianjifuchuan_missing"
                                        | "fuchuan_missing"
                                        | "both_missing"
                                        | "tianjifuchuan_absent"
                                        | "fuchuan_absent"
                                        | "both_absent"
                                        | "fuchuan_absent_tianjifuchuan_missing"
                                        | "fuchuan_missing_tianjifuchuan_absent"
                                )
                        }
                        "bag_scan_log" => matches!(reason, "completed" | "failed"),
                        "bag_count_suspect" => {
                            self.count as usize == cells
                                && (bag_reason(reason) || reason == "mixed")
                        }
                        _ => false,
                    },
            )?;
        } else {
            valid(matches!(
                code,
                "collector_exception"
                    | "account_lookup_failed"
                    | "annotations_failed"
                    | "catalog_unavailable"
                    | "navigation_failed"
                    | "screenshot_or_ocr_failed"
                    | "identity_unresolved"
                    | "data_review"
                    | "upload_network_failed"
                    | "upload_http_failed"
                    | "upload_rejected"
                    | "upload_response_unverified"
            ))?;
        }
        valid(
            text(stage, 64, &STAGE)
                && self.node.as_deref().is_none_or(node)
                && (star || self.reason.as_ref().is_none_or(|s| REASON.is_match(s))),
        )?;
        valid(
            (1..=10000).contains(&self.count)
                && self.operator_ids.len() <= 100
                && self.candidate_operator_ids.len() <= 5
                && unique(&self.candidate_operator_ids)
                && self
                    .operator_ids
                    .iter()
                    .chain(&self.candidate_operator_ids)
                    .all(|s| OPERATOR.is_match(s)),
        )?;
        valid(
            self.error_type
                .as_ref()
                .is_none_or(|v| text(v, 100, &SYMBOL))
                && self.stack.len() <= 32
                && self
                    .stack
                    .iter()
                    .all(|s| text(s, 200, &STACK) && !s.contains("..")),
        )?;
        valid(
            self.blocking_errors.len() <= 32
                && self
                    .blocking_errors
                    .iter()
                    .all(|v| text(&v.code, 64, &SYMBOL) && text(&v.field, 100, &SYMBOL))
                && self.section_status.len() <= 32
                && self
                    .section_status
                    .iter()
                    .all(|(k, v)| text(k, 64, &SYMBOL) && text(v, 32, &SYMBOL))
                && self.ocr_samples.len() <= 20
                && self.ocr_samples.iter().all(|v| ocr(v, 80)),
        )
    }
}
impl Manifest {
    pub(super) fn validate(&self) -> Result<()> {
        let bag = self.feature == "inventory_bag_scan";
        let star = self.feature == "star_backpack_scan";
        valid(
            self.schema_version == 1 && (bag || star || self.feature == "operator_info_collection"),
        )?;
        valid(self.star_summary.as_ref().is_none_or(|s| star && s.valid()))?;
        for id in [&self.event_id, &self.run_id] {
            valid(
                id.len() == 36
                    && uuid::Uuid::parse_str(id)
                        .is_ok_and(|u| u.to_string().eq_ignore_ascii_case(id)),
            )?;
        }
        let outcome = self.outcome.as_str();
        valid(matches!(
            outcome,
            "failed" | "upload_failed" | "data_review"
        ))?;
        let c = &self.client;
        valid(
            matches!(c.resource.as_str(), "base" | "zh_tw")
                && c.ui_script.as_deref().is_none_or(|s| {
                    matches!(s, "simplified" | "traditional" | "mixed" | "unknown")
                }),
        )?;
        valid(
            matches!(self.catalog.source.as_str(), "remote" | "cache" | "builtin")
                && [&c.resource_version, &c.maafw_version, &self.catalog.version]
                    .iter()
                    .all(|s| text(s, 100, &VERSION)),
        )?;
        let (w, h) = if let Some(p) = RESOLUTION.captures(&c.resolution) {
            (p[1].parse::<i32>().map_err(|_| invalid())?, p[2].parse::<i32>().map_err(|_| invalid())?)
        } else {
            valid(
                bag && self.images.is_empty()
                    && self.issues.iter().all(|v| v.code == "bag_scan_log")
                    && c.resolution == "unknown",
            )?;
            (0, 0)
        };
        valid(
            w <= 8192
                && h <= 8192
                && self.occurred_at.len() <= 40
                && self
                    .occurred_at
                    .as_bytes()
                    .get(10)
                    .is_some_and(|b| b.eq_ignore_ascii_case(&b'T'))
                && DateTime::parse_from_rfc3339(&self.occurred_at).is_ok(),
        )?;
        valid((1..=32).contains(&self.issues.len()))?;
        if bag || star {
            valid(
                self.catalog.source == "builtin"
                    && self
                        .issues
                        .iter()
                        .map(|v| &v.code)
                        .collect::<HashSet<_>>()
                        .len()
                        == self.issues.len(),
            )?;
            if bag {
                valid(
                    outcome == "data_review"
                        && self.issues.len() <= 2
                        && self.issues.iter().all(|v| v.stage == self.issues[0].stage),
                )?;
            } else {
                valid(
                    self.issues.len() <= 3
                        && outcome
                            == if self.issues.iter().all(|i| i.code == "star_sync_failed") {
                                "upload_failed"
                            } else {
                                "failed"
                            },
                )?;
            }
        }
        let suspect = bag && self.issues.iter().any(|v| v.code == "bag_count_suspect");
        let cells = self.bag_cells.as_deref().unwrap_or_default();
        valid(if suspect {
            (1..=64).contains(&cells.len())
        } else {
            self.bag_cells.is_none()
        })?;
        for i in &self.issues {
            i.validate(bag, star, cells.len())?;
        }
        valid(self.trace.len() <= 64)?;
        let mut last = 0;
        for s in &self.trace {
            let reco = s.kind == "reco";
            valid(
                (reco || s.kind == "action")
                    && node(&s.node)
                    && text(&s.stage, 64, &STAGE)
                    && (1..=10000).contains(&s.n)
                    && (last..=86400000).contains(&s.t)
                    && s.dt.is_none_or(|d| (0..=86400000).contains(&d)),
            )?;
            last = s.t;
            valid(
                s.algo.as_ref().is_none_or(|a| reco && text(a, 32, &ALGO))
                    && s.score.as_ref().is_none_or(|v| reco && v.valid(true))
                    && s.r#box.as_ref().is_none_or(|v| valid_box(v, w, h))
                    && s.text.as_ref().is_none_or(|v| {
                        reco && s
                            .algo
                            .as_ref()
                            .is_some_and(|a| a.eq_ignore_ascii_case("ocr"))
                            && ocr(v, 32)
                    }),
            )?;
        }
        valid(
            self.images.len()
                <= if star {
                    4
                } else if bag {
                    12
                } else {
                    3
                },
        )?;
        for (index, i) in self.images.iter().enumerate() {
            valid(i.index as usize == index && valid_box(&i.roi, w, h))?;
            valid(if bag || star {
                i.operator_id.is_none() && i.role == if bag { "bag_page" } else { "star_page" }
            } else {
                matches!(
                    i.role.as_str(),
                    "disc_cells" | "main_panel" | "last_frame" | "name_area"
                )
            })?;
            valid(
                i.operator_id.as_ref().is_none_or(|s| OPERATOR.is_match(s))
                    && (i.role == "last_frame" || i.trace_index.is_none() && i.node_roi.is_none())
                    && i.trace_index
                        .is_none_or(|v| (v as usize) < self.trace.len())
                    && i.node_roi.as_ref().is_none_or(|v| valid_box(v, w, h)),
            )?;
        }
        for c in cells {
            valid(
                matches!(c.entity_type.as_str(), "item" | "agent")
                    && STAR.is_match(&c.entity_id)
                    && c.chosen.is_none_or(count)
                    && !c.reasons.is_empty()
                    && unique(&c.reasons)
                    && c.reasons.iter().all(|s| bag_reason(s))
                    && (1..=8).contains(&c.readings.len()),
            )?;
            for r in &c.readings {
                valid(
                    (r.image_index as usize) < self.images.len()
                        && valid_box(&r.count_box, w, h)
                        && r.count.is_none_or(count)
                        && r.threshold.is_none_or(|v| (0..=255).contains(&v))
                        && RAW.is_match(&r.raw)
                        && r.score.valid(false)
                        && matches!(r.source.as_str(), "primary" | "fallback"),
                )?;
            }
        }
        Ok(())
    }
}
