use super::*;
use crate::{accounts::code_key, admin::MongoAdmin, auth::MongoIdentity, config::Properties,
    mail::Sender, media, store::Stores};
use mongodb::Client;
use uuid::Uuid;
use yuanhub_application::{account::digest, admin::Store as _, auth::{Auth, Jwt},
    consent::Policy, documents::Catalog, user::Registration};

#[test]
fn closure_rejects_bad_types_and_empty_ownership() {
    assert!(owned("userId", "  ").is_err());
    assert!(state(&doc!{}).unwrap().is_none());
    for malformed in [doc!{"closure":null},doc!{"closure":{"state":"COOLING","deadline":1}},
        doc!{"closure":{"state":"CLOSING","deadline":date(Utc::now()),"requestedAt":date(Utc::now()),"revoked":true}}] {
        assert!(state(&malformed).is_err());
    }
}

const PASSWORD: &str = "test-password";

async fn register(app: &Lifecycle, address: &str) -> User {
    app.service.send_registration(address.into(), None).await.unwrap();
    let code = delivered(app,address,Purpose::Register,None).await;
    app.service.register(Registration{email:address.into(),name:"player".into(),password:PASSWORD.into(),token:code},None)
        .await.unwrap()
}

async fn delivered(app: &Lifecycle, address: &str, purpose: Purpose, user: Option<String>) -> String {
    app.users.drain_mail().await;
    let key = code_key(address,purpose,user);
    let value = redis::cmd("GET").arg(key).query_async::<String>(&mut app.users.identity.redis.clone()).await.unwrap();
    value.strip_prefix("5:").unwrap().to_owned()
}

async fn lifecycle(stores: Stores) {
    let temp = tempfile::tempdir_in(concat!(env!("CARGO_MANIFEST_DIR"),"/../target")).unwrap();
    let dir = temp.path().to_string_lossy();
    let config = Properties::build(&Default::default(),[
        ("debug.email.no-send".into(),"true".into()),
        ("share.media.dir".into(),format!("{dir}/public")),
        ("share.media.private-dir".into(),format!("{dir}/private")),
        ("share.media.cos.enabled".into(),"false".into()),
    ].into(), |_| Ok(None)).unwrap();
    let identity = Arc::new(MongoIdentity::new(&stores).unwrap());
    let admin = Arc::new(MongoAdmin::new(&stores,0));
    let users = Arc::new(MongoAccounts::new(identity.clone(),stores.maa.clone(),Sender::new(&config).unwrap(),600,true).await.unwrap());
    let auth = Arc::new(Auth::new(identity.clone(),Jwt::new("test-only").unwrap(),3600,7200).unwrap());
    let mut app = Lifecycle {
        service:Arc::new(Service {auth:auth.clone(),policy:Policy::new(Catalog::default(),"test-only").unwrap(),
            store:users.clone(),visible:true}),
        hub:Arc::new(Hub::new(&stores.hub,true).await.unwrap()),
        media:Arc::new(Storage::new(admin.clone(),media::Config::load(&config).unwrap(),false).await.unwrap()),
        users,accounts:Arc::default(),notifications:Arc::default(),
    };
    let address = format!("{}@example.com",Uuid::new_v4().simple());
    let user = register(&app,&address).await;
    let id = &user.id;
    let key = doc!{"_id":user_id(id)};
    let old = auth.login(&address,PASSWORD.into()).await.unwrap();
    for table in ["admin_role_bindings","feedback_access_grants"] {
        app.hub.rows(table).insert_one(key.clone()).await.unwrap();
        assert_eq!(app.overview(id).await.unwrap()["blocked_reason"],"admin_role");
        assert!(matches!(app.apply(&user,PASSWORD.into(),"unused".into()).await,Err(ClosureError::Admin)));
        app.hub.rows(table).delete_one(key.clone()).await.unwrap();
    }
    let now = date(Utc::now());
    let profile = doc!{"userId":id,"accountId":"same","name":"main","game":"代号鸢","createdAt":now,
        "updatedAt":now,"shareToken":"old-share","shareScopes":["operator"]};
    let profiles = app.hub.rows("sub_accounts");
    profiles.insert_one(profile).await.unwrap();
    let other = doc!{"_id":"other","userId":"other","accountId":"same","name":"main","game":"代号鸢",
        "createdAt":now,"updatedAt":now,"shareToken":"other-share"};
    profiles.insert_one(other.clone()).await.unwrap();
    for (table,field) in TOKENS {
        app.hub.rows(table).insert_one(doc!{(field):id,"enabled":true}).await.unwrap();
        app.hub.rows(table).insert_one(doc!{"_id":"other",(field):"other","enabled":true}).await.unwrap();
    }
    let before = app.overview(id).await.unwrap();
    assert_eq!(before["share_count"],1);
    assert_eq!(before["connection_count"],3);
    let mut stream = app.notifications.subscribe(id).unwrap();
    let no_template = crate::mail::tests::ses_config(&[]);
    let disabled = MongoAccounts::new(app.users.identity.clone(),stores.maa.clone(),
        Sender::new(&no_template).unwrap(),600,false).await.unwrap();
    let normal = std::mem::replace(&mut app.users, Arc::new(disabled));
    assert!(matches!(app.code(id).await, Err(ClosureError::MailUnavailable)));
    app.users = normal;
    // A missing SES template must not consume the 60-second reservation.
    app.code(id).await.unwrap();
    assert!(app.code(id).await.is_err());
    let code = delivered(&app,&address,Purpose::Closure,Some(id.clone())).await;
    let mut granting = app.hub.db.client().start_session().await.unwrap();
    granting.start_transaction().await.unwrap();
    guard_access(&app.hub.db,&mut granting,id).await.unwrap();
    assert!(app.apply(&user,PASSWORD.into(),code.clone()).await.is_err());
    granting.abort_transaction().await.unwrap();
    assert!(app.apply(&user,"wrong".into(),code.clone()).await.is_err());
    let result = app.apply(&user,PASSWORD.into(),code).await.unwrap();
    assert_eq!(result["state"],"cooling");
    assert!(stream.recv().await.is_none());
    assert!(auth.authenticate(&old.access.value).await.is_err());
    assert!(auth.refresh(&old.refresh.value).await.is_err());
    let cool = auth.login(&address,PASSWORD.into()).await.unwrap();
    let refreshed = auth.refresh(&cool.refresh.value).await.unwrap();
    assert!(refreshed.user.closure_deadline.is_some());
    assert!(auth.authenticate(&refreshed.access.value).await.unwrap().user().closure_deadline.is_some());
    assert!(!admin.active(id).await.unwrap());
    assert!(admin.queue_eligible(id).await.unwrap());
    assert_eq!(app.hub.rows("account_closure_guards").count_documents(doc!{}).await.unwrap(),0);
    assert!(app.users.profile(id).await.unwrap().is_none());
    assert!(app.users.search("player",0,10).await.unwrap().is_empty());
    assert!(app.hub.shared("old-share").await.unwrap().is_none());
    assert!(app.hub.retired(&digest("old-share")).await.unwrap());
    assert!(app.claim(id).await.unwrap().is_none());
    assert_eq!(app.cancel(id).await.unwrap()["state"],"open");
    assert_eq!(app.cancel(id).await.unwrap()["state"],"open");
    assert!(admin.active(id).await.unwrap());
    for (table,field) in TOKENS {
        assert_eq!(app.hub.rows(table).count_documents(doc!{}).await.unwrap(),1);
        assert!(app.hub.rows(table).find_one(doc!{"_id":"other",(field):"other","enabled":true}).await.unwrap().is_some());
    }
    assert_eq!(app.overview(id).await.unwrap()["share_count"],0);
    // Move only the isolated test row beyond its deadline. Both schedulers race cancellation.
    let past = Utc::now()-TimeDelta::seconds(2);
    let closure = doc!{"state":"COOLING","requestedAt":date(past-PERIOD),"deadline":date(past),"revoked":false};
    app.identities().update_one(key.clone(),doc!{"$set":{"closure":closure}}).await.unwrap();
    app.sweep(true).await;
    assert!(app.identities().find_one(doc!{"_id":user_id(id),"closure.state":"COOLING","closure.revoked":true})
        .await.unwrap().is_some());
    assert!(auth.login(&address,PASSWORD.into()).await.is_err());
    assert!(auth.refresh(&refreshed.refresh.value).await.is_err());
    let (cancel, claimed, second) = tokio::join!(app.cancel(id),app.claim(id),app.claim(id));
    assert!(cancel.is_err());
    assert_ne!(claimed.unwrap().is_some(),second.unwrap().is_some());
    for table in ["battle_drafts","operator_current","notifications"] {
        app.hub.rows(table).insert_many([doc!{"userId":id,"accountId":"same"},other.clone(),
            doc!{"userId":[id,"other"],"accountId":"same"}]).await.unwrap();
    }
    let campaign = app.hub.rows("operator_panel_contribution");
    campaign.insert_one(doc!{"_id":"campaign","version":1_i64,"confirmations":{
        "a":{"ownerUserId":id,"submissionId":"mine","at":now},"b":{"ownerUserId":"other","at":now}}}).await.unwrap();
    let ticket = doc!{"_id":"ticket","reporterUserId":id,"assigneeUserId":"other","status":"OPEN"};
    app.hub.rows("feedback_tickets").insert_one(ticket.clone()).await.unwrap();
    let pairs = app.hub.rows("recruitment_sync_pairs");
    pairs.insert_one(doc!{"_id":"pair","userId":id,"accountId":"same"}).await.unwrap();
    let bases = app.hub.rows("recruitment_sync_bases");
    bases.insert_many([doc!{"pairId":"pair"},doc!{"pairId":"pair","userId":"other"}]).await.unwrap();
    let mut beta = yuanhub_application::beta::Campaign::local("beta", Utc::now());
    beta.granted_count = 1;
    let activity = app.hub.rows("hub_beta_campaign");
    activity.insert_one(crate::beta_rows::campaign_row(&beta).unwrap()).await.unwrap();
    app.hub.rows("hub_beta_enrollments").insert_one(doc!{"_id":"seat","userId":id,"campaignId":"beta",
        "status":"ACTIVE","slotPool":"PUBLIC","shareSnapshotEligible":false,"queueSequence":1_i64,
        "joinedAt":now,"acceptedRulesVersion":"v1"}).await.unwrap();
    let media = app.hub.rows("hub_media");
    let upload = yuanhub_application::media::new_asset(id,"test.txt","text/plain",4,"txt",true);
    let root = temp.path().join("private");
    std::fs::create_dir(&root).unwrap();
    let file = root.join(&upload.path);
    std::fs::write(&file,b"test").unwrap();
    media.insert_one(media::rows::row(&upload)).await.unwrap();
    let submissions = app.hub.rows("operator_panel_contribution_submission");
    submissions.insert_one(doc!{"_id":"mine","ownerUserId":id,"status":"accepted","mediaIds":["secret"],
        "reviewedCultivation":{"level":10},"reason":"note"}).await.unwrap();
    let detail = crate::catalogs::attributed_submission("mine");
    assert!(submissions.find_one(detail.clone()).await.unwrap().is_some());
    media.insert_one(doc!{"_id":"broken","ownerUserId":id}).await.unwrap();
    let expire = doc!{"$set":{"closure.leaseUntil":date(past)}};
    app.identities().update_one(key.clone(),expire.clone()).await.unwrap();
    app.sweep(false).await;
    assert!(app.identities().find_one(key.clone()).await.unwrap().is_some());
    assert!(profiles.find_one(doc!{"userId":id}).await.unwrap().is_none());
    media.delete_one(doc!{"_id":"broken","ownerUserId":id}).await.unwrap();
    app.identities().update_one(key.clone(),expire).await.unwrap();
    app.sweep(false).await;
    assert!(app.identities().find_one(key.clone()).await.unwrap().is_none());
    assert_eq!(app.hub.rows("account_closures").find_one(key.clone()).await.unwrap().unwrap().len(),3);
    assert!(!file.exists());
    assert_eq!(bases.count_documents(doc!{}).await.unwrap(),1);
    assert!(bases.find_one(doc!{"userId":"other"}).await.unwrap().is_some());
    assert!(submissions.find_one(detail).await.unwrap().is_none());
    assert_eq!(submissions.find_one(doc!{}).await.unwrap().unwrap(),
        doc!{"_id":"mine","status":"accepted","reviewedCultivation":{"level":10}});
    assert_eq!(activity.find_one(doc!{}).await.unwrap().unwrap().get_i32("grantedCount").unwrap(),0);
    let directory = crate::report::Directory::new(admin,&stores.maa,false).await.unwrap();
    let names = directory.names([id.clone()].into()).await.ok().unwrap();
    assert_eq!(names.get(id).map(String::as_str),Some("已注销用户"));
    assert_eq!(app.hub.rows("feedback_tickets").find_one(doc!{}).await.unwrap(),Some(ticket));
    let map = campaign.find_one(doc!{}).await.unwrap().unwrap();
    let values = map.get_document("confirmations").unwrap();
    assert_eq!(values.get_document("a").unwrap(),&doc!{"submissionId":"mine","at":now});
    assert_eq!(values.get_document("b").unwrap(),&doc!{"ownerUserId":"other","at":now});
    for table in ["battle_drafts","operator_current","notifications","sub_accounts"] {
        assert_eq!(app.hub.rows(table).find_one(doc!{"_id":"other"}).await.unwrap(),Some(other.clone()));
        assert_eq!(app.hub.rows(table).count_documents(doc!{}).await.unwrap(),if table=="sub_accounts"{1}else{2});
    }
    // The registration throttle is intentionally still live, issue a fresh isolated registration code directly.
    app.users.deliver(address.clone(),Purpose::Register,None);
    let token = delivered(&app,&address,Purpose::Register,None).await;
    let new = app.service.register(Registration{email:address,name:"player".into(),password:PASSWORD.into(),token},None).await.unwrap();
    assert_ne!(&new.id,id);
    assert_eq!(app.overview(&new.id).await.unwrap()["accounts"],json!([]));
    assert!(auth.authenticate(&refreshed.access.value).await.is_err());
    assert!(app.hub.shared("old-share").await.unwrap().is_none());
}

#[tokio::test]
#[ignore = "requires local Mongo replica set and Redis"]
async fn closure_isolated_lifecycle() {
    let client = Client::with_uri_str("mongodb://127.0.0.1:27017/?directConnection=true&serverSelectionTimeoutMS=3000").await.unwrap();
    let prefix = format!("parity_{}_closure",Uuid::new_v4().simple());
    let maa = client.database(&format!("{prefix}_maa"));
    let hub = client.database(&format!("{prefix}_hub"));
    let hello = maa.run_command(doc!{"hello":1}).await.unwrap();
    assert!(hello.contains_key("setName") && hello.get_bool("isWritablePrimary").ok()==Some(true), "local transactions unavailable");
    let redis = redis::Client::open("redis://127.0.0.1:6379/").unwrap().get_connection_manager().await.unwrap();
    let result = tokio::spawn(lifecycle(Stores{maa:maa.clone(),hub:hub.clone(),redis})).await;
    let (a,b) = tokio::join!(maa.drop().into_future(),hub.drop().into_future());
    a.unwrap();
    b.unwrap();
    result.unwrap();
}
