use super::*;
use mongodb::{IndexModel,options::IndexOptions};

pub(super) fn key(d: &Document) -> Result<String> {
    match d.get("_id") {
        Some(Bson::ObjectId(v))=>Ok(v.to_hex()),
        Some(Bson::String(v)) if !v.is_empty() && user_id(v)==Bson::String(v.clone())=>Ok(v.clone()),
        _=>Err(Error::Storage),
    }
}
pub(super) fn instant(d: &Document,k: &str) -> Result<Time> {
    Time::from_timestamp_millis(d.get_datetime(k).map_err(storage)?.timestamp_millis()).ok_or(Error::Storage)
}
fn dates(d: &mut Document,fields: &[&str]) -> Result<()> {
    for &k in fields {
        if let Some(Bson::DateTime(_))=d.get(k) { d.insert(k,instant(d,k)?.to_rfc3339()); }
        else if !matches!(d.get(k),None|Some(Bson::Null)) { return Err(Error::Storage); }
    }
    Ok(())
}
pub(super) fn decode(mut row: Document) -> Result<Ticket> {
    dates(&mut row,&["createdAt","updatedAt","handledAt","closedAt","publishedAt","publicUpdatedAt","completedAt"])?;
    if let Ok(p)=row.get_document_mut("parking") { dates(p,&["at"])?; }
    if let Ok(messages)=row.get_array_mut("messages") {
        for m in messages {
            dates(m.as_document_mut().ok_or(Error::Storage)?,&["createdAt"])?;
        }
    }
    for k in ["messages","status","lastMessageSender","publicConsent","clientInfoConsent","hasAdminReply","supportCount","mergedCount"] {
        if row.get(k)==Some(&Bson::Null) { row.remove(k); }
    }
    deserialize_from_document(row).map_err(storage)
}

pub(super) fn message(user: &str,actor: Actor,content: &str,assets: &[yuanhub_application::media::Asset],now: Time) -> Document {
    let mut images=vec![];
    let mut files=vec![];
    for a in assets {
        if a.kind()=="IMAGE" { images.push(doc!{"_id":&a.id,"url":""}); }
        else { files.push(doc!{"_id":&a.id,"name":&a.name,"mime":&a.mime,"size":a.size}); }
    }
    doc!{"_id":format!("rpm_{:016x}",rand::random::<u64>()),"senderKind":actor.sender(),"authorUserId":user,
        "content":content,"images":images,"createdAt":date(now),"files":files}
}

pub(super) fn retained() -> Document {
    doc!{"$or":[{"closedAt":null},{"$expr":{"$gt":[{"$dateAdd":{"startDate":"$closedAt","unit":"year","amount":1}},date(Utc::now())]}}]}
}
pub(super) fn unchanged(t: &Ticket) -> Document {
    let size=if t.messages.is_empty() { doc!{"$or":[{"messages":null},{"messages":{"$size":0}}]} }
        else { doc!{"messages":{"$size":t.messages.len() as i32}} };
    doc!{"_id":&t.id,"status":&t.status,"mergedIntoId":t.merged_into_id.as_deref(),
        "parking.at":t.parking.as_ref().map(|p|date(p.at)),
        "$and":[retained(),size,{"$or":[{"updatedAt":date(t.updated_at)},{"updatedAt":{"$exists":false}}]}]}
}
pub(super) async fn indexes(a: &MongoAdmin) -> mongodb::error::Result<()> {
    let idx=|name: &str,keys,unique: bool|IndexModel::builder().keys(keys)
        .options(IndexOptions::builder().name(name.to_owned()).unique(unique.then_some(true)).build()).build();
    a.collection(TICKETS).create_indexes([
        idx("reporterUserId",doc!{"reporterUserId":1},false),
        idx("idx_reporter_created",doc!{"reporterUserId":1,"createdAt":-1},false),
        idx("idx_status_area_created",doc!{"status":1,"area":1,"createdAt":-1},false),
        idx("idx_status_type_category_created",doc!{"status":1,"type":1,"category":1,"createdAt":-1},false),
        idx("idx_public_visibility_status_published",doc!{"visibility":1,"publicStatus":1,"publishedAt":-1},false),
        idx("idx_public_visibility_type_published",doc!{"visibility":1,"type":1,"publishedAt":-1},false),
        idx("idx_merged_into",doc!{"mergedIntoId":1},false),
        idx("idx_public_visibility_completed_version",doc!{"visibility":1,"completedVersionId":1},false),
        idx("idx_diagnostic_created",doc!{"source":1,"createdAt":1},false),
        idx("idx_diagnostic_issue",doc!{"source":1,"diagnosticReport.issueCodes":1,"createdAt":-1},false),
        idx("idx_diagnostic_reason",doc!{"source":1,"diagnosticReport.issues.reason":1,"createdAt":-1},false),
        idx("idx_diagnostic_operator",doc!{"source":1,"diagnosticReport.operatorIds":1,"createdAt":-1},false),
        idx("idx_diagnostic_version",doc!{"source":1,"diagnosticReport.resourceVersion":1,"createdAt":-1},false),
    ]).await?;
    a.collection(EVENTS).create_index(idx("ticketId",doc!{"ticketId":1},false)).await?;
    a.collection(REVIEWS).create_indexes([idx("ticketId",doc!{"ticketId":1},false),
        idx("idx_feedback_agent_review_ticket_updated",doc!{"ticketId":1,"updatedAt":-1},false)]).await?;
    a.collection(SUPPORT).create_indexes([idx("idx_support_feedback_user",doc!{"feedbackId":1,"userId":1},true),
        idx("idx_support_user_feedback",doc!{"userId":1,"feedbackId":1},false)]).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spring_ids_dates_attachment_and_actor_boundaries() {
        let now=date(Time::UNIX_EPOCH);
        let message=doc!{"_id":"m","authorUserId":"u","senderKind":"REPORTER","content":"x","createdAt":now,
            "images":[{"id":"image","url":""}],"files":[{"_id":"file","name":"n","mime":"text/plain","size":77_i64}]};
        let mut row=doc!{"_id":"t","type":"FEEDBACK","category":"BUG","area":"UI","content":"x","reporterUserId":"u",
            "createdAt":now,"updatedAt":now,"messages":[message.clone()],"parking":{"at":now,"by":"admin"},
            "teamReadReporterIndex":-1,"clientInfoConsent":true,"clientInfo":{"userAgent":"obsolete"}};
        let ticket=decode(row.clone()).unwrap();
        assert_eq!(ticket.reference("image").unwrap(),("u",true));
        assert_eq!(ticket.reference("file").unwrap(),("u",false));
        assert_eq!(ticket.normalized_type(),"BUG");
        assert_eq!(ticket.board(),"UI");
        assert_eq!(unchanged(&ticket).get_datetime("parking.at").unwrap(),&now);
        let keys=Names::new();
        let names=Users::new();
        let view=View {user:"u",names:&names,keys:&keys,base:""};
        let personal=view.detail(&ticket,false,true,true);
        assert!(personal.get("parking").is_none() && personal.get("reporter_email").is_none());
        assert_eq!(personal["viewer_can_manage"],false);
        assert!(personal["client_info"].is_null());
        assert_eq!(personal["messages"][0]["files"][0]["download_url"],"/v1/reports/t/attachments/file");
        let admin=view.detail(&ticket,true,true,true);
        assert_eq!(admin["parking"]["by"],"admin");
        assert!(admin.get("reporter_email").is_none());
        row.insert("messages",vec![message.clone(),message]);
        assert!(decode(row).unwrap().reference("image").is_err());
    }

    #[test]
    fn grant_defaults_and_wire_names_are_separate() {
        let g: Grant=deserialize_from_document(doc!{"feedbackRoles":["OPERATOR"],"operatorAreas":["UI"],
            "mutedOperatorNoticeAreas":["UI"]}).unwrap();
        assert!(g.notices().is_empty());
        let d=serialize_to_document(&g).unwrap();
        assert!(d.contains_key("mutedOperatorNoticeAreas"));
        assert!(!d.contains_key("automaticNoticeAreas"));
        assert_eq!(g.revision_for(None),"legacy");
    }
}
