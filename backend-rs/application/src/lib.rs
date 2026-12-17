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
