use crate::admin::{Grant, Names};
use chrono::{DateTime, Duration, Months, Utc};
use serde::{Deserialize, Serialize};
pub mod access;
pub mod review;

pub type Time = DateTime<Utc>;
pub type Result<T> = std::result::Result<T, Error>;
#[derive(Debug)]
pub enum Error {
    External(u16, &'static str, String), Business(i32, String), Storage, Disabled(&'static str), Consent(crate::consent::Error),
}
pub fn err(code: i32, message: impl Into<String>) -> Error { Error::Business(code, message.into()) }
pub fn bad(message: impl Into<String>) -> Error { err(400, message) }
pub fn forbidden(message: impl Into<String>) -> Error { err(403, message) }
pub fn conflict(message: impl Into<String>) -> Error { err(409, message) }
pub fn missing() -> Error { err(404, "附件不存在") }
pub fn storage<E>(_: E) -> Error { Error::Storage }
pub fn take(s: &str, n: usize) -> String {
    let mut units = s.encode_utf16().take(n).collect::<Vec<_>>();
    if units.last().is_some_and(|u| (0xd800..=0xdbff).contains(u)) { units.pop(); }
    String::from_utf16_lossy(&units)
}
pub fn clean(s: Option<&str>) -> Option<&str> { s.map(str::trim).filter(|v| !v.is_empty()) }
pub fn upper(s: &str) -> String { s.trim().to_uppercase() }
pub const TYPES: [&str; 7] = ["BUG","EXPERIENCE","FEATURE","CONTENT","ACCOUNT","REPORT","OTHER"];
pub const BUILTINS: [(&str,&str);11] = [
    ("INVENTORY","库存管理"),("OPERATOR","密探养成"),("LEDGER","广陵账房"),("PLAZA","作业广场"),
    ("CALENDAR","活动日历"),("ACCOUNT","账号与连接"),("UI","界面与交互"),("STAR","星石"),
    ("MAAYUAN","麻圆"),("YUANASSIST","YuanAssist"),("OTHER","其他模块"),
];
pub const DIAGNOSTIC: &str = "maayuan_diagnostic";
pub fn valid_area(value: &str, keys: &Names) -> Result<String> {
    let key = upper(value);
    if !keys.contains(&key) { return Err(bad(format!("无效的反馈板块: {value}"))); }
    Ok(key)
}
pub fn kind(value: &str) -> Result<String> {
    let key = upper(value);
    if !TYPES.contains(&key.as_str()) && key!="FEEDBACK" {
        return Err(bad(format!("无效的工单类型: {value}, 可选: [{}]", TYPES.join(", "))));
    }
    Ok(key)
}
pub fn normalize(value: &str, category: Option<&str>, area: Option<&str>, keys: &Names) -> Result<(String,String)> {
    let legacy = area.map(|s| valid_area(s,keys)).transpose()?;
    let category = clean(category).map(upper);
    let ty = kind(value)?;
    if ty=="FEEDBACK" {
        let inferred = category.clone().filter(|v| TYPES.contains(&v.as_str())).unwrap_or(ty);
        let board = legacy.or_else(||category.filter(|v|keys.contains(v))).unwrap_or("OTHER".into());
        return Ok((inferred,valid_area(&board,keys)?));
    }
    let board = match (category,legacy) {
        (None,None) if ty=="REPORT" => return Err(bad("REPORT 必须指定反馈板块")),
        (None,v) => v.unwrap_or("OTHER".into()),
        (Some(c),v) if keys.contains(&c) => {
            if let Some(a) = v && a!=c { return Err(bad(format!("反馈板块参数冲突: category={c}, area={a}"))); }
            c
        }
        (Some(c),Some(a)) if c==ty => a,
        (Some(c),_) if TYPES.contains(&c.as_str()) => return Err(bad(format!("反馈类型和板块参数冲突: type={ty}, category={c}"))),
        (Some(c),_) => return Err(bad(format!("无效的反馈板块: {c}"))),
    };
    Ok((ty, valid_area(&board,keys)?))
}

pub struct Viewer {
    pub root: bool,
    pub grant: Grant,
    pub operators: Names,
}
impl Viewer {
    pub fn can_manage(&self, area: &str) -> bool { self.root || self.operators.contains(area) }
    pub fn scope(&self) -> Result<Option<&Names>> {
        if self.root { Ok(None) }
        else if self.grant.owner_areas.is_empty() { Err(forbidden("没有反馈分类授权权限")) }
        else { Ok(Some(&self.grant.owner_areas)) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Actor { Admin, Reporter }
impl Actor {
    pub fn resolve(mode: Option<&str>, reporter: bool, manager: bool) -> Result<Self> {
        match mode.map(upper).as_deref() {
            Some("ADMIN") if !manager => Err(forbidden("没有该反馈模块的管理权限")),
            Some("REPORTER") if !reporter => Err(forbidden("当前用户不是工单提交人")),
            Some("ADMIN") => Ok(Self::Admin),
            Some("REPORTER") => Ok(Self::Reporter),
            Some(_) => Err(bad(format!("无效的 actor_mode: {}",mode.unwrap_or_default()))),
            None if reporter && manager => Err(bad("当前用户同时具有提交人和管理员身份，请明确指定 actor_mode")),
            None if reporter => Ok(Self::Reporter),
            None if manager => Ok(Self::Admin),
            None => Err(forbidden("没有该反馈工单的操作权限")),
        }
    }
    pub fn sender(self) -> &'static str { if self==Self::Admin {"ADMIN"} else {"REPORTER"} }
}

#[derive(Deserialize)]
pub struct Image { #[serde(alias="_id")] pub id: String, pub url: String }
#[derive(Deserialize)]
pub struct File { #[serde(alias="_id")] pub id: String, pub name: String, pub mime: String, pub size: i64 }
#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Message {
    #[serde(alias="_id")] pub id: String, pub sender_kind: String, pub author_user_id: String,
    pub content: String, pub created_at: Time,
    #[serde(default)] pub images: Vec<Image>, #[serde(default)] pub files: Vec<File>,
}
#[derive(Deserialize)]
pub struct Parking { pub at: Time, pub reason: Option<String>, pub by: String }
#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize="camelCase"))]
pub struct Diagnostics {
    pub product_version: Option<String>, pub frontend_commit: Option<String>, pub build_time: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Device { pub user_agent: Option<String>, pub ip: Option<String>, pub ip_location: Option<String> }

#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize="camelCase"))]
pub struct DiagnosticReport {
    feature: String, outcome: String, issue_codes: Vec<String>, operator_ids: Vec<String>, resource_version: String,
    #[serde(default)] issues: Vec<Issue>, resource: Option<String>, ui_script: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize="camelCase"))]
struct Issue {
    code: String, stage: String, reason: Option<String>, error_type: Option<String>, count: i32, operator_ids: Vec<String>,
    #[serde(default)] candidate_operator_ids: Vec<String>, #[serde(default)] ocr_samples: Vec<String>,
    #[serde(skip_serializing_if="Option::is_none")] node: Option<String>,
}

fn open() -> String { "OPEN".into() }
fn reporter() -> String { "REPORTER".into() }
#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Ticket {
    #[serde(rename="_id")] pub id: String,
    #[serde(rename="type")] pub ty: String,
    pub category: Option<String>, pub area: Option<String>, pub work_area: Option<String>,
    #[serde(default="open")] pub status: String,
    pub reporter_user_id: String, pub content: String, pub title: Option<String>,
    pub team_read_reporter_index: Option<i32>, pub handler_user_id: Option<String>, pub handled_at: Option<Time>,
    pub source: Option<String>, pub parking: Option<Parking>, pub closed_at: Option<Time>,
    #[serde(default)] pub messages: Vec<Message>, #[serde(default)] pub has_admin_reply: bool,
    #[serde(default="reporter")] pub last_message_sender: String,
    #[serde(default)] pub public_consent: bool, pub visibility: Option<String>,
    pub public_title: Option<String>, pub public_summary: Option<String>, pub public_status: Option<String>,
    #[serde(default)] pub support_count: i32, pub merged_into_id: Option<String>, #[serde(default)] pub merged_count: i32,
    pub published_at: Option<Time>, pub public_updated_at: Option<Time>, pub completed_at: Option<Time>,
    pub target_version_id: Option<String>, pub target_version_label: Option<String>,
    pub completed_version_id: Option<String>, pub completed_version_label: Option<String>,
    #[serde(default)] pub client_info_consent: bool, pub client_info: Option<Device>,
    pub diagnostics: Option<Diagnostics>, pub diagnostic_report: Option<DiagnosticReport>,
    pub created_at: Time, #[serde(default="Utc::now")] pub updated_at: Time,
}
impl Ticket {
    pub fn board(&self) -> String {
        self.work_area.clone().filter(|s|!s.trim().is_empty()).or_else(||
            [self.area.as_deref(),self.category.as_deref()].into_iter().flatten().map(upper)
                .find(|s| BUILTINS.iter().any(|(k,_)|s==k))).unwrap_or("OTHER".into())
    }
    pub fn product(&self, known: &Names) -> &'static str {
        let area = self.work_area.clone().or_else(||[self.area.as_deref(),self.category.as_deref()].into_iter()
            .flatten().map(upper).find(|s|known.contains(s)));
        match area.as_deref() { Some("MAAYUAN")=>"maayuan",Some("YUANASSIST")=>"yuanassist",_=>"yuanhub" }
    }
    pub fn normalized_type(&self) -> String {
        let ty = upper(&self.ty);
        if ty=="FEEDBACK" { self.category.as_deref().map(upper).filter(|s|TYPES.contains(&s.as_str())).unwrap_or(ty) }
        else { ty }
    }
    pub fn public(&self) -> bool { self.visibility.as_deref().map(upper).as_deref()==Some("PUBLIC") }
    pub fn visibility(&self) -> &'static str { if self.public() {"PUBLIC"} else {"PRIVATE"} }
    pub fn diagnostic(&self) -> bool { self.source.as_deref()==Some(DIAGNOSTIC) }
    pub fn retained(&self, now: Time) -> bool {
        if self.diagnostic() { self.created_at > now-Duration::days(90) }
        else { self.closed_at.is_none_or(|at|at.checked_add_months(Months::new(12)).is_some_and(|end|end>now)) }
    }
    pub fn active(&self) -> bool { self.status=="OPEN" && self.merged_into_id.is_none() }
    pub fn last(&self) -> i32 {
        self.messages.iter().rposition(|m|m.sender_kind=="REPORTER").map_or(-1,|i|i as i32)
    }
    pub fn boundary(&self) -> Option<(i32,&Message)> {
        let mut last = None;
        for (i,m) in self.messages.iter().enumerate() {
            match upper(&m.sender_kind).as_str() {
                "REPORTER" => last=Some((i as i32,m)), "ADMIN"=>(), _=>return None,
            }
        }
        last
    }
    pub fn needs_reply(&self) -> bool {
        self.messages.iter().rev().find(|m|matches!(m.sender_kind.as_str(),"REPORTER"|"ADMIN"))
            .is_some_and(|m|m.sender_kind=="REPORTER")
    }
    pub fn pending(&self) -> usize {
        let mut count: usize=0;
        for m in self.messages.iter().rev() {
            if m.sender_kind=="ADMIN" { return count; }
            if m.sender_kind=="REPORTER" { count+=1; }
        }
        count.saturating_sub(1)
    }
    pub fn check_append(&self, actor: Actor) -> Result<()> {
        if let Some(id)=&self.merged_into_id { return Err(conflict(format!("该反馈已合并至 {id}，不能继续向来源追加消息"))); }
        if !self.active() { return Err(bad("仅 OPEN 状态的工单可追加消息")); }
        if actor==Actor::Reporter && self.pending()>=3 { return Err(bad("连续补充已达上限(3 条), 请等待管理员回复后继续补充")); }
        Ok(())
    }
    pub fn check_status(&self,actor: Actor,next: &str,reason: Option<&str>) -> Result<()> {
        if self.merged_into_id.is_some() { return Err(conflict("已合并来源不能独立处理")); }
        if !matches!(next,"OPEN"|"RESOLVED"|"DISMISSED") { return Err(bad(format!("无效的状态: {next}"))); }
        if actor==Actor::Admin {
            if next=="DISMISSED" && clean(reason).is_none() { return Err(bad("关闭工单须填写原因")); }
        } else if next!="RESOLVED" { return Err(forbidden("提交人只能将工单设为 RESOLVED")); }
        else if !self.active() { return Err(bad("仅 OPEN 状态的工单可自行关闭")); }
        Ok(())
    }
    pub fn reference(&self,id: &str) -> Result<(&str,bool)> {
        let mut found=None;
        for m in &self.messages {
            let image=m.images.iter().any(|a|a.id==id);
            let file=m.files.iter().any(|a|a.id==id);
            if !image && !file { continue; }
            if image==file || found.is_some() { return Err(missing()); }
            found=Some((m.author_user_id.as_str(),image));
        }
        found.ok_or_else(missing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn actor_requires_authority_and_explicit_dual_role() {
        for (reporter,manager) in [(false,false),(false,true),(true,false),(true,true)] {
            assert_eq!(Actor::resolve(None,reporter,manager).is_ok(),reporter!=manager);
            assert_eq!(Actor::resolve(Some(" admin "),reporter,manager).is_ok(),manager);
            assert_eq!(Actor::resolve(Some("REPORTER"),reporter,manager).is_ok(),reporter);
        }
        assert!(Actor::resolve(Some(""),true,true).is_err());
    }

    #[test]
    fn legacy_and_custom_categories_have_distinct_meanings() {
        let keys: Names=["OTHER".into(),"UI".into(),"CUSTOM_A".into()].into();
        assert_eq!(normalize("feedback",Some("bug"),Some("ui"),&keys).unwrap(),("BUG".into(),"UI".into()));
        assert_eq!(normalize("BUG",Some("custom_a"),None,&keys).unwrap(),("BUG".into(),"CUSTOM_A".into()));
        assert!(normalize("REPORT",None,None,&keys).is_err());
        assert!(normalize("BUG",Some("UI"),Some("OTHER"),&keys).is_err());
    }

    #[test]
    fn scoped_update_preserves_outside_roles_and_notification_preferences() {
        let owned: Names=["UI".into()].into();
        let before=Grant { feedback_roles:["OPERATOR".into()].into(), operator_areas:["UI".into(),"STAR".into()].into(),
            muted_operator_notice_areas:["STAR".into()].into(),receive_areas:["ACCOUNT".into()].into(),..Default::default() };
        let mut req=access::GrantUpdate {scope_areas:Some(owned.clone()),operator_areas:Some(Names::new()),
            notification_areas:Some(Names::new()),..Default::default()};
        assert!(req.authorize(None,false).is_err());
        assert!(req.authorize(Some(&owned),true).is_err());
        req.authorize(Some(&owned),false).unwrap();
        assert!(req.update(Some(&before),&owned).is_err());
        req.expected_revision=Some("legacy".into());
        let updated=req.update(Some(&before),&owned).unwrap();
        assert_eq!(updated.notices(),before.receive_areas);
        assert_eq!(updated.effective_areas(),Names::from(["STAR".into()]));
        req.operator_areas=Some(["STAR".into()].into());
        assert!(req.update(Some(&before),&owned).is_err());
        req.owner_areas=Some(owned.clone());
        assert!(req.authorize(Some(&owned),false).is_err());
    }

    #[test]
    fn pending_quota_closure_and_expiration() {
        let at="2024-02-29T00:00:00Z";
        let msg=json!({"_id":"m","content":"x","senderKind":"REPORTER","authorUserId":"u","createdAt":at});
        let mut t: Ticket=serde_json::from_value(json!({"_id":"t","type":"BUG","reporterUserId":"u","content":"x",
            "createdAt":at,"closedAt":at,"updatedAt":at,"messages":[msg,msg,msg,msg]})).unwrap();
        assert_eq!(t.pending(),3);
        assert!(t.check_append(Actor::Reporter).is_err());
        t.check_append(Actor::Admin).unwrap();
        t.messages[2].sender_kind="ADMIN".into();
        assert_eq!(t.pending(),1);
        assert!(t.check_status(Actor::Admin,"DISMISSED",Some(" ")).is_err());
        assert!(t.check_status(Actor::Reporter,"DISMISSED",Some("理由")).is_err());
        t.check_status(Actor::Reporter,"RESOLVED",None).unwrap();
        assert!(!t.retained("2025-02-28T00:00:00Z".parse().unwrap()));
    }
}
