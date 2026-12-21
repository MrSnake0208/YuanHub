use crate::documents::{Catalog, Index, Purposes, Time, Version};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::collections::BTreeMap;
use subtle::ConstantTimeEq;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Unavailable, Changed, Conflict, Missing, NotFound, Login, Restricted, Purpose, Delivery,
    Business(i32, String), Rate(u64), Storage,
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Serialize, Deserialize)]
pub struct Proof {
    pub terms: String,
    pub privacy: String,
    pub challenge: String,
}

#[derive(Serialize, Deserialize)]
pub struct Receipt {
    pub terms: String,
    pub privacy: String,
    pub receipt: String,
}

#[derive(Deserialize)]
pub struct Decision {
    pub action: String,
    pub request_id: String,
    pub notice: Option<Receipt>,
    pub adult: Option<bool>,
    pub accept_terms: Option<bool>,
}

#[derive(Deserialize)]
pub struct Confirmation {
    pub flow: String,
    pub generation: i64,
    pub notice: Receipt,
    pub adult: bool,
    pub accept_terms: Option<bool>,
    pub request_id: String,
}

#[derive(Default, Serialize)]
pub struct Status {
    pub enabled: bool,
    pub restricted: bool,
    pub adult: bool,
    pub accepted: bool,
    pub accepted_version: Option<String>,
    pub notice_version: Option<String>,
    pub upcoming_accepted: bool,
    pub review: Vec<String>,
    pub revision: i64,
    pub version: Option<String>,
    pub changed_at: Option<Time>,
    pub continuing: bool,
    pub needs_age: bool,
}

#[derive(Default)]
pub struct Choice {
    pub id: String,
    pub revision: i64,
    pub adult: bool,
    pub generation: Option<i64>,
    pub accepted: Option<String>,
    pub notified: Option<String>,
    pub purposes: Purposes,
    pub upcoming: Option<String>,
    pub upcoming_generation: Option<i64>,
    pub paused: bool,
    pub changed_at: Option<Time>,
    pub existing_account: bool,
    pub age_corrected: bool,
}

pub struct Event<'a> {
    pub id: String,
    pub action: &'a str,
    pub terms: Option<&'a Version>,
    pub privacy: Option<&'a Version>,
    pub declared_adult: Option<bool>,
    pub request_digest: String,
}

pub struct Policy {
    pub catalog: Catalog,
    key: Hmac<Sha256>,
}

pub fn action_key(id: &str) -> bool {
    (16..=80).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn jackson_bytes(value: &impl Serialize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let format = crate::jackson::Jackson { byte_generator: true };
    value.serialize(&mut serde_json::Serializer::with_formatter(&mut bytes, format))
        .map_err(|_| Error::Unavailable)?;
    Ok(bytes)
}

impl Policy {
    pub fn new(catalog: Catalog, secret: &str) -> Result<Self> {
        if secret.trim().is_empty() { return Err(Error::Unavailable); }
        let key = Hmac::new_from_slice(secret.as_bytes()).map_err(|_| Error::Unavailable)?;
        Ok(Self { catalog, key })
    }

    // ConsentService signs a nested array with a standalone ObjectMapper (no MVC naming strategy).
    pub fn sign(&self, fields: impl Serialize) -> Result<String> {
        let mut mac = self.key.clone();
        let bytes = jackson_bytes(&("yuanhub-choice-v1", &self.catalog.site, fields))?;
        mac.update(&bytes);
        Ok(URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
    }

    pub fn owner(&self, user: &str) -> String { format!("{}:{user}", self.catalog.site) }

    pub fn status(&self, value: &Choice, index: &Index<'_>) -> Result<Status> {
        let original = |kind: &str| index.history.iter().copied().rev()
            .find(|v| v.kind == kind && v.withdrawn_at.is_none()).ok_or(Error::Unavailable);
        let preaccepted = value.upcoming_generation == Some(index.terms.generation)
            && index.history.iter().any(|v| v.kind == "S" && Some(&v.id) == value.upcoming.as_ref()
                && v.withdrawn_at.is_none() && v.effective_at <= index.terms.effective_at);
        let accepted = value.generation == Some(index.terms.generation) || preaccepted;
        let continuing = value.existing_account && !value.paused && value.generation.is_none() && !preaccepted
            && original("S")?.generation == index.terms.generation;
        let needs_age = !value.adult && (!value.existing_account || value.age_corrected);
        let restricted = value.paused || (index.enforcement_active && ((!accepted && !continuing) || needs_age));
        let scopes = if value.existing_account && value.notified.is_none() {
            &original("P")?.purposes
        } else { &value.purposes };
        let sorted: BTreeMap<_, _> = index.privacy.purposes.iter().collect();
        let review = sorted.iter().filter_map(|(&k, &n)| (scopes.get(k) != Some(n)).then_some(k.clone())).collect();
        let version = self.sign(("state", &value.id, value.revision, index.terms.generation,
            sorted, index.upcoming.map(|v| &v.id)))?;
        Ok(Status {
            enabled: true, restricted, adult: value.adult, accepted,
            accepted_version: if preaccepted { value.upcoming.clone() } else { value.accepted.clone() },
            notice_version: value.notified.clone(),
            upcoming_accepted: index.upcoming.is_some_and(|v| Some(&v.id) == value.upcoming.as_ref()),
            review, revision: value.revision, version: Some(format!("\"{version}\"")),
            changed_at: value.changed_at, continuing, needs_age,
        })
    }

    fn proof(&self, stage: &str, actor: &str, terms: &Version, privacy: &Version, at: i64) -> Result<String> {
        let tag = self.sign((stage, actor, &terms.id, &terms.sha256, &terms.summary,
            &privacy.id, &privacy.sha256, &privacy.summary, at))?;
        Ok(format!("{at}.{tag}"))
    }

    pub fn notice(&self, actor: &str, upcoming: bool, now: Time) -> Result<Proof> {
        let index = self.catalog.index(now)?;
        let terms = if upcoming { index.upcoming.ok_or(Error::Changed)? } else { index.terms };
        Ok(Proof {
            terms: terms.id.clone(), privacy: index.privacy.id.clone(),
            challenge: self.proof("notice", actor, terms, index.privacy, now.timestamp())?,
        })
    }

    fn validate(&self, stage: &str, actor: &str, terms: &str, privacy: &str, value: &str, now: Time)
        -> Result<(&Version, &Version)>
    {
        let index = self.catalog.index(now)?;
        let find = |kind: &str, id: &str| index.history.iter().copied()
            .find(|v| v.kind == kind && v.id == id && v.withdrawn_at.is_none()).ok_or(Error::Changed);
        let (terms, privacy) = (find("S", terms)?, find("P", privacy)?);
        if (index.upcoming != Some(terms) && !current(terms, &index))
            || privacy.purposes != index.privacy.purposes || privacy.effective_at > index.privacy.effective_at
        { return Err(Error::Changed); }
        let at = value.split_once('.').and_then(|(at, _)| at.parse::<i64>().ok()).ok_or(Error::Missing)?;
        if !(now.timestamp() - 900..=now.timestamp()).contains(&at)
            || !bool::from(value.as_bytes().ct_eq(self.proof(stage, actor, terms, privacy, at)?.as_bytes()))
        { return Err(Error::Missing); }
        Ok((terms, privacy))
    }

    pub fn display(&self, actor: &str, proof: Proof, now: Time) -> Result<Receipt> {
        let (terms, privacy) = self.validate("notice", actor, &proof.terms, &proof.privacy, &proof.challenge, now)?;
        Ok(Receipt { terms: proof.terms, privacy: proof.privacy,
            receipt: self.proof("display", actor, terms, privacy, now.timestamp())? })
    }

    pub fn receipt(&self, actor: &str, input: &Receipt, now: Time) -> Result<(&Version, &Version)> {
        self.validate("display", actor, &input.terms, &input.privacy, &input.receipt, now)
    }

    pub fn registration(&self, command: &Confirmation, now: Time) -> Result<(String, &Version, &Version)> {
        if !command.adult || !action_key(&command.request_id) || !(0..=100).contains(&command.generation) {
            return Err(Error::Missing);
        }
        let id = self.sign(("flow", &command.flow))?;
        let (terms, privacy) = self.receipt(&id, &command.notice, now)?;
        if terms.effective_at > self.catalog.index(now)?.terms.effective_at { return Err(Error::Changed); }
        Ok((id, terms, privacy))
    }
}

pub fn current(terms: &Version, index: &Index<'_>) -> bool {
    terms.effective_at <= index.terms.effective_at && terms.generation == index.terms.generation
}

impl Decision {
    pub fn check(&self) -> Result<()> {
        if !action_key(&self.request_id)
            || (matches!(self.action.as_str(), "withdraw" | "underage" | "cancel_upcoming")
                && (self.adult.is_some() || self.accept_terms.is_some() || self.notice.is_some()))
            || (self.action == "accept_upcoming" && self.adult.is_some())
        { return Err(Error::Missing); }
        Ok(())
    }

    pub fn apply(&self, mut old: Choice, state: Status, index: &Index<'_>,
                 proof: Option<(&Version, &Version)>, now: Time) -> Result<Choice> {
        let eligible = !state.restricted && !state.needs_age && (state.accepted || state.continuing);
        match self.action.as_str() {
            "notice_displayed" | "confirm" => {
                let (terms, privacy) = proof.ok_or(Error::Missing)?;
                if self.action == "notice_displayed" {
                    if self.adult.is_some() || self.accept_terms.is_some() { return Err(Error::Missing); }
                    if !eligible || state.review.is_empty() { return Err(Error::Conflict); }
                }
                if !current(terms, index) { return Err(Error::Changed); }
                if self.action == "confirm" {
                    if (state.needs_age && self.adult != Some(true))
                        || (!state.accepted && !state.continuing && self.accept_terms != Some(true))
                        || self.adult == Some(false) || self.accept_terms == Some(false)
                    { return Err(Error::Missing); }
                    old.adult |= self.adult == Some(true);
                    old.paused = false;
                    old.age_corrected = false;
                    old.generation = (state.accepted || self.accept_terms == Some(true)).then_some(index.terms.generation);
                    old.accepted = if self.accept_terms == Some(true) { Some(terms.id.clone()) } else { state.accepted_version };
                    if !state.upcoming_accepted { old.clear_upcoming(); }
                }
                old.notified = Some(privacy.id.clone());
                old.purposes = privacy.purposes.clone();
            }
            "accept_upcoming" => {
                let terms = proof.ok_or(Error::Missing)?.0;
                if !eligible || Some(terms) != index.upcoming || self.accept_terms != Some(true) {
                    return Err(Error::Conflict);
                }
                old.upcoming = Some(terms.id.clone());
                old.upcoming_generation = Some(terms.generation);
            }
            "cancel_upcoming" => {
                if !state.upcoming_accepted { return Err(Error::Conflict); }
                old.clear_upcoming();
            }
            "withdraw" | "underage" => {
                if self.action == "underage" { old.adult = false; old.age_corrected = true; }
                old.generation = None;
                old.accepted = None;
                old.paused = true;
                old.clear_upcoming();
            }
            _ => return Err(Error::Missing),
        }
        old.revision = old.revision.checked_add(1).ok_or(Error::Unavailable)?;
        old.changed_at = Some(now);
        Ok(old)
    }
}

impl Choice {
    fn clear_upcoming(&mut self) {
        self.upcoming = None;
        self.upcoming_generation = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeDelta;
    use serde_json::{Value, json};
    use sha2::Digest;

    const TEST_KEY: &str = "test-only-choice-key";
    const DATE: &str = "2025-01-01T00:00:00Z";

    fn package() -> Value {
        let text = "条款 <正文>";
        let row = |kind, id, generation, effective| json!({
            "kind": kind, "id": id, "generation": generation, "published_at": DATE,
            "effective_at": effective, "text": text, "sha256": hex::encode(Sha256::digest(text)),
            "summary": "摘要"
        });
        let mut privacy = row("P", "privacy", 1, DATE);
        privacy["purposes"] = json!({"tools": 1, "feedbackDevice": 1, "sharing": 1});
        json!({
            "approved": true, "site": "example", "contact": (["office", "example.com"].join("@")),
            "required_at": DATE, "documents": [
                row("S", "first", 1, DATE), privacy,
                row("S", "next", 2, "2026-01-01T00:00:00Z"),
            ]
        })
    }

    #[test]
    fn contact_accepts_email_or_explicit_group_only() {
        let now = DATE.parse().unwrap();
        let mut input = package();
        let email = ["support", "example.com"].join("@");
        for contact in [email.as_str(), "qq-group:123456789"] {
            input["contact"] = json!(contact);
            let catalog = Catalog::parse(input.to_string().as_bytes(), now).unwrap();
            assert_eq!(catalog.index(now).unwrap().contact, contact);
        }
        for invalid in ["123456789", "qq-group:00000", "qq-group:1234", "qq-group:123456789012", "qq-group:12345<"] {
            input["contact"] = json!(invalid);
            assert!(Catalog::parse(input.to_string().as_bytes(), now).is_err());
        }
    }

    fn policy() -> (Policy, Time) {
        let now = DATE.parse().unwrap();
        let catalog = Catalog::parse(package().to_string().as_bytes(), now).unwrap();
        (Policy::new(catalog, TEST_KEY).unwrap(), now)
    }

    #[test]
    fn sealed_package_rejects_duplicates_drafts_nulls_and_wrong_digests() {
        let raw = package().to_string();
        for invalid in [
            raw.replace("\"approved\":true", "\"approved\":true,\"approved\":true"),
            raw.replace("\"tools\":1", "\"tools\":1,\"tools\":2"),
            raw.replace(r#"{"tools":1,"feedbackDevice":1,"sharing":1}"#, "[1,1,1]"),
            raw.replace("\"id\":\"first\"", "\"id\":\"NEXT\""),
            raw.replace("\"approved\":true", "\"approved\":false"),
            raw.replace("\"kind\":\"S\"", "\"kind\":\"S\",\"purposes\":null"),
            raw.replace("摘要", "待确认"),
            raw.replace("正文", "修改"),
            format!("{raw} null"),
        ] {
            assert!(Catalog::parse(invalid.as_bytes(), DATE.parse().unwrap()).is_err());
        }
    }

    #[test]
    fn signature_uses_nested_fields_sorted_purposes_and_quoted_version() {
        let (policy, now) = policy();
        let index = policy.catalog.index(now).unwrap();
        let legacy = Choice { id: policy.owner("u"), existing_account: true, ..Default::default() };
        let status = policy.status(&legacy, &index).unwrap();
        let mut mac = Hmac::<Sha256>::new_from_slice(TEST_KEY.as_bytes()).unwrap();
        mac.update(br#"["yuanhub-choice-v1","example",["state","example:u",0,1,{"feedbackDevice":1,"sharing":1,"tools":1},"next"]]"#);
        assert_eq!(status.version.unwrap(), format!("\"{}\"", URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())));
        assert!(status.continuing && !status.accepted && !status.adult && !status.restricted);
    }

    #[test]
    fn receipt_checks_actor_stage_and_inclusive_clock_window() {
        let (policy, now) = policy();
        let proof = policy.notice("a", false, now).unwrap();
        assert!(policy.validate("display", "a", &proof.terms, &proof.privacy, &proof.challenge, now).is_err());
        let receipt = policy.display("a", proof, now).unwrap();
        assert!(policy.receipt("b", &receipt, now).is_err());
        assert!(policy.receipt("a", &receipt, now - TimeDelta::seconds(1)).is_err());
        assert!(policy.receipt("a", &receipt, now + TimeDelta::seconds(900)).is_ok());
        assert!(policy.receipt("a", &receipt, now + TimeDelta::seconds(901)).is_err());
    }

    #[test]
    fn preacceptance_then_age_correction_clears_all_terms() {
        let (policy, now) = policy();
        let index = policy.catalog.index(now).unwrap();
        let old = Choice { id: policy.owner("u"), existing_account: true, ..Default::default() };
        let state = policy.status(&old, &index).unwrap();
        let command = Decision { action: "accept_upcoming".into(), request_id: "x".repeat(16),
            adult: None, accept_terms: Some(true), notice: None };
        let accepted = command.apply(old, state, &index, Some((index.upcoming.unwrap(), index.privacy)), now).unwrap();
        let later = "2026-01-01T00:00:00Z".parse().unwrap();
        let index = policy.catalog.index(later).unwrap();
        let status = policy.status(&accepted, &index).unwrap();
        assert!(status.accepted && !status.restricted);
        let withdraw = Decision { action: "underage".into(), accept_terms: None, ..command };
        let paused = withdraw.apply(accepted, status, &index, None, later).unwrap();
        let status = policy.status(&paused, &index).unwrap();
        assert!(status.restricted && status.needs_age && !status.accepted && !status.continuing);
        assert_eq!(status.revision, 2);
        assert!(serde_json::from_value::<Decision>(json!({
            "request_id": "x".repeat(16), "action": "confirm", "adult": "true"
        })).is_err());
    }
}
