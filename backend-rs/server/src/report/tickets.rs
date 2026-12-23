use super::*;
use yuanhub_application::media::Asset;

const REFRESH: &str="工单已更新，请重新打开详情后重试";
impl Work<'_> {
    pub(super) async fn ticket(&mut self,id: &str) -> Result<Ticket> {
        let row=self.collection(TICKETS).find_one(doc!{"_id":id}).session(&mut self.tx).await.map_err(mongo)?
            .ok_or_else(||err(404,format!("工单不存在: {id}")))?;
        let t=decode(row)?;
        if !t.retained(Utc::now()) { return Err(err(404,"工单已过保留期")); }
        Ok(t)
    }
    pub(super) fn viewable(&self,t: &Ticket) -> Result<()> {
        if t.reporter_user_id==self.user || self.ctx.viewer.can_manage(&t.board()) { Ok(()) }
        else { Err(forbidden("没有该反馈模块的查看权限")) }
    }
    pub(super) async fn save(&mut self,filter: Document,update: Document,failure: &str) -> Result<Ticket> {
        let d=self.collection(TICKETS).find_one_and_update(filter,update).return_document(ReturnDocument::After)
            .session(&mut self.tx).await.map_err(mongo)?.ok_or_else(||conflict(failure))?;
        decode(d)
    }
    pub(super) async fn event(&mut self,id: &str,action: &str,note: &str) -> Result<()> {
        self.collection(EVENTS).insert_one(doc!{"ticketId":id,"action":action,"actorUserId":self.user,
            "note":note,"createdAt":date(Utc::now()),"_class":"com.lhs.share.hub.repository.entity.FeedbackWorkflowEvent"})
            .session(&mut self.tx).await.map_err(mongo)?;
        Ok(())
    }
    pub(super) async fn events(&mut self,id: &str) -> Result<Value> {
        let t=self.ticket(id).await?;
        if !self.ctx.viewer.can_manage(&t.board()) { return Err(forbidden("无权查看内部记录")); }
        let mut rows=self.collection(EVENTS).find(doc!{"ticketId":id}).sort(doc!{"createdAt":1}).session(&mut self.tx).await.map_err(mongo)?;
        let mut out=vec![];
        while let Some(row)=rows.next(&mut self.tx).await {
            let row=row.map_err(mongo)?;
            out.push(json!({"id":key(&row)?,"ticket_id":id,"action":row.get_str("action").map_err(storage)?,
                "actor_user_id":row.get_str("actorUserId").map_err(storage)?,"note":row.get_str("note").map_err(storage)?,
                "created_at":instant(&row,"createdAt")?}));
        }
        Ok(Value::Array(out))
    }
    pub(super) async fn recipients(&mut self,area: &str,initial: bool) -> Result<Names> {
        let filter=if initial {doc!{"$or":[{"receiveAreas":area},{"operatorAreas":area}]}}
            else {doc!{"$or":[{"operatorAreas":area},{"ownerAreas":area}]}};
        let mut cursor=self.collection(GRANTS).find(filter).session(&mut self.tx).await.map_err(mongo)?;
        let mut out=Names::new();
        while let Some(d)=cursor.next(&mut self.tx).await {
            let row=d.map_err(mongo)?;
            let id=key(&row)?;
            let g: Grant=deserialize_from_document(row).map_err(storage)?;
            let matches=if initial {g.notices().contains(area)} else {g.effective_areas().contains(area)};
            if matches && self.app.directory.admin.active(&id).await.map_err(storage)? { out.insert(id); }
        }
        if !initial {
            let mut cursor=self.collection("admin_role_bindings").find(doc!{"roles":SUPER}).session(&mut self.tx).await.map_err(mongo)?;
            while let Some(d)=cursor.next(&mut self.tx).await {
                let id=key(&d.map_err(mongo)?)?;
                if self.app.directory.admin.active_transaction_roles(&mut self.tx,&id).await.map_err(storage)?.contains(SUPER) { out.insert(id); }
            }
        }
        Ok(out)
    }
    pub(super) async fn notify(&mut self,n: Notice<'_>) -> Result<()> {
        self.created.push(self.app.notices.merge(&mut self.tx,n).await?);
        Ok(())
    }
    pub(super) async fn clear(&mut self,id: &str,through: Option<i32>) -> Result<()> {
        self.app.notices.clear(&mut self.tx,id,through).await
    }
    async fn advance(&mut self,id: &str,index: i32) -> Result<()> {
        let result=self.collection(TICKETS).update_one(doc!{"_id":id},doc!{"$max":{"teamReadReporterIndex":index}})
            .session(&mut self.tx).await.map_err(mongo)?;
        if result.matched_count!=1 { return Err(conflict("工单已变化，请刷新")); }
        if index>=0 { self.clear(id,Some(index)).await?; }
        Ok(())
    }
    pub(super) async fn read(&mut self,id: &str,message: &str) -> Result<Value> {
        let t=self.ticket(id).await?;
        if !self.ctx.viewer.can_manage(&t.board()) { return Err(forbidden("无权标记已读")); }
        let index=t.messages.iter().rposition(|m|m.id==message && m.sender_kind=="REPORTER")
            .ok_or_else(||bad("用户消息不存在"))?;
        self.advance(id,index as i32).await?;
        Ok(json!({}))
    }
    async fn response(&self,t: &Ticket,admin: bool,parking: bool,product: bool) -> Result<Value> {
        if admin && !self.ctx.viewer.can_manage(&t.board()) { return Err(forbidden("没有后台查看权限")); }
        let mut ids: Names=t.messages.iter().map(|m|m.author_user_id.clone()).collect();
        ids.insert(t.reporter_user_id.clone());
        ids.extend(t.handler_user_id.clone());
        if parking && let Some(p)=&t.parking { ids.insert(p.by.clone()); }
        let names=self.app.directory.names(ids).await?;
        Ok(View {user:self.user,names:&names,keys:&self.ctx.keys,base:&self.app.base}.detail(t,admin,parking,product))
    }
    pub(super) async fn detail(&mut self,id: &str,mode: Detail) -> Result<Value> {
        let admin=mode.admin();
        let mut t=self.ticket(id).await?;
        self.viewable(&t)?;
        let show=admin || t.reporter_user_id!=self.user;
        let mut first=None;
        if show {
            if !self.ctx.viewer.can_manage(&t.board()) { return Err(forbidden("没有后台查看权限")); }
            if admin && t.active() && let Some(i)=t.team_read_reporter_index {
                first=t.messages.iter().enumerate().find(|(j,m)|(*j as i32)>i && m.sender_kind=="REPORTER")
                    .map(|(_,m)|m.id.clone());
            }
            let index=t.last();
            self.advance(id,index).await?;
            t.team_read_reporter_index=Some(t.team_read_reporter_index.unwrap_or(-1).max(index));
        }
        let mut out=self.response(&t,show,mode.parking(),mode==Detail::Management).await?;
        out["first_unread_message_id"]=json!(first);
        if show && t.merged_count>0 {
            let mut cursor=self.collection(TICKETS).find(doc!{"mergedIntoId":id}).session(&mut self.tx).await.map_err(mongo)?;
            let mut ids=vec![];
            while let Some(row)=cursor.next(&mut self.tx).await {
                let source=decode(row.map_err(mongo)?)?;
                if source.retained(Utc::now()) { ids.push(source.id); }
            }
            out["merged_source_ids"]=json!(ids);
        }
        if mode==Detail::Management {
            let mut email=None;
            if mode.email(self.ctx.viewer.root) {
                let reporter=&t.reporter_user_id;
                if let Some(d)=self.app.directory.users.find_one(doc!{"_id":user_id(reporter),"closure":{"$exists":false}})
                    .projection(doc!{"email":1}).await.map_err(storage)? && key(&d)?==*reporter {
                    email=d.get_str("email").ok().filter(|v|!v.trim().is_empty()).map(String::from);
                }
            }
            out["reporter_email"]=json!(email);
        }
        Ok(out)
    }
    async fn assets(&mut self,ids: Vec<String>) -> Result<Vec<Asset>> {
        if ids.len()>10 { return Err(bad("附件数量超过上限(10 个)")); }
        if ids.iter().collect::<std::collections::HashSet<_>>().len()!=ids.len() { return Err(bad("媒体 ID 不能重复")); }
        let mut found=media::images(&self.app.directory.admin,&mut self.tx,ids.clone()).await.map_err(storage)?.0;
        let mut assets=vec![];
        let mut missing=vec![];
        for id in ids {
            let Some(a)=found.remove(&id) else {missing.push(id);continue;};
            if a.diagnostic.is_some() { return Err(bad("诊断附件不能绑定到其他工单")); }
            if a.owner!=self.user { return Err(forbidden(format!("媒体 {id} 不属于当前用户"))); }
            if a.deleted.is_some() { return Err(bad(format!("媒体 {id} 已被删除"))); }
            if a.status!="ready" || a.diagnostic_expires.is_some() || a.contribution_key.is_some()
                || a.contribution_kind.is_some() || a.contribution_expires.is_some() || !matches!(a.kind(),"IMAGE"|"FILE") {
                return Err(bad("该附件无法用于反馈，请重新上传"));
            }
            if !a.private && a.kind()=="IMAGE" { return Err(bad("这张图原来是公开的，请重新上传为私密附件。")); }
            if !a.feedback_path() { return Err(bad("附件已失效或已使用，请重新上传")); }
            assets.push(a);
        }
        if !missing.is_empty() { return Err(bad(format!("媒体不存在: [{}]",missing.join(", ")))); }
        Ok(assets)
    }
    pub(super) async fn create(&mut self,input: Create) -> Result<Value> {
        let (ty,area)=normalize(&input.ty,input.category.as_deref(),input.area.as_deref(),&self.ctx.keys)?;
        let title=clean(input.title.as_deref());
        let public=input.public_consent && self.app.consent.visible;
        if public && title.is_none() { return Err(bad("允许发布到反馈广场时请填写标题")); }
        let assets=self.assets(input.media_ids).await?;
        let id=format!("rpt_{:016x}",rand::random::<u64>());
        if input.client_info_consent { self.app.consent.require_account(self.user,Some("feedbackDevice")).await.map_err(Error::Consent)?; }
        self.app.media.bind_feedback(&mut self.tx,self.user,&id,&assets).await.map_err(media_error)?;
        let now=Utc::now();
        let msg=message(self.user,Actor::Reporter,&input.content,&assets,now);
        let mut row=doc!{"_id":&id,"type":ty,"category":&area,"area":&area,"workArea":&area,"status":"OPEN",
            "teamReadReporterIndex":-1,"reporterUserId":self.user,"content":&input.content,"publicConsent":public,
            "visibility":"PRIVATE","supportCount":0,"mergedCount":0,"hasAdminReply":false,"lastMessageSender":"REPORTER",
            "clientInfoConsent":input.client_info_consent,"messages":[msg],"createdAt":date(now),"updatedAt":date(now),
            "_class":"com.lhs.share.hub.repository.entity.FeedbackTicket"};
        if let Some(v)=title { row.insert("title",v); }
        if input.client_info_consent {
            let mut device=doc!{};
            if let Some(s)=input.agent { device.insert("userAgent",s); }
            if let Some(s)=input.address { device.insert("ip",s); }
            row.insert("clientInfo",device);
            if let Some(d)=input.diagnostics {
                let mut data=doc!{};
                for (k,v) in [("productVersion",d.product_version),("frontendCommit",d.frontend_commit),("buildTime",d.build_time)] {
                    if let Some(v)=clean(v.as_deref()) { data.insert(k,v); }
                }
                if !data.is_empty() { row.insert("diagnostics",data); }
            }
        }
        self.collection(TICKETS).insert_one(&row).session(&mut self.tx).await.map_err(mongo)?;
        let t=decode(row)?;
        let label=self.ctx.list.iter().find(|c|c.key==area).map(|c|c.label.clone()).unwrap_or(area.clone());
        for user in self.recipients(&area,true).await? {
            if user==self.user { continue; }
            let ctx=self.app.directory.context(&mut self.tx,&user).await?;
            self.notify(Notice {user:&user,actor:self.user,ticket:&id,kind:"FEEDBACK_ASSIGNED",title:format!("{label} 有新反馈"),
                body:if ctx.viewer.can_manage(&area) {take(&t.content,100)} else {"收到一条新的反馈".into()},
                summary:None,event:None,index:Some(0)}).await?;
        }
        self.response(&t,false,false,false).await
    }

    pub(super) async fn append(&mut self,id: &str,input: Append) -> Result<Value> {
        let t=self.ticket(id).await?;
        let actor=Actor::resolve(input.actor_mode.as_deref(),t.reporter_user_id==self.user,self.ctx.viewer.can_manage(&t.board()))?;
        let saved=self.add_message(&t,actor,&input.content,input.media_ids).await?;
        self.response(&saved,actor==Actor::Admin,false,false).await
    }
    pub(super) async fn add_message(&mut self,t: &Ticket,actor: Actor,content: &str,ids: Vec<String>) -> Result<Ticket> {
        t.check_append(actor)?;
        let assets=self.assets(ids).await?;
        let id=&t.id;
        self.app.media.bind_feedback(&mut self.tx,self.user,id,&assets).await.map_err(media_error)?;
        let now=Utc::now();
        let mut fields=doc!{"lastMessageSender":actor.sender(),"updatedAt":date(now)};
        if actor==Actor::Admin { fields.extend(doc!{"hasAdminReply":true,"adminReply":take(content,200)}); }
        let msg=message(self.user,actor,content,&assets,now);
        let mut update=doc!{};
        if t.messages.is_empty() { fields.insert("messages",vec![msg]); }
        else { update.insert("$push",doc!{"messages":msg}); }
        update.insert("$set",fields);
        if actor==Actor::Admin || t.team_read_reporter_index.is_none() { update.insert("$max",doc!{"teamReadReporterIndex":t.last()}); }
        let unpark=actor==Actor::Reporter && t.parking.is_some();
        if unpark { update.insert("$unset",doc!{"parking":""}); }
        let saved=self.save(unchanged(t),update,REFRESH).await?;
        if actor==Actor::Reporter {
            if unpark { self.event(id,"UNPARK","玩家回复").await?; }
            for user in self.recipients(&saved.board(),false).await? {
                if user!=self.user {
                    self.notify(Notice {user:&user,actor:self.user,ticket:id,kind:"FEEDBACK_MESSAGE_FROM_REPORTER",
                        title:"反馈有新的用户追加消息".into(),body:format!("用户追加了反馈消息: \"{}\"",take(content,100)),
                        summary:Some(take(content,200)),event:None,index:Some(saved.last())}).await?;
                }
            }
        } else {
            self.clear(id,Some(t.last())).await?;
            self.notify(Notice {user:&t.reporter_user_id,actor:self.user,ticket:id,kind:"FEEDBACK_REPLY",
                title:"你的反馈有新回复".into(),body:format!("管理员回复了你的反馈: \"{}\"",take(content,100)),
                summary:Some(take(content,200)),event:None,index:None}).await?;
        }
        Ok(saved)
    }
    pub(super) async fn status(&mut self,id: &str,input: Status) -> Result<Value> {
        let t=self.ticket(id).await?;
        let actor=Actor::resolve(input.actor_mode.as_deref(),t.reporter_user_id==self.user,self.ctx.viewer.can_manage(&t.board()))?;
        let admin=actor==Actor::Admin;
        let next=upper(&input.status);
        t.check_status(actor,&next,input.reason.as_deref())?;
        if next==t.status { return self.response(&t,admin,false,false).await; }
        let now=Utc::now();
        let reason=clean(input.reason.as_deref()).filter(|_|next=="DISMISSED");
        let closed=if next=="OPEN" {None} else if t.status=="OPEN" {Some(now)} else {t.closed_at};
        let mut fields=doc!{"status":&next,"updatedAt":date(now),"closedAt":closed.map(date)};
        if admin { fields.extend(doc!{"handlerUserId":self.user,"handledAt":date(now)}); }
        let mut filter=unchanged(&t);
        if admin && next=="RESOLVED" && input.complete_public_feedback && t.public() {
            self.cross_user()?;
            filter.extend(doc!{"visibility":t.visibility.as_deref(),"publicStatus":t.public_status.as_deref(),
                "publicUpdatedAt":t.public_updated_at.map(date),"completedAt":t.completed_at.map(date)});
            fields.extend(doc!{"publicStatus":"COMPLETED","publicUpdatedAt":date(now),"completedAt":date(t.completed_at.unwrap_or(now))});
        }
        let mut update=doc!{"$unset":{"parking":""}};
        if let Some(text)=reason {
            fields.extend(doc!{"hasAdminReply":true,"adminReply":take(text,200),"lastMessageSender":"ADMIN"});
            update.insert("$max",doc!{"teamReadReporterIndex":t.last()});
            let msg=message(self.user,Actor::Admin,text,&[],now);
            if t.messages.is_empty() { fields.insert("messages",vec![msg]); }
            else { update.insert("$push",doc!{"messages":msg}); }
        }
        update.insert("$set",fields);
        let saved=self.save(filter,update,REFRESH).await?;
        if next!="OPEN" { self.clear(id,None).await?; }
        if t.parking.is_some() {
            self.event(id,"UNPARK",match next.as_str() {"RESOLVED"=>"工单结案","DISMISSED"=>"工单关闭",_=>"工单重新打开"}).await?;
        }
        if admin {
            if let Some(text)=reason { self.event(id,"DISMISS",text).await?; }
            let label=match next.as_str() {"RESOLVED"=>"已处理","DISMISSED"=>"已关闭",_=>"OPEN"};
            self.notify(Notice {user:&t.reporter_user_id,actor:self.user,ticket:id,kind:"FEEDBACK_STATUS_UPDATED",
                title:"你的反馈状态已更新".into(),body:format!("反馈摘要：{}\n管理员将你的反馈状态更新为: {label}",take(&t.content,100)),
                summary:Some(next),event:None,index:None}).await?;
        }
        self.response(&saved,admin,false,false).await
    }
}
