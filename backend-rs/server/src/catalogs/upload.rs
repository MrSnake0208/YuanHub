use super::inventory::exchange::Change;
use super::{Catalogs, ClientSession, doc, mongo};
use serde_json::{Value, json};
use yuanhub_application::{
    beta, consent,
    inventory::{self, Exchange, Mode},
    openapi::Error,
    operator::exchange::v2,
};
struct Work<'a> {
    store: &'a Catalogs,
    header: &'a str,
}
fn rejected(e: Error) -> u16 {
    match e {
        Error::Disabled(_) => 404,
        Error::Denied(n @ (401 | 403 | 429), ..) => n,
        Error::Beta(beta::Error::Refused(n, ..)) => n,
        Error::Beta(beta::Error::Temporary | beta::Error::Retry) => 503,
        Error::Consent(consent::Error::Unavailable) => 503,
        Error::Consent(
            consent::Error::Restricted
            | consent::Error::Purpose
            | consent::Error::Changed
            | consent::Error::Conflict,
        ) => 409,
        Error::Consent(consent::Error::Login) => 401,
        _ => 422,
    }
}
fn business_error(n: u16) -> u16 {
    if matches!(n, 401 | 403 | 429) { n } else { 422 }
}
impl Catalogs {
    pub(super) async fn accept_upload(
        &self,
        header: &str,
        scope: Scope,
        key: &str,
        body: Value,
    ) -> Result<()> {
        self.accept(
            &Work {
                store: self,
                header,
            },
            scope,
            key,
            &body,
        )
        .await
    }
    pub(super) async fn connection_import(
        &self,
        p: &Grant,
        body: Value,
    ) -> inventory::Result<Value> {
        let records=body["records"].as_array().ok_or_else(inventory::invalid)?.iter().map(|r|{
 let entries=r["entries"].as_array().into_iter().flatten().map(|x|json!({"id":x["id"],"count":x["count"]})).collect::<Vec<_>>();
 json!({"record_id":r["record_id"],"record_type":r["record_type"],"entity_type":r["entity_type"],"acquisition_channel":r["acquisition_channel"],"entries":entries})
 }).collect::<Vec<_>>();
        let batch = Exchange::from_connection(body, &p.account, &p.connection)?;
        let result = self
            .inventory_exchange(&p.user, batch, Mode::Import)
            .await?;
        let id = uuid::Uuid::new_v4().to_string();
        self.accounts.publish(&p.user,&p.account,"inventory_import",&id,json!({"event_id":id,"account_id":p.account,"accepted":result["accepted"],"duplicates":result["duplicates"],"history_only":result["history_only"],"superseded":result["superseded"],"records":records,"occurred_at":chrono::Utc::now()})).await;
        Ok(result)
    }
}
#[async_trait::async_trait]
impl UploadWork<ClientSession> for Work<'_> {
    async fn authorize(&self, scope: Scope, tx: Option<&mut ClientSession>) -> Result<Grant> {
        let mut session;
        let tx = match tx {
            Some(t) => t,
            None => {
                session = self
                    .store
                    .db
                    .client()
                    .start_session()
                    .await
                    .map_err(|_| 422u16)?;
                &mut session
            }
        };
        let id = self
            .store
            .credential(self.header, &[scope as i32], tx)
            .await
            .map_err(rejected)?;
        if !self.store.explicit_sync() {
            return Err(404);
        }
        Ok(id.grant)
    }
    async fn write(
        &self,
        scope: Scope,
        g: &Grant,
        body: &Value,
        tx: &mut ClientSession,
    ) -> Result<Outcome> {
        let mut events = vec![];
        let result = match scope {
            Scope::Inventory => {
                let batch = Exchange::from_connection(body.clone(), &g.account, &g.connection)
                    .map_err(|e| business_error(e.status))?;
                let games = std::collections::BTreeMap::from([(g.account.clone(), g.game.clone())]);
                self.store
                    .import_in_session(&g.user, &batch, Mode::Import, &games, tx, &mut events)
                    .await
                    .map_err(|e| business_error(e.status))?
            }
            Scope::Operator => {
                let rows = v2::parse_v2(body).map_err(|_| 422u16)?;
                if rows.len() != 1 || rows[0]["account_id"] != g.account {
                    return Err(422);
                }
                self.store
                    .operator_batch(&g.user, body, &rows, tx, false)
                    .await
                    .map_err(|_| 422u16)?
                    .0
            }
        };
        Ok(Outcome {
            mailbox: events
                .into_iter()
                .filter_map(|e| match e {
                    Change::Mailbox(_, v) => Some(v),
                    _ => None,
                })
                .collect(),
            accepted: result["accepted"].as_i64().ok_or(422u16)?,
            superseded: result["superseded"].as_i64().ok_or(422u16)?,
            warnings: !result["warnings"].as_array().ok_or(422u16)?.is_empty(),
        })
    }
}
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
            .insert_one(doc! {"_id":&claim.id,"userId":&grant.user,"hash":&claim.hash,"accepted":false})
            .await
        {
            if mongo(e).1["code"] != "duplicate" {
                return Err(422);
            }
            // A different process owns the reservation. Never take over its mutation.
            for ms in [0, 10, 30, 60] {
                if ms > 0 { tokio::time::sleep(std::time::Duration::from_millis(ms)).await; }
                let old = receipts.find_one(doc! {"_id":&claim.id}).await.map_err(|_| 422u16)?
                    .ok_or(422u16)?;
                let hash = old.get_str("hash").ok();
                let accepted = old.get_bool("accepted").ok();
                if hash != Some(&claim.hash) || accepted != Some(false) {
                    if work.authorize(scope, None).await? != grant { return Err(422); }
                    return claim.replay(hash, accepted);
                }
            }
            return Err(422);
        }
        // Complete lazy catalog initialization before opening the transaction snapshot.
        if single(scope, &grant, &dto).is_ok() {
            if scope == Scope::Inventory && dto["records"][0]["entity_type"] == "item" {
                self.ensure_items().await.map_err(|_| 422u16)?;
            } else {
                self.ensure_operators().await.map_err(|_| 422u16)?;
            }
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
        self.publish_changes(
            &grant.user,
            outcome
                .mailbox
                .into_iter()
                .map(|v| Change::Mailbox(grant.account.clone(), v))
                .collect(),
        )
        .await;
        if outcome.accepted == 1 {
            self.accounts
                .publish(
                    &grant.user,
                    &grant.account,
                    if scope == Scope::Inventory {
                        "inventory_changed"
                    } else {
                        "operator_current_changed"
                    },
                    &uuid::Uuid::new_v4().to_string(),
                    serde_json::json!({"account_id":grant.account}),
                )
                .await;
        }
        Ok(())
    }
}
