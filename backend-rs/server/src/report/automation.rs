use super::*;
use yuanhub_application::integration::{bounded_areas, detail_projection, queue_projection};

#[async_trait]
impl AutomationReports for Reports {
    async fn queue(&self, auth: Automation, mut query: Query) -> Result<Value> {
        let p = auth.require(Scope::Read)?;
        let mut w = self.begin(&p.user).await?;
        query.mine = false;
        w.ctx.viewer.operators = bounded_areas(&w.ctx.viewer.operators, p.areas.as_ref());
        let page = w.list(query, true).await?;
        w.commit().await?;
        Ok(queue_projection(&page))
    }
    async fn detail_without_read(
        &self,
        auth: Automation,
        id: &str,
        include_email: bool,
    ) -> Result<Value> {
        let p = auth.require(Scope::Read)?;
        let mut w = self.begin(&p.user).await?;
        let t = w.ticket(id).await?;
        w.automation_access(&t, p)?;
        let mut email = None;
        if include_email
            && w.ctx.viewer.root
            && let Some(d) = self
                .directory
                .users
                .find_one(doc! {"_id":user_id(&t.reporter_user_id),"closure":{"$exists":false}})
                .projection(doc! {"email":1})
                .await
                .map_err(storage)?
            && key(&d)? == t.reporter_user_id
        {
            email = d
                .get_str("email")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .map(String::from);
        }
        w.commit().await?;
        Ok(detail_projection(&t, email))
    }
    async fn events(&self, auth: Automation, id: &str) -> Result<Value> {
        let p = auth.require(Scope::Read)?;
        let mut w = self.begin(&p.user).await?;
        let t = w.ticket(id).await?;
        w.automation_access(&t, p)?;
        let rows = w.events(id).await?;
        w.commit().await?;
        Ok(Value::Array(
            rows.as_array()
                .ok_or(Error::Storage)?
                .iter()
                .filter(|v| !matches!(v["action"].as_str(), Some("PARK" | "UNPARK")))
                .map(
                    |v| json!({"action":v["action"],"note":v["note"],"created_at":v["created_at"]}),
                )
                .collect(),
        ))
    }
    async fn attachment(&self, auth: Automation, id: &str, media: &str) -> Result<Download> {
        let p = auth.require(Scope::Read)?;
        self.attachment_bytes(&p.user, id, media, Some(p)).await
    }
}
