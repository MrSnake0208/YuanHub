use crate::evidence::date;
use mongodb::bson::{Bson,Document,doc};
use yuanhub_application::media::*;

pub fn row(a: &Asset) -> Document {
    let mut d = doc!{"_id":&a.id,"ownerUserId":&a.owner,"originalName":&a.name,"mime":&a.mime,"size":a.size,
        "storagePath":&a.path,"createdAt":date(a.created),"privateStorage":a.private,"status":&a.status,
        "feedbackUpload":a.feedback,"_class":"com.lhs.share.hub.repository.entity.MediaAsset"};
    for (k,v) in [("kind",&a.kind),("storageBackend",&a.backend),("diagnosticEventId",&a.diagnostic),
        ("contributionRequestKey",&a.contribution_key),("contributionKind",&a.contribution_kind),("feedbackTicketId",&a.ticket)] {
        if let Some(s) = v { d.insert(k,s); }
    }
    for (k,v) in [("deletedAt",a.deleted),("diagnosticExpiresAt",a.diagnostic_expires),("contributionExpiresAt",a.contribution_expires)] {
        if let Some(t) = v { d.insert(k,date(t)); }
    }
    d
}
pub fn asset(d: Document) -> Result<Asset> {
    let text = |k: &str|d.get_str(k).map(String::from).map_err(|_|Error::Storage);
    let opt = |k: &str|match d.get(k) { None|Some(Bson::Null) => Ok(None), _ => text(k).map(Some) };
    let flag = |k: &str|match d.get(k) { None|Some(Bson::Null) => Ok(false), _ => d.get_bool(k).map_err(|_|Error::Storage) };
    let time = |k: &str|match d.get(k) {
        None|Some(Bson::Null) => Ok(None),
        Some(Bson::DateTime(t)) => Time::from_timestamp_millis(t.timestamp_millis()).map(Some).ok_or(Error::Storage),
        _ => Err(Error::Storage),
    };
    Ok(Asset {id:match d.get("_id") {Some(Bson::ObjectId(v)) => v.to_hex(), _ => text("_id")?},
        owner:text("ownerUserId")?, name:text("originalName")?, mime:text("mime")?,
        size:d.get_i64("size").map_err(|_|Error::Storage)?, path:text("storagePath")?,
        created:time("createdAt")?.ok_or(Error::Storage)?,deleted:time("deletedAt")?,kind:opt("kind")?,
        private:flag("privateStorage")?,diagnostic:opt("diagnosticEventId")?,diagnostic_expires:time("diagnosticExpiresAt")?,
        backend:opt("storageBackend")?,status:opt("status")?.unwrap_or_else(||"ready".into()),
        contribution_key:opt("contributionRequestKey")?,contribution_kind:opt("contributionKind")?,
        contribution_expires:time("contributionExpiresAt")?,feedback:flag("feedbackUpload")?,ticket:opt("feedbackTicketId")?})
}

#[cfg(test)]
mod tests {
    use super::*;
    use yuanhub_application::changelog::{Action,Draft,Entry,Media};
    #[test]
    fn legacy_feedback_download_requires_private_media_and_matching_binding() {
        let mut d = row(&new_asset("actor","photo.jpg","image/jpeg",3,"jpg",true));
        d.remove("feedbackUpload");
        let old = asset(d.clone()).unwrap();
        assert!(old.feedback_readable("actor","ticket"));
        assert!(!old.feedback_path());
        assert!(!old.feedback_readable("other","ticket"));
        for feedback in [false,true] {
            let mut a = Asset {feedback,..old.clone()};
            assert_eq!(a.feedback_readable("actor","ticket"),!feedback);
            a.ticket = Some("ticket".into());
            assert!(a.feedback_readable("actor","ticket"));
            assert!(!a.feedback_readable("actor","other"));
        }
        let now = date(Time::UNIX_EPOCH);
        for change in [
            doc!{"privateStorage":false}, doc!{"storageBackend":"cos"}, doc!{"status":"pending"},
            doc!{"deletedAt":now}, doc!{"diagnosticEventId":"event"}, doc!{"diagnosticExpiresAt":now},
            doc!{"contributionRequestKey":"key"}, doc!{"contributionKind":"image"}, doc!{"contributionExpiresAt":now},
            doc!{"storagePath":"other.jpg"}, doc!{"storagePath":format!("{}.exe",old.id)},
            doc!{"_id":"invalid","storagePath":"invalid.jpg"},
        ] {
            let mut invalid = d.clone();
            invalid.extend(change);
            assert!(!asset(invalid).unwrap().feedback_readable("actor","ticket"));
        }
    }

    #[test]
    fn legacy_image_resolution_and_review() {
        let mut a = new_asset("a","a.jpg","image/jpeg",3,"jpg",false);
        a.id = "med_0123456789abcdef".into();
        a.path = format!("/media/{}.jpg",a.id);
        let mut d = row(&a);
        for k in ["kind","status","privateStorage","feedbackUpload"] { d.remove(k); }
        let old = asset(d).unwrap();
        assert_eq!(old.kind(),"IMAGE");
        let mut images = Images::default();
        images.0.insert(a.id.clone(),old);
        assert!(images.resolve("b",&a.id,false,"id").is_err());
        assert_eq!(images.resolve("b",&a.id,true,"id").unwrap(),a.path);
        let body = serde_json::json!({"type":"doc","content":[{"type":"image","attrs":{"src":"unused","media_id":a.id}}]});
        let draft = Draft {title:"t".into(),label:"v".into(),body,date:None,notify:None};
        let now = Time::UNIX_EPOCH;
        let mut e = Entry::create("id".into(),"a",now,draft,&images).unwrap();
        e.change("a",false,e.version,Action::Submit,now,&images).unwrap();
        e.change("b",false,e.version,Action::Approve,now,&images).unwrap();
        assert_eq!(e.published.unwrap().revision.body["content"][0]["attrs"]["src"],a.path);
        images.0.get_mut(&a.id).unwrap().private = true;
        assert!(images.resolve("a",&a.id,true,"id").is_err());
    }
}
