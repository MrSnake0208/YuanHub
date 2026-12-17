//! Shared policy. No HTTP, database or process environment access.
pub mod admin;
pub mod auth;
pub mod beta;
pub mod consent;
pub mod documents;
pub mod features;
pub mod notification;

pub mod account;
pub mod changelog;
pub mod preferences;

pub mod help;
pub mod media;

pub mod diagnostics;
pub mod report;
mod strict;
mod jackson;
pub mod catalogs;

pub mod stronghold;
pub mod battle;
pub mod yearreview;
pub mod demo;

pub mod inventory;
pub mod operator;
pub mod star;
pub mod recruitment;

pub mod openapi;
