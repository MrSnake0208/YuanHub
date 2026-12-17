use super::*;

fn pattern<'a>(items: impl IntoIterator<Item=&'a str>) -> Document {
    let values=items.into_iter().map(regex::escape).collect::<Vec<_>>().join("|");
    doc!{"$regex":format!(r"^\s*(?:{values})\s*$"),"$options":"i"}
}
fn areas(requested: &Names,known: &Names) -> Document {
    let valid=pattern(known.iter().map(String::as_str));
    let selected=pattern(requested.iter().filter(|a|known.contains(*a)).map(String::as_str));
    let mut branches=vec![doc!{"area":selected.clone()},doc!{"area":{"$not":valid.clone()},"category":selected}];
    if requested.contains("OTHER") {
        branches.push(doc!{"area":{"$not":valid.clone()},"category":{"$not":valid}});
    }
    doc!{"$or":[{"workArea":{"$in":requested.iter().cloned().collect::<Vec<_>>()}},{"workArea":null,"$or":branches}]}
}
fn product(p: &str,keys: &Names) -> Result<Document> {
    match p {
        "yuanhub"=>Ok(doc!{"$nor":[areas(&["MAAYUAN".into(),"YUANASSIST".into()].into(),keys)]}),
        "maayuan"|"yuanassist"=>Ok(areas(&[upper(p)].into(),keys)),
        _=>Err(bad(format!("无效的反馈产品: {p}"))),
    }
}
fn type_filter(s: &str) -> Document {
    let legacy=pattern(["FEEDBACK"]);
    if s=="FEEDBACK" { return doc!{"type":legacy,"category":{"$not":pattern(TYPES)}}; }
    let p=pattern([s]);
    doc!{"$or":[{"type":p.clone()},{"type":legacy,"category":p}]}
}
fn queue(name: &str,search: bool) -> Result<Document> {
    match name {
        "ALL" if search=>Ok(doc!{}),
        "ALL"=>Ok(doc!{"mergedIntoId":null}),
        "CLOSED"=>Ok(doc!{"status":{"$ne":"OPEN"},"mergedIntoId":null}),
        "PARKED"=>Ok(doc!{"status":"OPEN","mergedIntoId":null,"parking.at":{"$ne":null}}),
        "FOLLOWING"|"PENDING"=>{
            let op=if name=="PENDING" {"$eq"} else {"$ne"};
            let speakers=doc!{"$filter":{"input":{"$ifNull":["$messages.senderKind",[]]},"as":"kind",
                "cond":{"$in":["$$kind",["REPORTER","ADMIN"]]}}};
            Ok(doc!{"status":"OPEN","mergedIntoId":null,"parking":null,
                "$expr":{(op):[{"$ifNull":[{"$arrayElemAt":[speakers,-1]},""]},"REPORTER"]}})
        }
        _=>Err(bad("无效的工作队列")),
    }
}
impl Context {
    fn granted(&self) -> Result<Names> {
        let granted=&self.viewer.operators & &self.keys;
        if granted.is_empty() { return Err(forbidden("没有任何反馈模块的管理权限")); }
        Ok(granted)
    }
    fn filters(&self,user: &str,q: &Query,automation: bool) -> Result<Document> {
        if q.page<1 { return Err(bad("page 必须大于等于 1")); }
        if !(1..=100).contains(&q.size) { return Err(bad("pageSize 必须在 1..100 之间")); }
        let keys=&self.keys;
        let mut filters=vec![retained(),doc!{"source":{"$ne":DIAGNOSTIC}}];
        if let Some(p)=&q.product {
            if !q.mine && q.queue.is_none() { return Err(bad("product 仅用于查询本人反馈或管理队列")); }
            filters.push(product(p,keys)?);
        }
        if let Some(s)=&q.status {
            let status=upper(s);
            if !matches!(status.as_str(),"OPEN"|"RESOLVED"|"DISMISSED") { return Err(bad(format!("无效的状态: {s}"))); }
            filters.push(doc!{"status":status});
        }
        if let Some(ty)=&q.ty { filters.push(type_filter(&kind(ty)?)); }
        let selected=if q.mine {
            let a=q.area.as_ref().map(|s|valid_area(s,keys)).transpose()?;
            let c=q.category.as_ref().map(|s|valid_area(s,keys)).transpose()?;
            if a.is_some() && c.is_some() && a!=c {
                return Err(bad(format!("反馈板块参数冲突: category={}, area={}",q.category.as_deref().unwrap_or_default(),q.area.as_deref().unwrap_or_default())));
            }
            c.or(a)
        } else {
            q.category.as_ref().or(q.area.as_ref()).map(|s|valid_area(s,keys).map_err(|_|bad("无效的反馈板块"))).transpose()?
        };
        let keyword=clean(q.q.as_deref());
        if !q.mine {
            let name=match q.queue.as_deref() {
                Some("UNASSIGNED")=>"PENDING",Some("CLAIMED") if q.needs_reply=>"PENDING",
                Some("CLAIMED")=>"FOLLOWING",Some(s)=>s,None=>"ALL",
            };
            if automation && name=="PARKED" {return Err(bad("无效的工作队列"));}
            let mut condition=queue(name,keyword.is_some())?;
            if automation {condition.remove("parking");}
            filters.push(condition);
        }
        if !matches!(q.sort.as_str(),"createdAt"|"updatedAt") { return Err(bad("sortBy 只允许 createdAt 或 updatedAt")); }
        if !matches!(upper(&q.order).as_str(),"ASC"|"DESC") || q.order.trim()!=q.order { return Err(bad("sortOrder 只允许 asc 或 desc")); }
        if q.mine { filters.push(doc!{"reporterUserId":user}); }
        else {
            let granted=self.granted()?;
            if let Some(s)=&selected && !granted.contains(s) { return Err(forbidden(format!("没有 {s} 模块的管理权限"))); }
            filters.push(areas(&granted,keys));
            if let Some(s)=&q.reporter { filters.push(doc!{"reporterUserId":s}); }
        }
        if let Some(s)=selected { filters.push(areas(&[s].into(),keys)); }
        if let Some(s)=keyword {
            let regex=doc!{"$regex":regex::escape(s),"$options":"i"};
            filters.push(doc!{"$or":[{"content":regex.clone()},{"_id":regex}]});
        }
        match q.source.as_deref() {
            None=>(),Some("manual")=>filters.push(doc!{"source":null}),Some(DIAGNOSTIC)=>filters.push(doc!{"source":DIAGNOSTIC}),
            _=>return Err(bad("Invalid source")),
        }
        for (field,v) in &q.diagnostic {
            if !(1..=100).contains(&v.encode_utf16().count()) { return Err(bad("Invalid diagnostic filter")); }
            filters.push(doc!{(format!("diagnosticReport.{field}")):v});
        }
        Ok(doc!{"$and":filters})
    }
}
impl Work<'_> {
    pub(super) async fn list(&mut self,q: Query,automation:bool) -> Result<Value> {
        let filter=self.ctx.filters(self.user,&q,automation)?;
        if automation && !self.app.external {return Err(Error::Disabled("externalAnalysis"));}
        let rows=self.collection(TICKETS);
        let total=rows.count_documents(filter.clone()).session(&mut self.tx).await.map_err(mongo)?;
        let sort=if q.order.eq_ignore_ascii_case("asc") {1} else {-1};
        let mut cursor=rows.find(filter.clone()).sort(doc!{(&q.sort):sort}).skip((q.page-1) as u64*q.size as u64)
            .limit(q.size as i64).session(&mut self.tx).await.map_err(mongo)?;
        let mut tickets=vec![];
        let mut ids=Names::new();
        while let Some(row)=cursor.next(&mut self.tx).await {
            let t=decode(row.map_err(mongo)?)?;
            if automation && !self.ctx.viewer.operators.contains(&t.board()) {return Err(forbidden("没有该反馈模块的后台查看权限"));}
            if q.mine && t.reporter_user_id!=self.user { return Err(Error::Storage); }
            ids.insert(t.reporter_user_id.clone());
            if q.queue.is_some() && let Some(p)=&t.parking { ids.insert(p.by.clone()); }
            tickets.push(t);
        }
        let counts=if q.counts { self.facets(filter).await? } else { json!({}) };
        let names=self.app.directory.names(ids).await?;
        let view=View {user:self.user,names:&names,keys:&self.ctx.keys,base:&self.app.base};
        let items=tickets.iter().map(|t|view.item(t,&q)).collect::<Vec<_>>();
        Ok(json!({"reports":items,"total":total,"page":q.page,"page_size":q.size,"mine":q.mine,
            "sort_by":q.sort,"sort_order":q.order,"diagnostic_counts":counts}))
    }
    async fn facets(&mut self,filter: Document) -> Result<Value> {
        let mut stages=doc!{};
        for (name,path) in [("source","$source"),("feature","$diagnosticReport.feature"),("outcome","$diagnosticReport.outcome"),
            ("issue_code","$diagnosticReport.issueCodes"),("reason","$diagnosticReport.issues.reason"),
            ("operator_id","$diagnosticReport.operatorIds"),("resource_version","$diagnosticReport.resourceVersion")] {
            let mut v=vec![];
            let group=match name {
                "source"=>Bson::Document(doc!{"$ifNull":["$source","manual"]}),
                "reason"=>{
                    v.push(doc!{"$unwind":"$diagnosticReport.issues"});
                    v.push(doc!{"$group":{"_id":{"ticket":"$_id","reason":path}}});
                    Bson::from("$_id.reason")
                }
                "issue_code"|"operator_id"=>{ v.push(doc!{"$unwind":path}); Bson::from(path) }
                _=>Bson::from(path),
            };
            v.extend([doc!{"$group":{"_id":group,"count":{"$sum":1}}},doc!{"$match":{"_id":{"$ne":null}}},
                doc!{"$sort":{"count":-1,"_id":1}},doc!{"$limit":50}]);
            stages.insert(name,v);
        }
        let mut cursor=self.collection(TICKETS).aggregate([doc!{"$match":filter},doc!{"$facet":stages}])
            .session(&mut self.tx).await.map_err(mongo)?;
        let mut out=json!({});
        if let Some(row)=cursor.next(&mut self.tx).await {
            for (name,values) in row.map_err(mongo)? {
                let mut map=json!({});
                for item in values.as_array().ok_or(Error::Storage)? {
                    let d=item.as_document().ok_or(Error::Storage)?;
                    let n=match d.get("count") {Some(Bson::Int32(n))=>i64::from(*n),Some(Bson::Int64(n))=>*n,_=>return Err(Error::Storage)};
                    map[d.get_str("_id").map_err(storage)?]=json!(n);
                }
                out[name]=map;
            }
        }
        Ok(out)
    }
    pub(super) async fn summary(&mut self) -> Result<Value> {
        let granted=self.ctx.granted()?;
        let filter=doc!{"$and":[retained(),areas(&granted,&self.ctx.keys)],"status":{"$in":["OPEN",null]},
            "mergedIntoId":null,"parking":null,"source":{"$ne":DIAGNOSTIC},"teamReadReporterIndex":{"$ne":null}};
        let mut cursor=self.collection(TICKETS).find(filter).session(&mut self.tx).await.map_err(mongo)?;
        let mut out=vec![];
        while let Some(row)=cursor.next(&mut self.tx).await {
            let t=decode(row.map_err(mongo)?)?;
            if let Some((i,m))=t.boundary() && t.team_read_reporter_index.is_some_and(|v|i>v) {
                out.push(json!({"id":t.id,"last_reporter_message_id":clean(Some(&m.id)),"product":t.product(&self.ctx.keys)}));
            }
        }
        Ok(Value::Array(out))
    }
    pub(super) async fn products(&mut self) -> Result<Value> {
        let cutoff=date(Utc::now()-nt::RETENTION);
        let mut cursor=self.collection("notifications").find(doc!{"userId":self.user,"readAt":null,"createdAt":{"$gt":cutoff},
            "refType":"FEEDBACK","$or":[{"kind":"FEEDBACK_REPLY"},{"events":{"$elemMatch":{"kind":"FEEDBACK_REPLY","createdAt":{"$gt":cutoff}}}}]})
            .projection(doc!{"refId":1}).session(&mut self.tx).await.map_err(mongo)?;
        let mut refs=Names::new();
        while let Some(row)=cursor.next(&mut self.tx).await { refs.insert(row.map_err(mongo)?.get_str("refId").map_err(storage)?.into()); }
        let mut products=vec![];
        if !refs.is_empty() {
            let ids=refs.into_iter().collect::<Vec<_>>();
            for p in ["yuanhub","maayuan","yuanassist"] {
                let filter=doc!{"_id":{"$in":&ids},"reporterUserId":self.user,"source":{"$ne":DIAGNOSTIC},
                    "$and":[retained(),product(p,&self.ctx.keys)?]};
                if self.collection(TICKETS).find_one(filter).projection(doc!{"_id":1}).session(&mut self.tx).await.map_err(mongo)?.is_some() {
                    products.push(p);
                }
            }
        }
        Ok(json!({"products":products}))
    }
}
