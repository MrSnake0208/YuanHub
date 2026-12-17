use crate::{auth::user_id, evidence::date};
use chrono::SecondsFormat;
use mongodb::bson::{Bson, Document, deserialize_from_document, doc, serialize_to_document};
use serde::Serialize;
use yuanhub_application::beta::*;

const CAMPAIGN_TIMES: &[&str] = &["startsAt", "reservedUntil", "publicOpenedAt", "releasedAt",
    "snapshotAt", "snapshotLockedAt", "updatedAt"];
const ENTRY_TIMES: &[&str] = &["joinedAt", "createdAt", "grantedAt", "acceptedAt", "withdrawnAt"];

fn encode<T: Serialize>(value: &T, times: &[&str], class: &str) -> Result<Document> {
    let mut row = serialize_to_document(value).map_err(|_| Error::Temporary)?;
    let id = row.get_str("_id").map_err(|_| Error::Temporary)?;
    row.insert("_id", user_id(id));
    for &key in times {
        if let Some(Bson::String(s)) = row.get(key) {
            let t = s.parse::<Time>().map_err(|_| Error::Temporary)?;
            row.insert(key, date(t));
        }
    }
    row = row.into_iter().filter(|(_, v)| !matches!(v, Bson::Null)).collect();
    row.insert("_class", format!("com.lhs.share.hub.repository.entity.{class}"));
    Ok(row)
}

fn decode(row: &mut Document, times: &[&str]) -> Result<()> {
    if let Some(Bson::ObjectId(id)) = row.get("_id") { row.insert("_id", id.to_hex()); }
    for &key in times {
        match row.get(key) {
            None | Some(Bson::Null) => {}
            Some(Bson::DateTime(t)) => {
                let instant = Time::from_timestamp_millis(t.timestamp_millis()).ok_or(Error::Temporary)?;
                row.insert(key, instant.to_rfc3339_opts(SecondsFormat::AutoSi, true));
            }
            _ => return Err(Error::Temporary),
        }
    }
    Ok(())
}

pub fn campaign_row(c: &Campaign) -> Result<Document> { encode(c, CAMPAIGN_TIMES, "BetaCampaign") }
pub fn enrollment_row(e: &Enrollment) -> Result<Document> { encode(e, ENTRY_TIMES, "BetaEnrollment") }

pub fn campaign(mut row: Document) -> Result<Campaign> {
    decode(&mut row, CAMPAIGN_TIMES)?;
    let id = row.get_str("_id").map_err(|_| Error::Temporary)?;
    let mut defaults = Campaign::closed(id);
    if let Ok(t) = row.get_str("startsAt") {
        defaults.reserved_until = t.parse::<Time>().map_err(|_| Error::Temporary)?
            .checked_add_signed(RESERVED).ok_or(Error::Temporary)?;
    }
    if let Ok(initial) = row.get_i32("initialCapacity") {
        defaults.capacity = initial;
        defaults.reserved_initial = initial / 4;
    }
    defaults.reserved_remaining = row.get_i32("reservedInitial").unwrap_or(defaults.reserved_initial);
    let mut merged = serialize_to_document(&defaults).map_err(|_| Error::Temporary)?;
    merged.extend(row);
    let c: Campaign = deserialize_from_document(merged).map_err(|_| Error::Temporary)?;
    c.check()?;
    Ok(c)
}

pub fn enrollment(mut row: Document) -> Result<Enrollment> {
    decode(&mut row, ENTRY_TIMES)?;
    let joined = row.get_str("joinedAt").map_err(|_| Error::Temporary)?.to_owned();
    if !row.contains_key("createdAt") { row.insert("createdAt", &joined); }
    if !row.contains_key("acceptedAt") { row.insert("acceptedAt", &joined); }
    if !row.contains_key("status") { row.insert("status", "WAITING"); }
    deserialize_from_document(row).map_err(|_| Error::Temporary)
}

pub fn snapshot(c: &Campaign, reason: &str) -> Document {
    let mode = match c.access_mode { Mode::Closed => "CLOSED", Mode::Beta => "BETA", Mode::Open => "OPEN" };
    doc! { "beta": {
        "access_mode": mode, "capacity": c.capacity.to_string(), "admissions_paused": c.admissions_paused.to_string(),
        "config_version": c.config_version.to_string(), "reason": reason,
    } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_round_trip_retains_types_and_ignores_old_ceiling() {
        let mut c = Campaign::local("local", Time::UNIX_EPOCH);
        c.capacity = 2000;
        let mut row = campaign_row(&c).unwrap();
        assert!(row.get_datetime("startsAt").is_ok());
        assert_eq!(row.get_str("accessMode").unwrap(), "BETA");
        assert_eq!(row.get_i32("capacity").unwrap(), 2000);
        assert_eq!(row.get_i64("allocationRevision").unwrap(), 0);
        assert!(!row.contains_key("releasedAt"));
        row.insert("maxCapacity", 200);
        assert_eq!(campaign(row).unwrap().capacity, 2000);
        let c = campaign(doc! { "_id": "closed" }).unwrap();
        assert!(!c.ready());
        assert_eq!(c.access_mode, Mode::Closed);
    }

    #[test]
    fn enrollment_grant_and_detach_balance_reserved_quota() {
        let t = Time::UNIX_EPOCH;
        let mut c = Campaign::local("local", t);
        let mut e = enrollment(doc! {
            "_id": "entry", "campaignId": "local", "userId": "u", "shareSnapshotEligible": true,
            "queueSequence": 3_i64, "joinedAt": date(t), "acceptedRulesVersion": "v1",
        }).unwrap();
        c.assign(&mut e, Pool::ShareReserved, "JOIN", t).unwrap();
        let row = enrollment_row(&e).unwrap();
        assert_eq!(row.get_str("slotPool").unwrap(), "SHARE_RESERVED");
        assert_eq!(row.get_i64("queueSequence").unwrap(), 3);
        assert_eq!(enrollment(row).unwrap().status, Status::Active);
        assert!(c.assign(&mut e, Pool::Public, "JOIN", t).is_err());
        c.detach(&mut e, t);
        c.check().unwrap();
        assert_eq!((c.granted_count, c.reserved_remaining), (0, 25));
    }
}
