use super::*;
use review::Analysis;

impl Work<'_> {
    async fn review_target(&mut self,id: &str,auth: &Principal) -> Result<Time> {
        let t=self.ticket(id).await?;
        self.automation_access(&t,auth)?;
        Ok(t.updated_at)
    }
    pub(super) fn automation_access(&self,t:&Ticket,auth:&Principal)->Result<()> {
        let area=t.board();
        if !self.ctx.viewer.can_manage(&area) { return Err(forbidden("没有该反馈模块的后台查看权限")); }
        if auth.areas.as_ref().is_some_and(|areas|!areas.iter().any(|a|upper(a)==area)) {
            return Err(forbidden("Integration token 不允许访问该反馈板块"));
        }
        if !self.app.external { return Err(Error::Disabled("externalAnalysis")); }
        Ok(())
    }
}
fn review(row: Document,updated: Time) -> Result<Review> {
    let text=|k: &str|row.get_str(k).map(String::from).map_err(storage);
    let ticket_updated=instant(&row,"ticketUpdatedAt")?;
    Ok(Review {id:key(&row)?,ticket:text("ticketId")?,ticket_updated,token:text("integrationTokenId")?,actor:text("actorUserId")?,
        created:instant(&row,"createdAt")?,updated:instant(&row,"updatedAt")?,stale:ticket_updated!=updated,
        analysis:deserialize_from_document(row).map_err(storage)?})
}
#[async_trait]
impl Reviews for Reports {
    async fn latest(&self,auth: Automation,id: &str) -> Result<Option<Review>> {
        let auth=auth.require(Scope::Read)?;
        let mut w=self.begin(&auth.user).await?;
        let updated=w.review_target(id,auth).await?;
        let row=w.collection(REVIEWS).find_one(doc!{"ticketId":id}).sort(doc!{"updatedAt":-1}).session(&mut w.tx).await.map_err(mongo)?;
        w.commit().await?;
        row.map(|d|review(d,updated)).transpose()
    }
    async fn save(&self,auth: Automation,id: &str,expected: Time,mut input: Analysis) -> Result<Review> {
        let auth=auth.require(Scope::AnalysisWrite)?;
        let mut w=self.begin(&auth.user).await?;
        let updated=w.review_target(id,auth).await?;
        if expected!=updated { return Err(conflict("ticket_changed")); }
        input.normalize(&w.ctx.keys)?;
        let now=date(Utc::now());
        let mut d=serialize_to_document(&input).map_err(storage)?;
        d.extend(doc!{"_id":format!("far_{}",uuid::Uuid::new_v4().simple()),"ticketId":id,"ticketUpdatedAt":date(expected),
            "integrationTokenId":&auth.token_id,"actorUserId":&auth.user,"createdAt":now,"updatedAt":now,
            "_class":"com.lhs.share.hub.repository.entity.FeedbackAgentReview"});
        w.collection(REVIEWS).insert_one(&d).session(&mut w.tx).await.map_err(mongo)?;
        let out=review(d,updated)?;
        w.commit().await?;
        Ok(out)
    }
}
