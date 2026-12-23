mod grants;
mod query;
mod tickets;
mod public;
mod reviews;
mod automation;
mod rows;
use crate::{admin::{MongoAdmin,LOGS,audit},auth::user_id,evidence::{date,code},media};
use async_trait::async_trait;
use chrono::{Duration,Utc};
use mongodb::{ClientSession,Collection,bson::{Bson,Document,doc,deserialize_from_document,serialize_to_document},
    options::ReturnDocument};
use serde_json::{Value,json};
use std::sync::Arc;
use yuanhub_application::{
    admin::{Grant,Names,Permission,SUPER,Store as AdminStore},consent,
    notification::{self as nt,Created},report::{*,access::{Category,GrantUpdate},projection::{Detail,Users,View}},
};
use rows::*;

const TICKETS: &str="feedback_tickets";
const EVENTS: &str="feedback_workflow_events";
const GRANTS: &str="feedback_access_grants";
const CATALOG: &str="feedback_category_catalog";
const SUPPORT: &str="feedback_supports";
const REVIEWS: &str="feedback_agent_reviews";
pub(crate) fn mongo(e: mongodb::error::Error) -> Error {
    if !e.contains_label("UnknownTransactionCommitResult") && (e.contains_label("TransientTransactionError") || code(&e)==Some(112)) {
        conflict("工单已变化，请刷新后重试")
    } else { Error::Storage }
}
fn admin_error(e: yuanhub_application::admin::Error) -> Error {
    match e { yuanhub_application::admin::Error::Business(c,m)=>err(c,m), _=>Error::Storage }
}

pub struct Directory {
    admin: Arc<MongoAdmin>,
    pub(crate) users: Collection<Document>,
}
impl Directory {
    pub async fn new(admin: Arc<MongoAdmin>,maa: &mongodb::Database,auto: bool) -> std::result::Result<Self,&'static str> {
        if auto { indexes(&admin).await.map_err(|_|"cannot initialize feedback indexes")?; }
        Ok(Self { admin, users:maa.collection("maa_user") })
    }
    pub(crate) async fn names(&self,ids: Names) -> Result<Users> {
        let mut users=Users::new();
        if ids.is_empty() { return Ok(users); }
        let mut cursor=self.users.find(doc!{"closure":{"$exists":false},"_id":{"$in":ids.iter().map(|v|user_id(v)).collect::<Vec<_>>()}})
            .projection(doc!{"userName":1}).await.map_err(storage)?;
        while cursor.advance().await.map_err(storage)? {
            let row=cursor.deserialize_current().map_err(storage)?;
            let id=key(&row)?;
            if ids.contains(&id) { users.insert(id,row.get_str("userName").map_err(storage)?.into()); }
        }
        let missing: Vec<_> = ids.iter().filter(|id| !users.contains_key(*id)).map(|id| user_id(id)).collect();
        if !missing.is_empty() {
            let mut closed = self.admin.collection("account_closures").find(doc!{"_id":{"$in":missing}}).await.map_err(storage)?;
            while closed.advance().await.map_err(storage)? {
                users.insert(key(&closed.deserialize_current().map_err(storage)?)?, "已注销用户".into());
            }
        }
        Ok(users)
    }
    async fn context(&self,tx: &mut ClientSession,user: &str) -> Result<Context> {
        let row=self.admin.collection(CATALOG).find_one(doc!{"_id":"feedback"}).session(&mut *tx).await.map_err(mongo)?;
        let version=row.as_ref().and_then(|d|d.get("version")).filter(|v|!matches!(v,Bson::Null))
            .map(|v|match v { Bson::Int64(n)=>Ok(*n),Bson::Int32(n)=>Ok(i64::from(*n)),_=>Err(Error::Storage) }).transpose()?;
        let list=access::catalog(row.map(|mut d|{
            let items=d.remove("categories").ok_or(Error::Storage)?;
            mongodb::bson::deserialize_from_bson(items).map_err(storage)
        }).transpose()?);
        let keys: Names=list.iter().map(|c|c.key.clone()).collect();
        if keys.len()!=list.len() { return Err(Error::Storage); }
        if !self.admin.active(user).await.map_err(storage)? { return Err(forbidden("用户未启用")); }
        let roles=self.admin.active_transaction_roles(tx,user).await.map_err(storage)?;
        let root=roles.contains(SUPER);
        let grant: Grant=self.admin.transaction_grant(tx,user).await.map_err(mongo)?
            .map(deserialize_from_document).transpose().map_err(storage)?.unwrap_or_default();
        let operators=if root { keys.clone() } else { grant.clone().effective_areas() };
        Ok(Context { list,keys,version,roles,viewer:Viewer { root,grant,operators } })
    }
}
struct Context { list: Vec<Category>, keys: Names, version: Option<i64>, roles: Names, viewer: Viewer }

pub struct Reports {
    pub directory: Arc<Directory>, pub media: Arc<media::Storage>, pub notices: Arc<dyn Notifications<ClientSession>>,
    pub consent: Arc<consent::Service>, pub base: String, pub external: bool,
}
struct Work<'a> {
    app: &'a Reports, user: &'a str, tx: ClientSession, ctx: Context, created: Vec<Created>,
}
impl Reports {
    pub(crate) async fn require_diagnostics(&self,user:&str)->Result<()> {
        let w=self.begin(user).await?;
        if !w.ctx.viewer.operators.contains("MAAYUAN"){return Err(forbidden("没有 MaaYuan 诊断的查看权限"));}
        w.commit().await
    }
    async fn begin<'a>(&'a self,user: &'a str) -> Result<Work<'a>> {
        let mut tx=self.directory.admin.db.client().start_session().await.map_err(storage)?;
        tx.start_transaction().await.map_err(storage)?;
        let ctx=self.directory.context(&mut tx,user).await?;
        Ok(Work {app:self,user,tx,ctx,created:Vec::new()})
    }
}
impl Work<'_> {
    fn collection(&self,name: &str) -> Collection<Document> { self.app.directory.admin.collection(name) }
    fn cross_user(&self) -> Result<()> {
        if self.app.consent.visible { Ok(()) } else { Err(Error::Disabled("crossUserVisibility")) }
    }
    async fn commit(mut self) -> Result<()> {
        self.tx.commit_transaction().await.map_err(mongo)?;
        for event in self.created { self.app.notices.publish(event); }
        Ok(())
    }
    async fn run(&mut self,c: Command) -> Result<Value> {
        match c {
            Command::Access => Ok(self.access()),
            Command::Grants => self.grants().await,
            Command::Candidates(q,page,size)=>self.candidates(&q,page,size).await,
            Command::Update(id,req)=>self.grant(&id,Some(*req),None).await,
            Command::Delete(id,expected)=>self.grant(&id,None,expected).await,
            Command::Category(change)=>self.category(change).await,
            Command::List(q)=>self.list(q,false).await,
            Command::Summary=>self.summary().await,
            Command::Products=>self.products().await,
            Command::Detail(id,admin)=>self.detail(&id,if admin { Detail::Management } else { Detail::Report }).await,
            Command::Read(id,message)=>self.read(&id,&message).await,
            Command::Events(id)=>self.events(&id).await,
            Command::Create(input)=>self.create(input).await,
            Command::Append(id,input)=>self.append(&id,input).await,
            Command::Status(id,input)=>self.status(&id,input).await,
            Command::Change(id,change)=>self.change(&id,change).await,
            Command::Versions=>self.versions().await,
        }
    }
}
#[async_trait]
impl Store for Reports {
    async fn execute(&self,user: &str,command: Command) -> Result<Value> {
        let reload=match &command {
            Command::Change(id,change)=>Some((id.clone(),matches!(change,Workflow::Park(..)|Workflow::Unpark))),
            _=>None,
        };
        let invalidate=match &command { Command::Update(id,_)|Command::Delete(id,_)=>Some(id.clone()), _=>None };
        let mut w=self.begin(user).await?;
        let out=w.run(command).await?;
        let committed=w.commit().await;
        if let Some(id)=invalidate { self.directory.admin.invalidate_grant(&id); }
        committed?;
        if let Some((id,parking))=reload {
            let mut w=self.begin(user).await?;
            let detail=w.detail(&id,Detail::AfterChange {parking}).await?;
            w.commit().await?;
            return Ok(detail);
        }
        Ok(out)
    }
    async fn download(&self,user: &str,id: &str,media: &str) -> Result<Download> {
        self.attachment_bytes(user,id,media,None).await
    }
}
impl Reports {
    async fn attachment_bytes(&self,user:&str,id:&str,media:&str,principal:Option<&Principal>)->Result<Download>{
        let mut w=self.begin(user).await?;
        let ticket=w.ticket(id).await?;
        if let Some(auth)=principal {w.automation_access(&ticket,auth)?;}else{w.viewable(&ticket)?;}
        let (author,image)=ticket.reference(media)?;
        let mut assets=media::images(&self.directory.admin,&mut w.tx,vec![media.into()]).await.map_err(storage)?;
        let a=assets.0.remove(media).ok_or_else(missing)?;
        if a.owner!=author || image!=(a.kind()=="IMAGE") || a.deleted.is_some() || a.status!="ready"
            || a.contribution_key.is_some() || a.contribution_kind.is_some() || a.contribution_expires.is_some() {
            return Err(missing());
        }
        w.commit().await?;
        let bytes=if let Some(event)=a.diagnostic.as_deref() {
            if !ticket.diagnostic() || id!=format!("rpt_diag_{event}") ||
                (a.mime!="application/json" && ticket.created_at<=Utc::now()-Duration::days(30)) { return Err(missing()); }
            self.media.report_diagnostic(&a,author,event).await
        } else {
            if a.diagnostic_expires.is_some() { return Err(missing()); }
            self.media.feedback_bytes(&a,author,id).await
        }.map_err(|e|match e {
            yuanhub_application::media::Error::Status(c,m) if principal.is_some() =>
                Error::External(c as u16,if c==404 {"feedback_attachment_not_found"}else{"integration_request_failed"},m),
            e=>media_error(e),
        })?;
        Ok(Download {bytes,mime:a.mime,name:a.name})
    }
}
fn media_error(e: yuanhub_application::media::Error) -> Error {
    match e { yuanhub_application::media::Error::Status(c,m)=>err(c,m), _=>Error::Storage }
}

#[async_trait]
impl nt::FeedbackCards<ClientSession> for Directory {
    async fn visible(&self,tx: &mut ClientSession,user: &str,rows: &[nt::Notification]) -> nt::Result<nt::Cards> {
        self.cards(tx,user,rows).await.map_err(|_|nt::Error::Storage)
    }
}
impl Directory {
    async fn cards(&self,tx: &mut ClientSession,user: &str,rows: &[nt::Notification]) -> Result<nt::Cards> {
        let mut cards=nt::Cards::default();
        let refs=rows.iter().filter(|n|n.user_id==user && n.ref_type=="FEEDBACK" && !n.ref_id.starts_with("rpt_diag_"))
            .map(|n|n.ref_id.clone()).collect::<Vec<_>>();
        if refs.is_empty() { return Ok(cards); }
        let ctx=self.context(tx,user).await?;
        let mut ids=Names::new();
        let mut tickets=vec![];
        let mut cursor=self.admin.collection(TICKETS).find(doc!{"_id":{"$in":refs},"source":{"$ne":DIAGNOSTIC}})
            .projection(doc!{"type":1,"category":1,"area":1,"workArea":1,"content":1,"reporterUserId":1,"status":1,
                "closedAt":1,"createdAt":1}).session(&mut *tx).await.map_err(mongo)?;
        while let Some(row)=cursor.next(&mut *tx).await {
            let t=decode(row.map_err(mongo)?)?;
            if !t.retained(Utc::now()) { cards.expired.insert(t.id); continue; }
            ids.insert(t.reporter_user_id.clone());
            tickets.push(t);
        }
        ids.extend(rows.iter().flat_map(|n|n.events.iter().filter_map(|e|e.actor_user_id.clone())));
        let names=self.names(ids).await?;
        for t in tickets {
            let board=t.board();
            let card=||nt::FeedbackCard {
                summary:t.content.split(['\r','\n']).map(str::trim).find(|s|!s.is_empty()).map(|s|take(s,200)),
                product:t.product(&ctx.keys).into(),category_label:ctx.list.iter().find(|c|c.key==board).map(|c|c.label.clone()),
                reporter_name:names.get(&t.reporter_user_id).cloned(),status:t.status.clone(),
                actors:rows.iter().filter(|n|n.ref_id==t.id).flat_map(|n|n.events.iter()).filter_map(|e|{
                    let id=e.actor_user_id.as_ref()?;
                    Some((id.clone(),names.get(id)?.clone()))
                }).collect(),
            };
            if ctx.viewer.can_manage(&board) { cards.manage.insert(t.id.clone(),card()); }
            if t.reporter_user_id==user { cards.personal.insert(t.id.clone(),card()); }
        }
        Ok(cards)
    }
}
