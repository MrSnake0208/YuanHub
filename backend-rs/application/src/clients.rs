use async_trait::async_trait;
use chrono::{DateTime, Days, Utc};
use chrono_tz::Asia::Shanghai;
use indexmap::IndexMap;
use serde::Serialize;
use std::{collections::HashMap, sync::{Arc, Mutex}};

pub const MAX_VERSIONS: usize = 200;

#[async_trait]
pub trait VersionStore: Send + Sync {
    async fn entries(&self, date: &str) -> Vec<(String, String)>;
    /// False only when the increment failed. TTL failure must not replay it.
    async fn increment(&self, date: &str, version: &str, count: i64) -> bool;
}

#[derive(Serialize)]
pub struct ClientVersionDay {
    pub date: String,
    pub versions: IndexMap<String, i64>,
}

pub struct ClientStatistics {
    store: Arc<dyn VersionStore>,
    buffer: Mutex<HashMap<String, i64>>,
}

fn valid(version: &str) -> bool {
    if version.len() > 40 {
        return false;
    }
    let numeric = match version.split_once('-') {
        Some((_, suffix)) if suffix.is_empty()
            || !suffix.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.') => return false,
        Some((base, _)) => base,
        None => version,
    };
    let mut parts = numeric.split('.');
    (0..3).all(|_| parts.next().is_some_and(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit())))
        && parts.next().is_none()
}

fn dates(now: DateTime<Utc>) -> impl Iterator<Item = String> {
    let today = now.with_timezone(&Shanghai).date_naive();
    (0..7).rev().map(move |n| (today - Days::new(n)).format("%Y%m%d").to_string())
}

impl ClientStatistics {
    pub fn new(store: Arc<dyn VersionStore>) -> Self {
        Self { store, buffer: Mutex::default() }
    }

    pub fn record(&self, raw: &str) {
        let version = raw.trim();
        if !valid(version) {
            return;
        }
        let mut buffer = self.buffer.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if buffer.len() < MAX_VERSIONS || buffer.contains_key(version) {
            *buffer.entry(version.to_owned()).or_default() += 1;
        }
    }

    pub async fn recent(&self, now: DateTime<Utc>) -> Vec<ClientVersionDay> {
        let mut days = Vec::with_capacity(7);
        for date in dates(now) {
            let versions = self.store.entries(&date).await.into_iter()
                .filter_map(|(v, n)| n.parse::<i64>().ok().map(|count| (v, count)))
                .collect();
            days.push(ClientVersionDay { date, versions });
        }
        days
    }

    pub async fn flush(&self, now: DateTime<Utc>) {
        let pending = {
            let mut buffer = self.buffer.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            buffer.retain(|_, count| *count > 0);
            buffer.iter_mut().map(|(v, n)| (v.clone(), std::mem::take(n))).collect::<Vec<_>>()
        };
        let date = now.with_timezone(&Shanghai).format("%Y%m%d").to_string();
        for (version, count) in pending {
            if !self.store.increment(&date, &version, count).await {
                *self.buffer.lock().unwrap_or_else(std::sync::PoisonError::into_inner).entry(version).or_default() += count;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_header_uses_the_existing_ascii_grammar() {
        for version in ["1.2.3", "01.2.3-beta.4", "0.0.1-.", &format!("1.2.3-{}", "a".repeat(34))] {
            assert!(valid(version));
        }
        for version in ["v1.2.3", "1.2.3-", "1.2.3-a-b", "1..3", "1.2.3.", "1.2.3+1",
                        &format!("1.2.3-{}", "a".repeat(35))] {
            assert!(!valid(version));
        }
    }

    #[test]
    fn statistics_cross_midnight_in_shanghai() {
        let now = "2025-12-31T16:00:00Z".parse().unwrap();
        assert_eq!(dates(now).collect::<Vec<_>>(),
                   ["20251226", "20251227", "20251228", "20251229", "20251230", "20251231", "20260101"]);
    }
}
