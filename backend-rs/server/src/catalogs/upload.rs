use super::{Catalogs, ClientSession, doc, mongo};
use serde_json::Value;
use yuanhub_application::openapi::upload::*;
#[async_trait::async_trait]
impl UploadStore for Catalogs {
    type Tx = ClientSession;
    async fn accept(
        &self,
        work: &dyn UploadWork<Self::Tx>,
        scope: Scope,
        key: &str,
        document: &Value,
    ) -> Result<()> {
        let grant = work.authorize(scope, None).await?;
        let dto = canonical(scope, document)?;
        let claim = Claim::new(&grant, scope, key, &dto)?;
        let receipts = self.rows("open_api_upload_receipts");
        // This insert deliberately survives an aborted or interrupted business transaction.
        if let Err(e) = receipts
            .insert_one(doc! {"_id":&claim.id,"hash":&claim.hash,"accepted":false})
            .await
        {
            if mongo(e).1["code"] != "duplicate" {
                return Err(422);
            }
            let old = receipts
                .find_one(doc! {"_id":&claim.id})
                .await
                .map_err(|_| 422u16)?
                .ok_or(422u16)?;
            return claim.replay(old.get_str("hash").ok(), old.get_bool("accepted").ok());
        }
        let mut tx = self.begin().await.map_err(|_| 422u16)?;
        if work.authorize(scope, Some(&mut tx)).await? != grant {
            return Err(422);
        }
        single(scope, &grant, &dto)?;
        let outcome = work.write(scope, &grant, document, &mut tx).await?;
        if outcome.warnings || outcome.superseded != 0 {
            return Err(422);
        }
        let matched = receipts
            .update_one(
                doc! {"_id":&claim.id,"hash":&claim.hash,"accepted":false},
                doc! {"$set":{"accepted":true}},
            )
            .session(&mut tx)
            .await
            .map_err(|_| 422u16)?
            .modified_count;
        if matched != 1 {
            return Err(422);
        }
        tx.commit_transaction().await.map_err(|_| 422u16)?;
        if scope == Scope::Inventory && outcome.accepted == 1 {
            self.accounts
                .publish(
                    &grant.user,
                    &grant.account,
                    "inventory_changed",
                    &uuid::Uuid::new_v4().to_string(),
                    serde_json::json!({"account_id":grant.account}),
                )
                .await;
        }
        Ok(())
    }
}
