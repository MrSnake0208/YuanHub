use super::*;

fn amount(d: &Document, k: &str) -> Result<i32> {
    i32::try_from(number(d, k)?)
        .ok()
        .filter(|n| *n >= 0)
        .ok_or_else(storage)
}
pub(super) fn mails(d: &Document) -> Result<Vec<Mail>> {
    d.get_array("whiteCoinMails")
        .map_err(discard)?
        .iter()
        .map(|v| {
            let row = v.as_document().ok_or_else(storage)?;
            Ok(Mail {
                count: amount(row, "count")?,
                coins_per_mail: amount(row, "coinsPerMail")?,
            })
        })
        .collect()
}
fn schedule(d: &Document, k: &str) -> Result<Schedule> {
    let s = d.get_document(k).map_err(discard)?;
    Ok(Schedule {
        start_date: day(text(s, "startDate")?)?,
        end_date: day(text(s, "endDate")?)?,
        coins_per_mail: opt(s, "coinsPerMail", amount)?.unwrap_or_default(),
        through_date: string(s, "throughDate")?.as_deref().map(day).transpose()?,
    })
}
pub(super) fn reserve(account: &Document) -> Result<Reserve> {
    let d = match account.get("mailboxReserve") {
        None | Some(Bson::Null) => return Ok(Reserve::default()),
        Some(Bson::Document(d)) => d,
        _ => return Err(storage()),
    };
    Ok(Reserve {
        mails: opt(d, "whiteCoinMails", |d, _| mails(d))?.unwrap_or_default(),
        tickets: opt(d, "fuChuanMailCount", amount)?.unwrap_or_default(),
        version: opt(d, "version", number)?.unwrap_or_default(),
        updated: opt(d, "updatedAt", time)?,
        coins_schedule: opt(d, "whiteCoinSchedule", schedule)?,
        tickets_schedule: opt(d, "fuChuanSchedule", schedule)?,
    })
}
fn groups(r: &Reserve) -> Document {
    let rows = r
        .mails
        .iter()
        .map(|m| doc! {"count":m.count,"coinsPerMail":m.coins_per_mail})
        .collect::<Vec<_>>();
    doc! {"whiteCoinMails":rows,"fuChuanMailCount":r.tickets,"version":r.version}
}
pub(super) fn embedded(r: &Reserve) -> Result<Document> {
    let mut d = groups(r);
    d.insert("updatedAt", date(r.updated.ok_or_else(storage)?));
    for (key, s) in [
        ("whiteCoinSchedule", &r.coins_schedule),
        ("fuChuanSchedule", &r.tickets_schedule),
    ] {
        if let Some(s) = s {
            let mut obj = doc! {"startDate":s.start_date.to_string(),"endDate":s.end_date.to_string(),"coinsPerMail":s.coins_per_mail};
            if let Some(t) = s.through_date {
                obj.insert("throughDate", t.to_string());
            }
            d.insert(key, obj);
        }
    }
    Ok(d)
}
pub(super) fn snapshot(
    user: &str,
    account: &str,
    r: &Reserve,
    kind: &str,
    id: Option<&str>,
) -> Result<Document> {
    let mut d = groups(r);
    d.extend(
        doc! {"userId":user,"accountId":account,"effectiveAt":date(r.updated.ok_or_else(storage)?),
        "kind":kind,"_class":class("MailboxReserveHistory")},
    );
    if let Some(id) = id {
        d.insert("recordId", id);
    }
    Ok(d)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_and_scheduled_bson() {
        for d in [
            doc! {},
            doc! {"mailboxReserve":null},
            doc! {"mailboxReserve":{}},
        ] {
            assert_eq!(reserve(&d).unwrap(), Reserve::default());
        }
        let r = Reserve {
            mails: vec![Mail {
                count: 2,
                coins_per_mail: 90,
            }],
            tickets: 4,
            version: 7,
            updated: Time::from_timestamp_millis(1234),
            coins_schedule: Some(Schedule {
                start_date: day("2026-11-03").unwrap(),
                end_date: day("2026-11-10").unwrap(),
                coins_per_mail: 90,
                through_date: None,
            }),
            tickets_schedule: None,
        };
        let d = embedded(&r).unwrap();
        assert_eq!(d.get_i64("version").unwrap(), 7);
        assert_eq!(d.get_i32("fuChuanMailCount").unwrap(), 4);
        assert!(!d.contains_key("_class") && !d.contains_key("fuChuanSchedule"));
        assert!(
            !d.get_document("whiteCoinSchedule")
                .unwrap()
                .contains_key("throughDate")
        );
        assert_eq!(reserve(&doc! {"mailboxReserve":d}).unwrap(), r);
        let row = snapshot("u", "a", &r, "claim", Some("receipt")).unwrap();
        assert!(!row.contains_key("whiteCoinSchedule"));
        assert_eq!(
            row.get_datetime("effectiveAt").unwrap().timestamp_millis(),
            1234
        );
        assert_eq!(
            row.get_str("_class").unwrap(),
            class("MailboxReserveHistory")
        );
        assert_eq!(row.get_str("recordId").unwrap(), "receipt");
        assert_eq!(
            r.response("a", None)["white_coin_mails"][0]["coins_per_mail"],
            90
        );
    }
}
