use super::*;

fn public_status(s: Option<&str>) -> Result<String> {
    let values=["COLLECTING","CONFIRMED","PLANNED","IN_PROGRESS","COMPLETED","NOT_PLANNED"];
    let v=clean(s).map(upper).unwrap_or("COLLECTING".into());
    if !values.contains(&v.as_str()) { return Err(bad(format!("无效的公开状态: {}, 可选: [{}]",s.unwrap_or_default(),values.join(", ")))); }
    Ok(v)
}
fn version(d: &Document) -> (Option<&str>,bool) {
    let published=d.get_document("publishedRevision").ok().filter(|_|matches!(d.get("withdrawnAt"),None|Some(Bson::Null)));
    let label=published.or_else(||d.get_document("workingRevision").ok()).and_then(|v|v.get_str("versionLabel").ok());
    (label,published.is_some())
}
fn labels() -> Document { doc!{"publishedRevision.versionLabel":1,"workingRevision.versionLabel":1,"withdrawnAt":1} }
const CHANGED: &str="工单已变化，请刷新后重试";
const REFRESH: &str="工单已被其他管理员更新，请刷新后重试";
impl Work<'_> {
    pub(super) async fn versions(&mut self) -> Result<Value> {
        if self.ctx.viewer.operators.is_disjoint(&self.ctx.keys) { return Err(forbidden("没有反馈管理权限")); }
        let mut cursor=self.collection("changelog_entries").find(doc!{}).projection(labels()).sort(doc!{"updatedAt":-1})
            .session(&mut self.tx).await.map_err(mongo)?;
        let mut out=vec![];
        while let Some(row)=cursor.next(&mut self.tx).await {
            let row=row.map_err(mongo)?;
            let (label,published)=version(&row);
            if let Some(s)=clean(label) { out.push(json!({"id":key(&row)?,"version_label":s,"published":published})); }
        }
        Ok(Value::Array(out))
    }
    async fn label(&mut self,id: Option<&str>,required: bool) -> Result<(Option<String>,Option<String>)> {
        let Some(id)=clean(id) else {return Ok((None,None));};
        let d=self.collection("changelog_entries").find_one(doc!{"_id":user_id(id)}).projection(labels())
            .session(&mut self.tx).await.map_err(mongo)?.ok_or_else(||bad(format!("版本不存在: {id}")))?;
        let (label,published)=version(&d);
        if required && !published { return Err(bad("完成版本必须是已发布的更新日志")); }
        let label=label.filter(|s|!s.trim().is_empty()).ok_or_else(||bad(format!("版本缺少标签: {id}")))?;
        Ok((Some(id.into()),Some(label.into())))
    }
    pub(super) async fn change(&mut self,id: &str,op: Workflow) -> Result<Value> {
        let t=self.ticket(id).await?;
        if matches!(op,Workflow::Area(..)) && !t.active() { return Err(conflict("工单已结束或合并")); }
        if !self.ctx.viewer.can_manage(&t.board()) { return Err(forbidden("没有该工单的管理权限")); }
        if matches!(op,Workflow::Area(..)|Workflow::Park(..)|Workflow::Unpark) {
            if !t.active() { return Err(conflict("工单已结束或合并")); }
            self.workflow(t,op).await?;
        } else {
            if t.merged_into_id.is_some() { return Err(conflict("已合并来源不能独立处理")); }
            if let Workflow::Merge(target)=op { self.merge(&t,target.trim()).await?; }
            else { self.edit_public(&t,op).await?; }
        }
        Ok(Value::Null)
    }
    async fn workflow(&mut self,mut t: Ticket,op: Workflow) -> Result<()> {
        let id=t.id.clone();
        match op {
            Workflow::Area(area,note)=>{
                let area=valid_area(&area,&self.ctx.keys)?;
                if !self.ctx.viewer.operators.contains(&area) { return Err(forbidden("没有目标板块的管理权限")); }
                let note=clean(Some(&note)).ok_or_else(||bad("请填写调整原因"))?;
                if t.board()==area && t.category.as_ref()==Some(&area) && t.area.as_ref()==Some(&area) { return Ok(()); }
                // Spring saveIfUnchanged deliberately leaves type out of its update.
                self.save(unchanged(&t),doc!{"$set":{"workArea":&area,"category":&area,"area":&area,"updatedAt":date(Utc::now())}},REFRESH).await?;
                self.event(&id,"CHANGE_AREA",note).await?;
                self.clear(&id,None).await?;
                for user in self.recipients(&area,false).await? {
                    self.notify(Notice {user:&user,actor:self.user,ticket:&id,kind:"FEEDBACK_ASSIGNED",title:"反馈板块已调整".into(),
                        body:format!("反馈摘要：{}\n调整说明：{}",take(&t.content,100),take(note,100)),summary:Some(take(note,200)),
                        event:Some("FEEDBACK_AREA_CHANGED"),index:None}).await?;
                }
            }
            Workflow::Park(reason,reply)=>{
                let reason=clean(reason.as_deref());
                let note=match reason {
                    None=>"",Some("BACKLOG")=>"需求池",Some("NO_SOLUTION")=>"暂无方案",Some("UPSTREAM")=>"等上游",
                    _=>return Err(bad("无效的搁置原因")),
                };
                if t.parking.is_some() { return Ok(()); }
                if let Some(text)=clean(reply.as_deref()) { t=self.add_message(&t,Actor::Admin,text,vec![]).await?; }
                let mut p=doc!{"at":date(Utc::now()),"by":self.user};
                if let Some(code)=reason { p.insert("reason",code); }
                self.save(unchanged(&t),doc!{"$set":{"parking":p}},REFRESH).await?;
                self.event(&id,"PARK",note).await?;
                self.clear(&id,None).await?;
            }
            Workflow::Unpark=>{
                if t.parking.is_none() { return Ok(()); }
                self.save(unchanged(&t),doc!{"$unset":{"parking":""}},REFRESH).await?;
                self.event(&id,"UNPARK","手动取消").await?;
            }
            _=>return Err(Error::Storage),
        }
        Ok(())
    }
    async fn edit_public(&mut self,t: &Ticket,op: Workflow) -> Result<()> {
        let now=date(Utc::now());
        let complete=|s: &str|(s=="COMPLETED").then_some(t.completed_at.map(date).unwrap_or(now));
        let report=t.normalized_type()=="REPORT";
        let fields=match op {
            Workflow::Publish(title,summary,status)=>{
                if report { return Err(forbidden("举报工单不能发布到反馈广场")); }
                if t.diagnostic() { return Err(forbidden("诊断工单必须保持私有")); }
                if !t.public_consent { return Err(forbidden("用户未授权发布到反馈广场")); }
                self.cross_user()?;
                let status=public_status(status.as_deref())?;
                doc!{"visibility":"PUBLIC","publicTitle":title.trim(),"publicSummary":clean(summary.as_deref()),
                    "publicStatus":&status,"publishedAt":t.published_at.map(date).unwrap_or(now),"publicUpdatedAt":now,"completedAt":complete(&status)}
            }
            Workflow::Unpublish=>doc!{"visibility":"PRIVATE","publicUpdatedAt":now,"publicTitle":t.public_title.as_deref(),
                "publicSummary":t.public_summary.as_deref(),"publicStatus":t.public_status.as_deref(),
                "publishedAt":t.published_at.map(date),"completedAt":t.completed_at.map(date)},
            Workflow::PublicStatus(s)=>{
                self.cross_user()?;
                if !t.public() { return Err(bad("只有已公开的反馈可以修改公开状态")); }
                if s.trim().is_empty() { return Err(bad("公开状态不能为空")); }
                let status=public_status(Some(&s))?;
                doc!{"publicStatus":&status,"publicUpdatedAt":now,"completedAt":complete(&status)}
            }
            Workflow::Type(raw)=>{
                let ty=upper(&raw);
                if report || (ty=="REPORT" && t.public()) { return Err(forbidden("不能通过修改类型改变举报工单的隐私边界")); }
                if !TYPES.contains(&ty.as_str()) { return Err(bad(format!("无效的反馈类型: {raw}, 可选: [{}]",TYPES.join(", ")))); }
                if t.public() { self.cross_user()?; }
                if t.diagnostic() { return Err(conflict(CHANGED)); }
                doc!{"type":ty}
            }
            Workflow::Versions(target,completed)=>{
                if t.public() { self.cross_user()?; }
                let (a,b)=self.label(target.as_deref(),false).await?;
                let (c,d)=self.label(completed.as_deref(),true).await?;
                doc!{"targetVersionId":a,"targetVersionLabel":b,"completedVersionId":c,"completedVersionLabel":d}
            }
            _=>return Err(Error::Storage),
        };
        self.save(doc!{"_id":&t.id,"mergedIntoId":null},doc!{"$set":fields},CHANGED).await?;
        Ok(())
    }
    async fn merge(&mut self,t: &Ticket,id: &str) -> Result<()> {
        if !t.active() || t.merged_count!=0 { return Err(conflict("来源必须是尚无子反馈的活动工单")); }
        if t.id==id { return Err(bad("不能把反馈合并到自身")); }
        let target=self.ticket(id).await?;
        if !self.ctx.viewer.can_manage(&target.board()) { return Err(forbidden("没有该工单的管理权限")); }
        if t.diagnostic() || target.diagnostic() { return Err(forbidden("诊断工单按事件独立保存，不能合并")); }
        if !target.active() || t.board()!=target.board() { return Err(conflict("目标必须是同负责板块的未合并活动工单")); }
        if t.public() && !target.public() { return Err(bad("公开反馈不能合并到未公开反馈")); }
        let report=target.normalized_type()=="REPORT";
        if (t.normalized_type()=="REPORT")!=report { return Err(forbidden("举报与普通工单不能相互合并")); }
        if t.public() || target.public() { self.cross_user()?; }
        self.save(doc!{"_id":&t.id,"mergedIntoId":null,"mergedCount":{"$in":[0,null]},"status":"OPEN"},
            doc!{"$set":{"mergedIntoId":id},"$unset":{"parking":""}},"来源已变化，请刷新后重试").await?;
        self.save(doc!{"_id":id,"mergedIntoId":null,"status":"OPEN"},doc!{"$inc":{"mergedCount":1},"$unset":{"parking":""}},
            "目标已变化，请刷新后重试").await?;
        for row in [t,&target] {
            if row.parking.is_some() { self.event(&row.id,"UNPARK","工单合并").await?; }
        }
        if target.public() && !report {
            let mut record=doc!{"feedbackId":id,"userId":&t.reporter_user_id};
            let rows=self.collection(SUPPORT);
            if rows.find_one(record.clone()).session(&mut self.tx).await.map_err(mongo)?.is_none() {
                record.extend(doc!{"_id":format!("sup_{:016x}",rand::random::<u64>()),"createdAt":date(Utc::now()),
                    "_class":"com.lhs.share.hub.repository.entity.FeedbackSupport"});
                rows.insert_one(record).session(&mut self.tx).await.map_err(|e|if code(&e)==Some(11000) {
                    conflict("支持记录已变化，请刷新后重试")
                } else {mongo(e)})?;
                self.save(doc!{"_id":id,"visibility":"PUBLIC"},doc!{"$inc":{"supportCount":1}},"主反馈公开状态已变化，请刷新后重试").await?;
            }
        }
        self.clear(&t.id,None).await
    }
}
