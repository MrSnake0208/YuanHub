use crate::consent::{Error, Result};
use chrono::{DateTime, Utc};
use indexmap::IndexMap;
use regex::Regex;
use serde::{Deserialize, Deserializer, Serialize, de::{MapAccess, Visitor, value::MapAccessDeserializer}};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, sync::LazyLock};

pub type Time = DateTime<Utc>;
pub type Purposes = IndexMap<String, i64>;

#[derive(Serialize, PartialEq, Debug)]
pub struct Version {
    pub kind: String,
    pub id: String,
    pub generation: i64,
    pub published_at: Time,
    pub effective_at: Time,
    pub summary: String,
    pub sha256: String,
    pub purposes: Purposes,
    pub withdrawn_at: Option<Time>,
}

#[derive(Serialize, Debug)]
pub struct Document {
    pub version: Version,
    pub text: String,
}

#[derive(Serialize, PartialEq, Debug)]
pub struct Index<'a> {
    pub enabled: bool,
    pub site: &'a str,
    pub contact: &'a str,
    pub terms: &'a Version,
    pub privacy: &'a Version,
    pub upcoming: Option<&'a Version>,
    pub history: Vec<&'a Version>,
    pub required_at: Time,
    pub enforcement_active: bool,
}

#[derive(Default)]
pub struct Catalog {
    pub site: String,
    contact: String,
    required_at: Time,
    versions: Vec<Document>,
}

// Typed objects reject duplicate keys at every level. Absent and explicit null differ.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Package {
    approved: bool,
    site: String,
    contact: String,
    required_at: String,
    documents: Vec<Object<Entry>>,
}

// Derived structs also accept positional arrays. Jackson's sealed package requires objects.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct Fields<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for Fields<T> {
            type Value = Object<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("object") }
            fn visit_map<M: MapAccess<'de>>(self, map: M) -> std::result::Result<Self::Value, M::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }
        d.deserialize_map(Fields(std::marker::PhantomData))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    kind: String,
    id: String,
    generation: i64,
    published_at: String,
    effective_at: String,
    summary: String,
    sha256: String,
    text: String,
    #[serde(default, deserialize_with = "present")]
    purposes: Option<Object<Scope>>,
    #[serde(default, deserialize_with = "present")]
    withdrawn_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Scope {
    sharing: i64,
    tools: i64,
    feedback_device: i64,
}

fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

fn valid(s: &str, max: usize) -> bool {
    static DRAFT: LazyLock<Regex> = LazyLock::new(|| crate::fixed_pattern(
        r"(?i)【待|尚未生效|审阅稿|待填|待确认|待补充|待定稿|草稿|占位符|\{\{|\b(?:TODO|TBD|FIXME|DRAFT)\b"
    ));
    !s.trim().is_empty() && s.encode_utf16().count() <= max && !s.contains('\0') && !DRAFT.is_match(s)
}

fn key(s: &str) -> bool {
    valid(s, 64) && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
}

fn time(s: &str) -> Result<Time> {
    static ISO: LazyLock<Regex> = LazyLock::new(|| crate::fixed_pattern(
        r"^\d{4}-\d\d-\d\d[Tt]\d\d:\d\d:\d\d(?:\.\d{0,9})?(?:[Zz]|[+-]\d\d:\d\d)$"
    ));
    if !valid(s, 40) || !ISO.is_match(s) { return Err(Error::Unavailable); }
    s.parse().map_err(|_| Error::Unavailable)
}

impl Catalog {
    pub fn parse(bytes: &[u8], now: Time) -> Result<Self> {
        static CONTACT: LazyLock<Regex> = LazyLock::new(|| crate::fixed_pattern(
            r"^(?:qq-group:[1-9][0-9]{4,10}|[a-zA-Z0-9._+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,})$"
        ));
        let Object(package): Object<Package> = serde_json::from_slice(bytes).map_err(|_| Error::Unavailable)?;
        let required_at = time(&package.required_at)?;
        if !package.approved || !key(&package.site) || !valid(&package.contact, 254)
            || !CONTACT.is_match(&package.contact) || !(2..=256).contains(&package.documents.len())
        { return Err(Error::Unavailable); }
        let mut versions = Vec::new();
        let mut seen = HashSet::new();
        let revision = |n: i64| (1..=9_007_199_254_740_991).contains(&n);
        for Object(entry) in package.documents {
            let published_at = time(&entry.published_at)?;
            let effective_at = time(&entry.effective_at)?;
            let withdrawn_at = entry.withdrawn_at.as_deref().map(time).transpose()?;
            let purposes = match (entry.kind.as_str(), entry.purposes) {
                ("S", None) => Purposes::new(),
                ("P", Some(Object(p))) => Purposes::from([
                    ("sharing".into(), p.sharing), ("tools".into(), p.tools),
                    ("feedbackDevice".into(), p.feedback_device),
                ]),
                _ => return Err(Error::Unavailable),
            };
            if !key(&entry.id) || !seen.insert((entry.kind.clone(), entry.id.to_ascii_lowercase()))
                || !valid(&entry.summary, 600) || !valid(&entry.text, 120_000)
                || entry.sha256 != hex::encode(Sha256::digest(entry.text.as_bytes()))
                || !revision(entry.generation) || !purposes.values().copied().all(revision)
                || published_at > effective_at || published_at > now
                || withdrawn_at.is_some_and(|v| v < published_at || v >= effective_at || v > now)
            { return Err(Error::Unavailable); }
            versions.push(Document {
                version: Version {
                    kind: entry.kind, id: entry.id, generation: entry.generation, published_at,
                    effective_at, summary: entry.summary, sha256: entry.sha256, purposes, withdrawn_at,
                },
                text: entry.text,
            });
        }
        versions.sort_by_key(|d| d.version.effective_at);
        for kind in ["S", "P"] {
            let series: Vec<_> = versions.iter().map(|d| &d.version)
                .filter(|v| v.kind == kind && v.withdrawn_at.is_none()).collect();
            if series.first().is_none_or(|v| v.effective_at > required_at) { return Err(Error::Unavailable); }
            for pair in series.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if a.effective_at >= b.effective_at || a.generation > b.generation
                    || a.purposes.iter().any(|(k, n)| b.purposes[k] < *n)
                    || (a.generation != b.generation && if kind == "S" {
                        b.published_at >= b.effective_at
                    } else { a.purposes == b.purposes })
                { return Err(Error::Unavailable); }
            }
        }
        let catalog = Self { site: package.site, contact: package.contact, required_at, versions };
        catalog.index(now)?;
        Ok(catalog)
    }

    pub fn enabled(&self) -> bool { !self.versions.is_empty() }

    pub fn index(&self, now: Time) -> Result<Index<'_>> {
        let history: Vec<_> = self.versions.iter().rev().map(|d| &d.version)
            .filter(|v| v.published_at <= now).collect();
        let live = history.iter().copied().filter(|v| v.withdrawn_at.is_none_or(|at| at > now));
        let current = |kind: &str| live.clone().find(|v| v.kind == kind && v.effective_at <= now)
            .ok_or(Error::Unavailable);
        let terms = current("S")?;
        let privacy = current("P")?;
        let upcoming = live.rev().find(|v| v.kind == "S" && v.generation > terms.generation && v.effective_at > now);
        Ok(Index {
            enabled: true, site: &self.site, contact: &self.contact, terms, privacy, upcoming, history,
            required_at: self.required_at, enforcement_active: now >= self.required_at,
        })
    }

    pub fn document(&self, kind: &str, id: Option<&str>, now: Time) -> Result<&Document> {
        if !self.enabled() || !matches!(kind, "S" | "P") { return Err(Error::NotFound); }
        let id = match id {
            Some(id) => id,
            None if kind == "S" => &self.index(now)?.terms.id,
            None => &self.index(now)?.privacy.id,
        };
        self.versions.iter().find(|d| d.version.kind == kind && d.version.id == id
            && d.version.published_at <= now).ok_or(Error::NotFound)
    }
}
