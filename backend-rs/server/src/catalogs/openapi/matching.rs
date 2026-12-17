use super::*;
use uuid::Uuid;
const TABLE: &str = "operator_match_connection";
fn invalid_match() -> Error {
    denied(401, "unauthorized", "作业匹配连接码无效或已停止")
}
fn public(row: &Document) -> Result<String> {
    match row.get("publicId") {
        Some(Bson::String(s)) => Ok(s.clone()),
        None | Some(Bson::Null) => id(row),
        _ => Err(Error::Storage),
    }
}
fn secret(row: &Document) -> Result<Value> {
    Ok(json!({"connection_id":public(row)?,"token":row.get_str("token").map_err(storage)?}))
}
fn account(a: &Account) -> Value {
    json!({"id":a.account,"name":a.name,"game":a.game})
}
impl Catalogs {
    async fn match_gate(&self, u: &str) -> Result<()> {
        self.beta_access(u).await?;
        self.feature("operatorMatch")?;
        self.accounts
            .users
            .require_account(u, Some("tools"))
            .await
            .map_err(Error::Consent)
    }
    async fn retained(&self, u: &str, tx: &mut Tx) -> Result<Option<Document>> {
        let row = self
            .rows(TABLE)
            .find_one(doc! {"userId":u,"$expr":{"$eq":["$userId",{"$literal":u}]}})
            .sort(doc! {"createdAt":1,"_id":1})
            .session(tx)
            .await
            .map_err(storage)?;
        Ok(row)
    }
    pub(super) async fn match_connection(&self, u: &str, op: Match) -> Result<Value> {
        if matches!(op, Match::Create | Match::Secret(_)) {
            self.match_gate(u).await?
        }
        let mut tx = self.db.client().start_session().await.map_err(storage)?;
        if matches!(op, Match::Revoke(_)) {
            tx.start_transaction().await.map_err(storage)?
        }
        let retained = self.retained(u, &mut tx).await?;
        match op {
            Match::List => match retained {
                None => Ok(json!([])),
                Some(d) => {
                    Ok(json!([{"connection_id":public(&d)?,"created_at":time(&d,"createdAt")?}]))
                }
            },
            Match::Create => {
                if let Some(d) = retained {
                    return secret(&d);
                }
                let row = doc! {"_id":format!("operator-match:{u}"),"userId":u,"token":format!("ymatch_{}",Uuid::new_v4().simple()),"publicId":Uuid::new_v4().to_string(),"createdAt":DateTime::now(),"_class":"com.lhs.share.hub.repository.entity.OperatorMatchConnection"};
                match self.rows(TABLE).insert_one(&row).session(&mut tx).await {
                    Ok(_) => secret(&row),
                    Err(e) => {
                        if super::super::mongo(e).1["code"] != "duplicate" {
                            return Err(Error::Storage);
                        }
                        secret(&self.retained(u, &mut tx).await?.ok_or(Error::Storage)?)
                    }
                }
            }
            Match::Secret(ref key) | Match::Revoke(ref key) => {
                let missing = || denied(404, "connection_not_found", "连接不存在");
                let row = retained.ok_or_else(missing)?;
                if public(&row)? != *key {
                    return Err(missing());
                }
                if matches!(op, Match::Secret(_)) {
                    return secret(&row);
                }
                self.rows(TABLE)
                    .delete_many(doc! {"userId":u,"$expr":{"$eq":["$userId",{"$literal":u}]}})
                    .session(&mut tx)
                    .await
                    .map_err(storage)?;
                tx.commit_transaction().await.map_err(storage)?;
                Ok(json!({}))
            }
        }
    }
    pub(super) async fn match_read(&self, h: &str, a: Option<&str>) -> Result<Value> {
        let token = h
            .split_once(' ')
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("Bearer"))
            .map(|(_, s)| s.trim())
            .ok_or_else(invalid_match)?;
        if !token.strip_prefix("ymatch_").is_some_and(|v| {
            v.len() == 32
                && v.bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        }) {
            return Err(invalid_match());
        }
        let mut tx = self.db.client().start_session().await.map_err(storage)?;
        let row = self
            .rows(TABLE)
            .find_one(doc! {"token":token})
            .session(&mut tx)
            .await
            .map_err(storage)?
            .ok_or_else(invalid_match)?;
        let u = row.get_str("userId").map_err(storage)?;
        let current = self.retained(u, &mut tx).await?.ok_or_else(invalid_match)?;
        if current.get("_id") != row.get("_id") || current.get_str("token").ok() != Some(token) {
            return Err(invalid_match());
        }
        self.match_gate(u).await?;
        let connection = public(&current)?;
        if let Some(a) = a {
            let row = self
                .token_account(u, a, &mut tx)
                .await?
                .ok_or_else(|| denied(404, "account_not_found", "子账号不存在"))?;
            let (updated, entries) = self.match_roster(&row).await.map_err(storage)?;
            Ok(
                json!({"connection_id":connection,"account":account(&row),"updated_at":updated,"operators":entries,"version":1}),
            )
        } else {
            let rows = self
                .accounts
                .store
                .work(false)
                .await
                .map_err(storage)?
                .list(u)
                .await
                .map_err(storage)?;
            Ok(
                json!({"connection_id":connection,"accounts":rows.iter().map(account).collect::<Vec<_>>()}),
            )
        }
    }
}
