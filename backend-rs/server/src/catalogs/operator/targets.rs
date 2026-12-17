use super::*;
use yuanhub_application::operator::growth::{self as rules, target_view};
impl Catalogs {
    pub(super) async fn targets(&self, c: &Command) -> Result<Value> {
        let heart = matches!(c.op, HeartTargets | PutHeart | DeleteHeart);
        let table = if heart { HEARTS } else { TARGETS };
        let (u, a, id) = (&c.user, &c.account, &c.id);
        let owner = owner_filter(u, a);
        if matches!(c.op, GrowthTargets | HeartTargets) {
            self.account(u, a, None).await?;
            let mut rows = self
                .rows(table)
                .find(owner)
                .sort(doc! {"operatorId":1})
                .await
                .map_err(mongo)?;
            let mut items = vec![];
            while rows.advance().await.map_err(mongo)? {
                items.push(target_view(
                    &read(rows.deserialize_current().map_err(discard)?)?,
                    heart,
                ));
            }
            return Ok(json!({"account_id":a,"items":items}));
        }
        let delete = matches!(c.op, DeleteGrowth | DeleteHeart);
        rules::target_keys(&c.body, heart, delete)?;
        if !self.operators_ready() {
            self.account(u, a, None).await?;
            self.ensure_operators().await?;
        }
        let mut tx = self.begin().await?;
        let game = self.account(u, a, Some(&mut tx)).await?;
        let subject = self
            .in_tx(CATALOG, doc! {"operatorId":id}, &mut tx)
            .await?
            .ok_or_else(|| {
                located(
                    err(404, "operator_not_found", "Operator not found"),
                    Some(id),
                    None,
                )
            })?;
        let mut q = owner.clone();
        q.insert("operatorId", id);
        let old = self
            .in_tx(table, q.clone(), &mut tx)
            .await?
            .unwrap_or_default();
        let conflict = || {
            err(
                409,
                if heart {
                    "heart_target_revision_conflict"
                } else {
                    "growth_target_revision_conflict"
                },
                "Revision conflict",
            )
        };
        let expected = c.body["expected_revision"]
            .as_i64()
            .filter(|n| *n >= 0)
            .ok_or_else(|| invalid("expected_revision must be a non-negative integer"))?;
        let clear = delete || (!heart && c.body.get("targets") == Some(&Value::Null));
        let result = if delete { json!(true) } else { Value::Null };
        let next = if clear {
            None
        } else {
            match rules::target_update(&old, &c.body, &subject, heart)? {
                None => return Ok(target_view(&old, heart)),
                change => change,
            }
        };
        if profile::revision(&old)? != expected {
            return Err(conflict());
        }
        if clear && old.is_null() {
            return Ok(result);
        }
        let mut event = json!({"operator_id":id});
        let change = async {
            self.fence(&owner, &game, &mut tx).await?;
            let out = if let Some(mut row) = next {
                self.write_subject_row(table, &q, &old, &row, &mut tx)
                    .await?;
                event["revision"] = row["revision"].clone();
                row["operator_id"] = json!(id);
                target_view(&row, heart)
            } else {
                q.insert("revision", expected);
                if self
                    .rows(table)
                    .delete_one(q)
                    .session(&mut tx)
                    .await
                    .map_err(mongo)?
                    .deleted_count
                    != 1
                {
                    return Err(conflict());
                }
                result
            };
            tx.commit_transaction().await.map_err(mongo)?;
            Ok(out)
        }
        .await
        .map_err(|e| if e.0 == 409 { conflict() } else { e })?;
        self.operator_event(c, table, event).await;
        Ok(change)
    }
}
