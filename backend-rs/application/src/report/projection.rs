use super::*;
use chrono::{Duration,Utc};
use serde_json::json;
use std::collections::HashMap;

pub type Users = HashMap<String,String>;
#[derive(Clone,Copy,PartialEq)]
pub enum Detail { Report, Management, AfterChange { parking: bool } }
impl Detail {
    pub fn admin(self) -> bool { self!=Self::Report }
    pub fn parking(self) -> bool { matches!(self,Self::Management|Self::AfterChange {parking:true}) }
    pub fn email(self,super_admin: bool) -> bool { self==Self::Management && super_admin }
}
pub struct View<'a> {
    pub user: &'a str, pub names: &'a Users, pub keys: &'a Names, pub base: &'a str,
}
fn parking(p: &Parking,names: &Users) -> Value {
    json!({"at":p.at,"reason":p.reason,"by":p.by,"by_name":names.get(&p.by)})
}
impl View<'_> {
    fn author(&self,id: &str) -> Value {
        json!({"id":id,"user_name":self.names.get(id).map_or("未知用户",String::as_str)})
    }
    fn message(&self,id: &str,m: &Message) -> Value {
        let images=m.images.iter().map(|a|{
            let private=a.url.trim().is_empty();
            let url=if private { String::new() } else if a.url.trim().starts_with('/') {
                format!("{}{}",self.base.trim_end_matches('/'),a.url.trim())
            } else { a.url.clone() };
            json!({"id":a.id,"url":url,"private_storage":private})
        }).collect::<Vec<_>>();
        let files=m.files.iter().map(|a|json!({"id":a.id,"name":a.name,"mime":a.mime,"size":a.size,
            "download_url":format!("/v1/reports/{id}/attachments/{}",a.id)})).collect::<Vec<_>>();
        json!({"id":m.id,"sender_kind":m.sender_kind,"author":self.author(&m.author_user_id),
            "content":m.content,"images":images,"created_at":m.created_at,"files":files})
    }
    pub fn detail(&self,t: &Ticket,admin: bool,with_parking: bool,with_product: bool) -> Value {
        let reporter=t.reporter_user_id==self.user;
        let pending=if reporter && t.status=="OPEN" {t.pending()} else {0};
        let device=t.client_info_consent && t.created_at>Utc::now()-Duration::days(30);
        let info=t.client_info.as_ref().filter(|_|device).map(|d|json!({"consent":true,"user_agent":d.user_agent,
            "ip":d.ip,"ip_location":d.ip_location}));
        let board=t.board();
        let mut out=json!({
            "id":t.id,"type":t.normalized_type(),"category":board,"area":board,"status":t.status,
            "work_area":admin.then_some(&board),"team_unread":admin && t.last()>=0 && t.team_read_reporter_index.is_some_and(|i|i<t.last()),
            "needs_reply":admin && t.needs_reply(),"content":t.content,"title":t.title,"public_consent":t.public_consent,
            "visibility":t.visibility(),"public_title":t.public_title,"public_summary":t.public_summary,
            "public_status":t.public_status,"support_count":t.support_count.max(0),"merged_into_id":t.merged_into_id,
            "merged_count":t.merged_count,"merged_source_ids":[],"published_at":t.published_at,
            "public_updated_at":t.public_updated_at,"completed_at":t.completed_at,"target_version_id":t.target_version_id,
            "target_version_label":t.target_version_label,"completed_version_id":t.completed_version_id,
            "completed_version_label":t.completed_version_label,
            "messages":t.messages.iter().map(|m|self.message(&t.id,m)).collect::<Vec<_>>(),
            "has_admin_reply":t.has_admin_reply || t.messages.iter().any(|m|m.sender_kind=="ADMIN"),
            "quota":{"pending_count":pending,"pending_limit":3,"can_append":reporter && t.active() && pending<3},
            "viewer_is_reporter":reporter,"viewer_can_manage":admin,"client_info":info,
            "reporter":self.author(&t.reporter_user_id),"handler":t.handler_user_id.as_deref().map(|id|self.author(id)),
            "created_at":t.created_at,"updated_at":t.updated_at,"diagnostics":t.diagnostics.as_ref().filter(|_|device),
            "source":t.source,"diagnostic_report":t.diagnostic_report,"first_unread_message_id":null,
            "handled_at":t.handled_at.filter(|_|admin)
        });
        if admin && with_parking && let Some(p)=&t.parking { out["parking"]=parking(p,self.names); }
        if (admin && with_product) || (!admin && reporter) { out["product"]=json!(t.product(self.keys)); }
        out
    }

    pub fn item(&self,t: &Ticket,q: &Query) -> Value {
        let board=t.board();
        let boundary=t.boundary();
        let expanded=!q.mine || q.product.is_some();
        let mut out=json!({
            "id":t.id,"type":t.normalized_type(),"category":board,"area":board,"status":t.status,
            "work_area":(!q.mine).then_some(&board),"merged_into_id":t.merged_into_id,"merged_count":t.merged_count,
            "team_unread":!q.mine && t.active() && boundary.is_some_and(|(index,_)|t.team_read_reporter_index.is_some_and(|i|i<index)),
            "needs_reply":!q.mine && t.needs_reply(),"content":take(&t.content,100),
            "has_admin_reply":t.has_admin_reply || t.messages.iter().any(|m|m.sender_kind=="ADMIN"),
            "last_message_sender":t.last_message_sender,"last_reporter_message_id":boundary.and_then(|(_,m)|clean(Some(&m.id))),
            "last_reporter_message_created_at":boundary.map(|(_,m)|m.created_at),"last_reporter_message_index":boundary.map(|(i,_)|i),
            "reporter_user_id":t.reporter_user_id,"reporter_name":self.names.get(&t.reporter_user_id),
            "created_at":t.created_at,"updated_at":t.updated_at,"source":t.source,"diagnostic_report":t.diagnostic_report,
            "title":t.title.as_ref().filter(|_|expanded),
            "image_count":expanded.then(||t.messages.iter().map(|m|m.images.len()).sum::<usize>()),
            "message_count":expanded.then_some(t.messages.len())
        });
        if !q.mine && q.queue.is_some() && let Some(p)=&t.parking { out["parking"]=parking(p,self.names); }
        if q.mine && expanded { out["file_count"]=json!(t.messages.iter().map(|m|m.files.len()).sum::<usize>()); }
        if !q.mine { out["visibility"]=json!(t.visibility()); }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn email_is_limited_to_management_detail_and_super_admin() {
        for mode in [Detail::Report,Detail::AfterChange {parking:true},Detail::AfterChange {parking:false}] {
            assert!(!mode.email(false) && !mode.email(true));
        }
        assert!(!Detail::Management.email(false));
        assert!(Detail::Management.email(true));
    }
    #[test]
    fn reporter_cannot_see_parking_even_for_dual_role() {
        let t: Ticket=serde_json::from_value(json!({"_id":"t","type":"BUG","content":"x","reporterUserId":"u",
            "workArea":"MAAYUAN","createdAt":"2026-01-01T00:00:00Z","updatedAt":"2026-01-01T00:00:00Z",
            "parking":{"by":"u","at":"2026-01-01T00:00:00Z","reason":"BACKLOG"}})).unwrap();
        let users=Users::new();
        let keys=Names::new();
        let view=View { user:"u",names:&users,keys:&keys,base:"" };
        let item=view.detail(&t,false,true,false);
        assert!(item.get("parking").is_none() && item.get("reporter_email").is_none());
        assert_eq!(item["product"],"maayuan");
        assert_eq!(item["viewer_can_manage"],false);
        assert_eq!(view.detail(&t,true,true,true)["parking"]["reason"],"BACKLOG");
    }
}
