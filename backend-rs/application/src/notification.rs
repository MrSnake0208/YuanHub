pub use yuanhub_domain::notification::*;
use async_trait::async_trait;
use serde::Serialize;
use std::{collections::HashMap, sync::Arc};

mod events;
pub use events::{Created, Events, Subscription};

/// Keys are ticket IDs. Access, retention, category and name projection belong to report.
/// A ticket on one side never grants access to the other side.
#[derive(Default)]
pub struct Cards {
    pub manage: HashMap<String, FeedbackCard>,
    pub personal: HashMap<String, FeedbackCard>,
}

pub struct FeedbackCard {
    pub summary: Option<String>,
    pub product: String,
    pub category_label: Option<String>,
    pub reporter_name: Option<String>,
    pub status: String,
    pub actors: HashMap<String, String>,
}

#[async_trait]
pub trait FeedbackCards: Send + Sync {
    async fn visible(&self, user: &str) -> Result<Cards>;
}

#[derive(Serialize)]
pub struct Item {
    id: String,
    kind: String,
    title: String,
    body: String,
    ref_type: String,
    ref_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    read_at: Option<Time>,
    created_at: Time,
    side: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    can_view_ticket: Option<bool>,
    event_count: i32,
    events: Vec<Activity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    feedback_summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    product: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    category_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reporter_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    feedback_status: Option<String>,
}

#[derive(Serialize)]
struct Activity {
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    actor: Option<String>,
    summary: String,
    created_at: Time,
}

impl Cards {
    pub fn project(&self, user: &str, mut row: Notification, cutoff: Time) -> Result<Item> {
        if row.created_at <= cutoff { return Err(Error::Missing); }
        if row.user_id != user { return Err(Error::Forbidden); }
        let manage = row.side() == Side::Manage;
        let card = if row.ref_type == "FEEDBACK" {
            if row.ref_id.starts_with("rpt_diag_") { return Err(Error::Missing); }
            let visible = if manage { &self.manage } else { &self.personal };
            Some(visible.get(&row.ref_id).ok_or(Error::Missing)?)
        } else {
            if row.kind.starts_with("FEEDBACK_") { return Err(Error::Missing); }
            None
        };
        row.retain_recent(cutoff);
        let events = match card {
            None => Vec::new(),
            Some(c) => row.events.into_iter().rev().map(|e| Activity {
                kind: e.kind, actor: e.actor_user_id.and_then(|id| c.actors.get(&id).cloned()),
                summary: e.summary, created_at: e.created_at,
            }).collect(),
        };
        Ok(Item {
            id: row.id, kind: row.kind, title: row.title, body: row.body, ref_type: row.ref_type, ref_id: row.ref_id,
            read_at: row.read_at, created_at: row.created_at, side: if manage { "manage" } else { "personal" },
            can_view_ticket: card.map(|_| true), event_count: row.event_count, events,
            feedback_summary: card.and_then(|c| c.summary.clone()), product: card.map(|c| c.product.clone()),
            category_label: card.and_then(|c| c.category_label.clone()),
            reporter_name: card.filter(|_| manage).and_then(|c| c.reporter_name.clone()),
            feedback_status: card.map(|c| c.status.clone()),
        })
    }
}

#[derive(Serialize)]
pub struct Counts { pub manage: u64, pub personal: u64 }

#[derive(Serialize)]
pub struct Page {
    pub notifications: Vec<Item>,
    pub total: u64,
    pub unread_count: u64,
    pub unread_by_side: Counts,
    pub all_total: u64,
}

#[async_trait]
pub trait Store: Send + Sync {
    async fn list(&self, user: &str, cards: &Cards, query: Query) -> Result<Page>;
    async fn unread(&self, user: &str, cards: &Cards) -> Result<u64>;
    async fn read(&self, user: &str, cards: &Cards, id: &str) -> Result<Item>;
    async fn read_all(&self, user: &str, cards: &Cards) -> Result<i32>;
}

pub struct Service {
    pub store: Arc<dyn Store>,
    pub feedback: Arc<dyn FeedbackCards>,
    pub events: Arc<Events>,
}

impl Service {
    pub async fn list(&self, user: &str, query: Query) -> Result<Page> {
        self.store.list(user, &self.feedback.visible(user).await?, query).await
    }

    pub async fn unread(&self, user: &str) -> Result<u64> {
        self.store.unread(user, &self.feedback.visible(user).await?).await
    }

    pub async fn read(&self, user: &str, id: &str) -> Result<Item> {
        self.store.read(user, &self.feedback.visible(user).await?, id).await
    }

    pub async fn read_all(&self, user: &str) -> Result<i32> {
        self.store.read_all(user, &self.feedback.visible(user).await?).await
    }
}
