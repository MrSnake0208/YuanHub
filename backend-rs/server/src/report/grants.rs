use super::*;
use access::{visible,label,reorder};
use uuid::Uuid;

fn grant_conflict(e: mongodb::error::Error) -> Error {
    if e.contains_label("TransientTransactionError") || matches!(code(&e),Some(112|11000)) {
        conflict("授权正在被其他人修改，请刷新后重试")
    } else { Error::Storage }
}
fn snapshot(g: &Grant,scope: Option<&Names>) -> Document {
    let values=|s: &Names|visible(s,scope).into_iter().collect::<Vec<_>>();
    let mut d=doc!{"notificationAreas":values(&g.notices()),"operatorAreas":values(&g.operator_areas)};
    if scope.is_none() {
        d.extend(doc!{"receiveAreas":values(&g.receive_areas),"manageAreas":values(&g.manage_areas),
            "feedbackRoles":values(&g.feedback_roles),"ownerAreas":values(&g.owner_areas)});
    }
    d
}
fn option(c: &Category) -> Document { doc!{"feedbackCategoryLabel":&c.label,"feedbackCategoryHidden":c.hidden} }
fn category_doc(c: &Category) -> Document {
    let mut d=doc!{"key":&c.key,"label":&c.label,"hidden":c.hidden};
    if let Some(v)=&c.builtin_key { d.insert("builtinKey",v); }
    d
}
impl Work<'_> {
    pub(super) fn access(&self) -> Value {
        let viewer=&self.ctx.viewer;
        let g=&viewer.grant;
        let available=self.ctx.list.iter().filter(|c|c.available()).collect::<Vec<_>>();
        let manage=if viewer.root { &self.ctx.keys } else { &g.manage_areas };
        let roles=if g.feedback_roles.contains("OPERATOR") || !g.owner_areas.is_empty() {vec!["OPERATOR"]} else {vec![]};
        json!({"super_admin":viewer.root,"receive_areas":g.receive_areas,"manage_areas":manage,
            "available_areas":available,"feedback_roles":roles,"operator_areas":viewer.operators,
            "available_work_areas":available,"receive_categories":g.receive_areas,"manage_categories":manage,
            "available_categories":available,"owner_areas":g.owner_areas,"category_catalog":self.ctx.list})
    }
    async fn root(&mut self,user: &str) -> Result<bool> {
        Ok(self.app.directory.admin.active_transaction_roles(&mut self.tx,user).await.map_err(storage)?.contains(SUPER))
    }
    async fn grant_view(&mut self,id: &str,g: &Grant,row: &Document,scope: Option<&Names>) -> Result<Value> {
        let name=self.app.directory.names([id.into()].into()).await?.remove(id).unwrap_or("未知用户".into());
        let ops=visible(&g.operator_areas,scope);
        let receive=visible(&g.receive_areas,scope);
        let manage=visible(&g.manage_areas,scope);
        let roles=if g.feedback_roles.contains("OPERATOR") && (scope.is_none() || !ops.is_empty()) {vec!["OPERATOR"]} else {vec![]};
        let editable=scope.is_none() || (id!=self.user && !g.feedback_roles.contains("DEVELOPER") && !self.root(id).await?);
        let by=scope.is_none().then(||row.get_str("updatedBy").ok()).flatten();
        let at=scope.is_none().then(||instant(row,"updatedAt")).transpose()?;
        Ok(json!({"user_id":id,"user_name":name,"receive_areas":receive,"manage_areas":manage,
            "updated_by":by,"updated_at":at,"feedback_roles":roles,"operator_areas":ops,"receive_categories":receive,
            "manage_categories":manage,"owner_areas":visible(&g.owner_areas,scope),"revision":g.revision_for(scope),
            "editable":editable,"notification_areas":visible(&g.notices(),scope)}))
    }
    pub(super) async fn grants(&mut self) -> Result<Value> {
        let scope=self.ctx.viewer.scope()?.cloned();
        let filter=if let Some(s)=&scope {
            let a=doc!{"$in":s.iter().cloned().collect::<Vec<_>>()};
            doc!{"$or":[{"ownerAreas":a.clone()},{"receiveAreas":a.clone()},{"manageAreas":a.clone()},
                {"feedbackRoles":"OPERATOR","operatorAreas":a}]}
        } else { doc!{} };
        let mut cursor=self.collection(GRANTS).find(filter).session(&mut self.tx).await.map_err(mongo)?;
        let mut out=vec![];
        while let Some(row)=cursor.next(&mut self.tx).await {
            let d=row.map_err(mongo)?;
            let g: Grant=deserialize_from_document(d.clone()).map_err(storage)?;
            if scope.as_ref().is_some_and(|s|!g.has_in(s)) { continue; }
            out.push(self.grant_view(&key(&d)?,&g,&d,scope.as_ref()).await?);
        }
        out.sort_by(|a,b|a["user_name"].as_str().cmp(&b["user_name"].as_str()));
        Ok(Value::Array(out))
    }
    pub(super) async fn candidates(&mut self,q: &str,page: i32,size: i32) -> Result<Value> {
        let scoped=self.ctx.viewer.scope()?.is_some();
        let q=q.trim();
        if q.is_empty() { return Err(bad("搜索关键词不能为空")); }
        if page<1 { return Err(bad("page 必须大于等于 1")); }
        if !(1..=10).contains(&size) { return Err(bad("size 必须在 1..10 之间")); }
        if scoped && page!=1 { return Ok(json!([])); }
        let users=&self.app.directory.users;
        let mut fields=doc!{"userName":1,"status":1};
        if !scoped { fields.insert("email",1); }
        let candidate=|d: Document|->Result<Value>{
            let mut out=json!({"id":key(&d)?,"user_name":d.get_str("userName").map_err(storage)?,"activated":true});
            if !scoped { out["email"]=json!(d.get_str("email").map_err(storage)?); }
            Ok(out)
        };
        let escaped=regex::escape(q);
        if page==1 && (scoped || q.contains('@')) {
            let mut filter=doc!{"closure":{"$exists":false},"status":{"$gt":0}};
            if q.contains('@') { filter.insert("email",doc!{"$regex":format!("^{escaped}$"),"$options":"i"}); }
            else { filter.insert("_id",user_id(q)); }
            if let Some(row)=users.find_one(filter).projection(fields.clone()).await.map_err(storage)? {
                let id=key(&row)?;
                if scoped && (self.user==id || self.root(&id).await?) { return Ok(json!([])); }
                return Ok(json!([candidate(row)?]));
            }
            if scoped { return Ok(json!([])); }
        }
        let pattern=doc!{"$regex":escaped,"$options":"i"};
        let mut cursor=users.find(doc!{"closure":{"$exists":false},"status":{"$gte":1},"$or":[{"userName":pattern.clone()},{"email":pattern}]})
            .projection(fields).skip((page-1) as u64*size as u64).limit(size as i64).await.map_err(storage)?;
        let mut out=vec![];
        while cursor.advance().await.map_err(storage)? { out.push(candidate(cursor.deserialize_current().map_err(storage)?)?); }
        Ok(Value::Array(out))
    }
    pub(super) async fn grant(&mut self,id: &str,request: Option<GrantUpdate>,expected: Option<String>) -> Result<Value> {
        let admin=&self.app.directory.admin;
        if let Some(req)=&request {
            let owned=self.ctx.viewer.scope()?.cloned();
            req.authorize(owned.as_ref(),self.user==id || self.root(id).await?)?;
            crate::closure::guard_access(&admin.db,&mut self.tx,id).await.map_err(storage)?;
            if !admin.active(id).await.map_err(storage)? {
                if self.app.directory.names([id.into()].into()).await?.is_empty() { return Err(err(404,format!("用户不存在: {id}"))); }
                return Err(bad("只能为已激活用户配置反馈权限"));
            }
        } else { Permission::FeedbackAccess.require(&self.ctx.roles).map_err(admin_error)?; }
        let row=admin.transaction_grant(&mut self.tx,id).await.map_err(grant_conflict)?;
        let before: Option<Grant>=row.clone().map(deserialize_from_document).transpose().map_err(storage)?;
        let now=Utc::now();
        let scope=request.as_ref().and_then(|r|r.scope_areas.as_ref());
        let prior=before.as_ref().map(|g|snapshot(g,scope));
        let mut filter=doc!{"_id":user_id(id)};
        if let Some(old)=&before { filter.insert("revision",old.revision.as_deref()); }
        let (action,after,out)=if let Some(req)=&request {
            let mut g=req.update(before.as_ref(),&self.ctx.keys)?;
            if scope.is_some() && g==before.clone().unwrap_or_default() {
                return self.grant_view(id,&g,&row.unwrap_or_default(),scope).await;
            }
            g.revision=Some(Uuid::new_v4().to_string());
            let mut d=serialize_to_document(&g).map_err(storage)?;
            d.extend(doc!{"_id":user_id(id),"updatedBy":self.user,"updatedAt":date(now),
                "_class":"com.lhs.share.hub.repository.entity.FeedbackAccessGrant"});
            if before.is_some() {
                let result=self.collection(GRANTS).replace_one(filter,d.clone()).session(&mut self.tx).await.map_err(grant_conflict)?;
                if result.matched_count!=1 { return Err(conflict("授权正在被其他人修改，请刷新后重试")); }
            } else { self.collection(GRANTS).insert_one(d.clone()).session(&mut self.tx).await.map_err(grant_conflict)?; }
            let action=if scope.is_some() {"FEEDBACK_MEMBER_ACCESS_UPDATED"} else {"FEEDBACK_ACCESS_UPDATED"};
            (action,Some(snapshot(&g,scope)),self.grant_view(id,&g,&d,scope).await?)
        } else {
            let Some(old)=before else { return Ok(json!({})); };
            if expected.as_deref().is_some_and(|s|s!=old.revision_for(None)) { return Err(conflict("授权已变更，请刷新后再删除")); }
            let result=self.collection(GRANTS).delete_one(filter).session(&mut self.tx).await.map_err(grant_conflict)?;
            if result.deleted_count!=1 { return Err(conflict("授权已变更，请刷新后再删除")); }
            ("FEEDBACK_ACCESS_DELETED",None,json!({}))
        };
        let mut log=audit(self.user,action,&format!("{GRANTS}/{id}"),prior.unwrap_or_default(),after.unwrap_or_default(),now);
        if row.is_none() { log.remove("before"); }
        if request.is_none() { log.remove("after"); }
        log.insert("targetUserId",id);
        self.collection(LOGS).insert_one(log).session(&mut self.tx).await.map_err(grant_conflict)?;
        Ok(out)
    }
    pub(super) async fn category(&mut self,change: CategoryChange) -> Result<Value> {
        Permission::FeedbackAccess.require(&self.ctx.roles).map_err(admin_error)?;
        let mut list=self.ctx.list.clone();
        let mut resource="feedback_categories".to_owned();
        let (action,before,after,out)=match change {
            CategoryChange::Add(s)=>{
                let c=Category::new(&format!("CUSTOM_{:X}",Uuid::new_v4().simple()),&label(&s,&list,None)?);
                resource.push_str(&format!("/{}",c.key));
                list.push(c.clone());
                ("FEEDBACK_CATEGORY_CREATED",None,option(&c),json!(c))
            }
            CategoryChange::Order(keys,expected)=>{
                let labels=|v: &[Category]|doc!{"feedbackCategoryOrder":v.iter().map(|c|c.label.clone()).collect::<Vec<_>>()};
                list=reorder(&list,&keys,&expected)?;
                ("FEEDBACK_CATEGORY_REORDERED",Some(labels(&self.ctx.list)),labels(&list),json!(list))
            }
            CategoryChange::Rename(ref k,_)|CategoryChange::Visibility(ref k,_)=>{
                let i=list.iter().position(|c|c.key==*k).ok_or_else(||err(404,format!("反馈板块不存在: {k}")))?;
                resource.push_str(&format!("/{k}"));
                let before=option(&list[i]);
                let action=match &change {
                    CategoryChange::Rename(_,s)=>{ list[i].label=label(s,&list,Some(k))?; "FEEDBACK_CATEGORY_RENAMED" }
                    CategoryChange::Visibility(_,v)=>{ list[i].hidden = *v; "FEEDBACK_CATEGORY_VISIBILITY_UPDATED" }
                    _=>unreachable!(),
                };
                (action,Some(before),option(&list[i]),json!(list[i]))
            }
        };
        if list==self.ctx.list { return Ok(out); }
        let version=self.ctx.version;
        let row=doc!{"_id":"feedback","categories":list.iter().map(category_doc).collect::<Vec<_>>(),
            "version":version.unwrap_or(-1).checked_add(1).ok_or(Error::Storage)?,
            "_class":"com.lhs.share.hub.repository.entity.FeedbackCategoryCatalog"};
        let changed=||conflict("反馈板块目录已更新，请刷新后重试");
        let failure=|e: mongodb::error::Error|if matches!(code(&e),Some(11000|112)) {changed()} else {mongo(e)};
        if let Some(v)=version {
            let r=self.collection(CATALOG).replace_one(doc!{"_id":"feedback","version":v},row)
                .session(&mut self.tx).await.map_err(failure)?;
            if r.matched_count!=1 { return Err(changed()); }
        } else { self.collection(CATALOG).insert_one(row).session(&mut self.tx).await.map_err(failure)?; }
        let new=before.is_none();
        let mut log=audit(self.user,action,&resource,before.unwrap_or_default(),after,Utc::now());
        if new { log.remove("before"); }
        self.collection(LOGS).insert_one(log).session(&mut self.tx).await.map_err(mongo)?;
        Ok(out)
    }
}
