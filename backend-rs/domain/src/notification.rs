use chrono::{DateTime, Duration, Utc};

pub type Time = DateTime<Utc>;
pub const RETENTION: Duration = Duration::days(180);
pub const MANAGE: [&str; 4] = [
    "FEEDBACK_ASSIGNED", "FEEDBACK_MESSAGE_FROM_REPORTER", "FEEDBACK_DEV_HANDOFF", "FEEDBACK_DEV_RETURN",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side { Manage, Personal }

#[derive(Debug, PartialEq)]
pub enum Error { InvalidSide, Missing, Forbidden, Storage }
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub struct Query {
    pub offset: u64,
    pub size: i64,
    pub unread: bool,
    pub side: Option<Side>,
}

impl Query {
    pub fn new(page: i32, size: i32, unread: bool, side: Option<&str>) -> Result<Self> {
        let side = match side {
            None => None,
            Some("manage") => Some(Side::Manage),
            Some("personal") => Some(Side::Personal),
            _ => return Err(Error::InvalidSide),
        };
        let size = size.clamp(1, 100);
        let offset = page.wrapping_sub(1).max(0) as u64 * size as u64;
        Ok(Self { offset, size: size.into(), unread, side })
    }
}

pub struct Event {
    pub kind: String,
    pub actor_user_id: Option<String>,
    pub summary: String,
    pub created_at: Time,
}

pub struct Notification {
    pub id: String,
    pub user_id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub ref_type: String,
    pub ref_id: String,
    pub message_index: Option<i32>,
    pub read_at: Option<Time>,
    pub created_at: Time,
    pub event_count: i32,
    pub events: Vec<Event>,
}

impl Notification {
    pub fn side(&self) -> Side {
        if MANAGE.contains(&self.kind.as_str()) { Side::Manage } else { Side::Personal }
    }

    pub fn retain_recent(&mut self, cutoff: Time) {
        let before = self.events.len();
        self.events.retain(|event| event.created_at > cutoff);
        if self.events.len() != before { self.event_count = self.events.len() as i32; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_is_one_based_and_side_is_exact() {
        let q = Query::new(0, -1, false, None).unwrap();
        assert_eq!((q.size, q.offset), (1, 0));
        let q = Query::new(i32::MAX, 200, true, Some("manage")).unwrap();
        assert_eq!((q.size, q.offset), (100, 214748364600));
        assert_eq!(q.side, Some(Side::Manage));
        assert_eq!(Query::new(1, 1, false, Some("")).unwrap_err(), Error::InvalidSide);
    }
}
