//! System use cases and adapter contracts.
pub use yuanhub_domain::features;
pub mod clients;
pub mod system;
pub mod auth;
pub mod consent;
pub mod user;
pub use yuanhub_domain::documents;
pub mod admin;
pub mod beta;
pub mod notification;

pub mod account;
pub mod sharing;
pub mod preferences;
pub mod changelog;
pub mod post;

pub mod help;
pub mod media;

pub mod report;
pub mod integration;
pub mod openapi;
pub mod diagnostics;
pub mod catalogs;

pub mod stronghold;
pub mod battle;
pub mod yearreview;
pub mod demo;

pub mod inventory;
pub mod operator;
pub mod star;
pub mod recruitment;

#[cfg(feature = "parity-clock")]
pub fn parity_time() -> Result<Option<chrono::DateTime<chrono::Utc>>, &'static str> {
    if std::env::var("PARITY_SUITE").as_deref() != Ok("matrix") {
        return Ok(None);
    }
    std::fs::read_to_string("instant").map_err(|_| "missing isolated clock")?
        .parse().map(Some).map_err(|_| "invalid isolated clock")
}
