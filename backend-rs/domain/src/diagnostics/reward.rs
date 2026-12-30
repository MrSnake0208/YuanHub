use super::*;
use std::collections::HashSet;

pub const REWARD: &str = "reward_screenshot";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Packet {
    schema_version: i32,
    event_id: String,
    feature: String,
    occurred_at: String,
    reward: Reward,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reward {
    version: String,
    source: String,
    original: [i32; 2],
    crop: [i32; 4],
    size: [i32; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    failure: Option<String>,
    cells: Vec<RewardCell>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RewardCell {
    row: i32,
    col: i32,
    r#box: [i32; 4],
    code: String,
    score: Score,
    #[serde(skip_serializing_if = "Option::is_none")]
    entity_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    count: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    final_count: Option<i32>,
}

impl Manifest {
    pub fn reward(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MANIFEST_LIMIT {
            return Err(reject(413, "manifest exceeds 64 KiB"));
        }
        let bad = || reject(400, "Invalid screenshot manifest");
        let tree = serde_json::from_slice::<Unique>(bytes)
            .map_err(|_| bad())?
            .0;
        let data = &tree["reward"];
        if !tree.is_object()
            || !data.is_object()
            || !data["cells"]
                .as_array()
                .is_some_and(|a| a.iter().all(Value::is_object))
        {
            return Err(bad());
        }
        let p: Packet = serde_json::from_slice(bytes).map_err(|_| bad())?;
        let id = uuid::Uuid::parse_str(&p.event_id)
            .map_err(|_| invalid())?
            .to_string();
        if p.schema_version != 1
            || p.feature != REWARD
            || !id.eq_ignore_ascii_case(&p.event_id)
            || p.occurred_at.len() > 40
            || DateTime::parse_from_rfc3339(&p.occurred_at).is_err()
        {
            return Err(invalid());
        }
        let r = p.reward;
        let issues = r.issues()?;
        let [w, h] = r.size;
        Ok(Self {
            schema_version: 1,
            event_id: id.clone(),
            run_id: id,
            feature: p.feature,
            client: Client {
                resource_version: r.version.clone(),
                maafw_version: "web".into(),
                resource: "base".into(),
                resolution: format!("{w}x{h}"),
                ui_script: None,
            },
            catalog: Catalog {
                version: r.version.clone(),
                source: "builtin".into(),
            },
            occurred_at: p.occurred_at,
            outcome: if r.failure.is_some() {
                "failed"
            } else {
                "data_review"
            }
            .into(),
            issues,
            images: vec![Image {
                index: 0,
                role: REWARD.into(),
                roi: vec![0, 0, w, h],
                operator_id: None,
                trace_index: None,
                node_roi: None,
            }],
            trace: vec![],
            bag_cells: None,
            star_summary: None,
            reward: Some(r),
        })
    }
}

fn issue(code: &str, subject: &str) -> Issue {
    Issue {
        code: code.into(),
        stage: subject.into(),
        count: 1,
        operator_ids: vec![],
        error_type: None,
        stack: vec![],
        blocking_errors: vec![],
        section_status: IndexMap::new(),
        ocr_samples: vec![],
        reason: None,
        candidate_operator_ids: vec![],
        node: None,
    }
}

impl Reward {
    fn issues(&self) -> Result<Vec<Issue>> {
        use super::validation::{valid, valid_box};
        let [ow, oh] = self.original;
        let [left, top, cw, ch] = self.crop;
        let [w, h] = self.size;
        let max_original = if self.failure.is_some() { 65535 } else { 4096 };
        valid(
            !self.version.is_empty()
                && self.version.len() <= 40
                && self
                    .version
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                && (1..=max_original).contains(&ow)
                && (1..=max_original).contains(&oh)
                && valid_box(&self.crop, ow, oh)
                && top == 0
                && ch == oh
                && (1..=cw.min(4096)).contains(&w)
                && (1..=ch.min(4096)).contains(&h)
                && w * h <= 4_194_304
                && (w * ch - h * cw).abs() <= cw + ch,
        )?;
        if let Some(failure) = self.failure.as_deref() {
            valid(
                matches!(failure, "no-reward" | "too-small" | "decode-failed")
                    && self.source == "unknown"
                    && self.cells.is_empty()
                    && left == 0
                    && cw == ow,
            )?;
            return Ok(vec![issue("reward_unrecognized", "screen")]);
        }
        valid(
            matches!(self.source.as_str(), "dispatch" | "intel")
                && (1..=64).contains(&self.cells.len()),
        )?;
        let mut seen = HashSet::new();
        self.cells
            .iter()
            .map(|c| {
                valid(
                    (0..64).contains(&c.row)
                        && (0..if self.source == "intel" { 4 } else { 5 }).contains(&c.col)
                        && seen.insert((c.row, c.col))
                        && valid_box(&c.r#box, w, h)
                        && c.score.valid(false)
                        && c.count.is_none_or(|n| n > 0)
                        && c.final_count.is_none_or(|n| n > 0 || n == 0 && c.code == "reward_count_changed"),
                )?;
                if matches!(c.code.as_str(), "reward_unknown_heart" | "reward_unknown_item") {
                    valid(c.entity_id.is_none() && c.name.is_none() && c.final_count.is_none())?;
                    let subject = if c.code == "reward_unknown_heart" { "heart" } else { "item" };
                    return Ok(issue(&c.code, subject));
                }
                let id = c.entity_id.as_deref().ok_or_else(invalid)?;
                valid(
                    !id.is_empty()
                        && id.len() <= 64
                        && id.bytes().all(|v| v.is_ascii_alphanumeric() || v == b'_')
                        && c.name.as_deref().is_some_and(|s| validation::ocr(s, 40))
                        && match c.code.as_str() {
                            "reward_count_blank" => c.count.is_none(),
                            "reward_count_changed" => {
                                c.count.is_some()
                                    && c.final_count.is_some()
                                    && c.count != c.final_count
                            }
                            _ => false,
                        },
                )?;
                Ok(issue(&c.code, id))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reward_only_accepts_bounded_consistent_problems() {
        let mut v = json!({"schema_version":1,"event_id":"00000000-0000-0000-0000-000000000001",
            "feature":REWARD,"occurred_at":"2026-01-01T00:00:00Z",
            "reward":{"version":"v1","source":"intel","original":[200,200],"crop":[40,0,100,200],"size":[50,100],
            "cells":[{"code":"reward_count_changed","row":0,"col":0,"box":[0,0,50,50],"score":0.9,
            "entity_id":"char_a","name":"甲","count":2,"final_count":1}]}});
        let parse = |v: &Value| Manifest::reward(v.to_string().as_bytes());
        let m = parse(&v).unwrap();
        assert_eq!(m.issues[0].stage, "char_a");
        assert!(Manifest::parse(&m.bytes().unwrap()).is_err());
        v["reward"]["cells"][0]["final_count"] = json!(0);
        assert!(parse(&v).is_ok());
        let mut blank = v.clone();
        blank["reward"]["cells"][0]["code"] = json!("reward_count_blank");
        blank["reward"]["cells"][0].as_object_mut().unwrap().remove("count");
        assert!(parse(&blank).is_err());
        for (key, value) in [
            ("score", json!(1.1)),
            ("box", json!([1, 0, 50, 50])),
            ("final_count", json!(2)),
            ("final_count", json!(-1)),
            ("code", json!("reward_count_blank")),
            ("filename", json!("x")),
        ] {
            let mut bad = v.clone();
            bad["reward"]["cells"][0][key] = value;
            assert!(parse(&bad).is_err());
        }
        v["reward"]["cells"][0] = json!({"code":"reward_unknown_item","row":0,"col":0,
            "box":[0,0,50,50],"score":0.72,"count":40});
        assert_eq!(parse(&v).unwrap().issues[0].stage, "item");
        v["reward"] = json!({"version":"v1","source":"unknown","original":[100,200],"crop":[0,0,100,200],
            "size":[100,200],"failure":"no-reward","cells":[]});
        assert_eq!(parse(&v).unwrap().issues[0].stage, "screen");
    }
}
