mod content;
mod release;
pub use content::Media;
pub use release::Release;
use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Asia::Shanghai;
use serde_json::Value;

pub type Time = DateTime<Utc>;
pub type Result<T> = std::result::Result<T,Error>;

#[derive(Debug)]
pub enum Error {
    Storage,
    Api(u16, &'static str, String, Option<String>),
}
pub fn error(status: u16, code: &'static str, message: &str) -> Error {
    Error::Api(status,code,message.into(),None)
}
pub fn invalid(field: &str, message: &str) -> Error {
    Error::Api(422,"schema_validation_failed",message.into(),Some(field.into()))
}
pub fn conflict() -> Error { error(409,"version_conflict","内容已被其他人修改，请刷新后重试") }
pub fn day(t: Time) -> NaiveDate { t.with_timezone(&Shanghai).date_naive() }

fn date(value: Option<&str>, now: Time) -> Result<Option<NaiveDate>> {
    let Some(s) = value else { return Ok(None); };
    if s.encode_utf16().count() != 10 { return Err(invalid("release_date","日期格式须为 YYYY-MM-DD")); }
    let d = s.parse::<NaiveDate>().ok().filter(|d| d.to_string()==s && !s.starts_with("0000") && !s.starts_with('-'))
        .ok_or_else(||invalid("release_date","请填写有效日期（YYYY-MM-DD）"))?;
    if d > day(now) { return Err(invalid("release_date","日期不能晚于北京时间今天")); }
    Ok(Some(d))
}
fn normalize(raw: &str, field: &str, max: usize) -> Result<String> {
    let s = raw.trim();
    if s.is_empty() || s.encode_utf16().count()>max {
        return Err(invalid(field,&format!("{field} 长度必须在 1..{max} 之间")));
    }
    Ok(s.into())
}

pub struct Draft {
    pub title: String,
    pub label: String,
    pub body: Value,
    pub date: Option<String>,
    pub notify: Option<bool>,
}
pub enum Action { Save(Draft), Submit, Approve, Reject(String), Withdraw }

pub struct Revision {
    pub number: i64,
    pub title: String,
    pub label: String,
    pub body: Value,
    pub media: Vec<String>,
    pub author: String,
    pub date: Option<NaiveDate>,
    pub notify: bool,
}

pub struct Working {
    pub revision: Revision,
    pub review: bool,
    pub updated_by: String,
    pub updated_at: Time,
    pub submitted_by: Option<String>,
    pub submitted_at: Option<Time>,
    pub reason: Option<String>,
    pub rejected_by: Option<String>,
    pub rejected_at: Option<Time>,
}

pub struct Published {
    pub revision: Revision,
    pub submitted_by: String,
    pub submitted_at: Time,
    pub approved_by: String,
    pub published_at: Time,
}
impl Published {
    pub fn day(&self) -> NaiveDate { self.revision.date.unwrap_or_else(||day(self.published_at)) }
}

pub struct Entry {
    pub id: String,
    pub version: i64,
    pub created_by: String,
    pub created_at: Time,
    pub updated_by: String,
    pub updated_at: Time,
    pub working: Option<Working>,
    pub published: Option<Published>,
    pub withdrawn_at: Option<Time>,
    pub withdrawn_by: Option<String>,
}

impl Entry {
    pub fn create(id: String, actor: &str, now: Time, draft: Draft, media: &dyn Media) -> Result<Self> {
        let mut entry = Entry { id, version:0, created_by:actor.into(), created_at:now, updated_by:actor.into(),
            updated_at:now, working:None, published:None, withdrawn_at:None, withdrawn_by:None };
        entry.save(actor,now,draft,media)?;
        Ok(entry)
    }

    pub fn draft_day(&self) -> NaiveDate {
        self.working.as_ref().and_then(|w|w.revision.date)
            .or_else(||self.published.as_ref().map(Published::day)).unwrap_or_else(||day(self.created_at))
    }

    fn save(&mut self, actor: &str, now: Time, mut draft: Draft, media: &dyn Media) -> Result<()> {
        if self.working.as_ref().is_some_and(|w|w.review) {
            return Err(error(409,"review_in_progress","待审核内容不能编辑"));
        }
        let release = date(draft.date.as_deref(),now)?.unwrap_or_else(||self.draft_day());
        let published = self.published.as_ref().map(|p|&p.revision);
        let old = self.working.as_ref();
        let retained = old.into_iter().flat_map(|w|&w.revision.media)
            .chain(published.into_iter().flat_map(|p|&p.media)).cloned().collect::<Vec<_>>();
        let ids = content::validate(&mut draft.body,actor,&retained,media)?;
        let revision = Revision {
            number: match old {
                Some(w) => w.revision.number,
                None => published.map_or(0,|p|p.number).checked_add(1).ok_or(Error::Storage)?,
            },
            title:normalize(&draft.title,"title",120)?, label:normalize(&draft.label,"version_label",40)?,
            body:draft.body, media:ids, author:old.map_or(actor,|w|&w.revision.author).into(), date:Some(release),
            notify:draft.notify.or_else(||old.map(|w|w.revision.notify)).or_else(||published.map(|p|p.notify)).unwrap_or(true),
        };
        self.working = Some(Working {
            revision, review:false, updated_by:actor.into(), updated_at:now, submitted_by:None, submitted_at:None,
            reason:old.and_then(|w|w.reason.clone()), rejected_by:old.and_then(|w|w.rejected_by.clone()),
            rejected_at:old.and_then(|w|w.rejected_at),
        });
        Ok(())
    }

    pub fn change(&mut self, actor: &str, is_super: bool, expected: i64, action: Action, now: Time, media: &dyn Media)
        -> Result<Option<&'static str>>
    {
        if expected < 0 { return Err(invalid("expected_version","expected_version 必须是非负整数")); }
        if expected != self.version { return Err(conflict()); }
        let audit = match action {
            Action::Save(d) => { self.save(actor,now,d,media)?; None }
            Action::Submit => {
                let w = self.working.as_mut().ok_or_else(||error(409,"draft_required","没有可提交的草稿"))?;
                if w.review { return Err(error(409,"invalid_state","当前内容已经在审核中")); }
                w.review = true;
                w.submitted_by = Some(actor.into());
                w.submitted_at = Some(now);
                None
            }
            Action::Approve | Action::Reject(_) => {
                let release = self.draft_day();
                let w = self.working.as_mut().filter(|w|w.review).ok_or_else(||error(409,"review_required","没有待审核内容"))?;
                if w.revision.author == actor && !is_super {
                    return Err(error(403,"self_review_forbidden","作者不能审核自己的内容"));
                }
                if let Action::Reject(reason) = action {
                    w.reason = Some(normalize(&reason,"reason",500)?);
                    w.rejected_by = Some(actor.into());
                    w.rejected_at = Some(now);
                    w.review = false;
                    Some("CHANGELOG_REJECTED")
                } else {
                    if !w.revision.media.is_empty() || content::has_image(&w.revision.body) {
                        media.publish(&w.revision)?;
                    }
                    let mut w = self.working.take().ok_or(Error::Storage)?;
                    w.revision.date = Some(release);
                    self.published = Some(Published {
                        revision:w.revision, submitted_by:w.submitted_by.ok_or(Error::Storage)?,
                        submitted_at:w.submitted_at.ok_or(Error::Storage)?, approved_by:actor.into(), published_at:now,
                    });
                    self.withdrawn_at = None;
                    self.withdrawn_by = None;
                    Some("CHANGELOG_PUBLISHED")
                }
            }
            Action::Withdraw => {
                if self.published.is_none() || self.withdrawn_at.is_some() {
                    return Err(error(409,"not_published","当前条目没有可撤回的公开版本"));
                }
                self.withdrawn_at = Some(now);
                self.withdrawn_by = Some(actor.into());
                Some("CHANGELOG_WITHDRAWN")
            }
        };
        self.updated_at = now;
        self.updated_by = actor.into();
        self.version = self.version.checked_add(1).ok_or(Error::Storage)?;
        Ok(audit)
    }
}
