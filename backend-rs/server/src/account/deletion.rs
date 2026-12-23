use super::*;
use yuanhub_application::catalogs::{
    CascadeStep::{self, *},
    OwnedRecords,
};

const ORDER: &[CascadeStep] = &[
    Ledger,
    Mailbox,
    Inventory,
    OperatorCurrent,
    OperatorRecords,
    OperatorCorrections,
    OperatorImports,
    OperatorReviews,
    OperatorAnnotations,
    OperatorGrowthTargets,
    OperatorHeartTargets,
    OperatorUpgrades,
    OperatorResets,
    StarReceipts,
    InventoryRevision,
    OperatorTrainingWorkspace,
    OperatorReserveWorkspace,
    OperatorTrainingReceipts,
    OperatorStaminaSchedule,
    OperatorDailyTasks,
    OperatorMilestones,
    OperatorRelationships,
    OperatorPlannerImports,
    Stronghold,
    OperatorOrganization,
    StarWorkspace,
    Recruitment,
    RecruitmentSync,
    Calendar,
    Redeem,
    Achievement,
    Bond,
    Connections,
];

#[async_trait]
impl Cascade for Hub {
    async fn delete_all(&self, user: &str, account: &str) -> Result<Account> {
        self.remove_account(user, account)
            .await
            .map_err(|e| match e {
                DUPLICATE | REVISION => CONFLICT,
                _ => e,
            })
    }
}
impl Hub {
    pub(crate) async fn clear_orphans(&self, user: &str) -> Result<()> {
        let q = crate::closure::owned("userId", user).map_err(storage)?;
        for &step in ORDER {
            for table in crate::catalogs::cascade_tables(step) {
                self.rows(table).delete_many(q.clone()).await.map_err(write)?;
            }
        }
        let mut tx = self.db.client().start_session().await.map_err(write)?;
        tx.start_transaction().await.map_err(write)?;
        clear_recruitment_sync(&self.db, &mut tx, q).await?;
        tx.commit_transaction().await.map_err(write)
    }

    async fn remove_account(&self, user: &str, account: &str) -> Result<Account> {
        if user.trim().is_empty() || account.trim().is_empty() { return Err(STORAGE); }
        let mut tx = Session {
            db: self.db.clone(),
            session: self.db.client().start_session().await.map_err(write)?,
        };
        tx.session.start_transaction().await.map_err(write)?;
        let row = tx.get(user, account).await?;
        tx.fence(&row).await?;
        for step in ORDER {
            self.delete_owned(*step, user, account, &mut tx.session)
                .await?;
        }
        tx.retire_for_deletion(&row).await?;
        let removed = self
            .rows(ROWS)
            .delete_one(scoped(&row, &row.game))
            .session(&mut tx.session)
            .await
            .map_err(write)?;
        if removed.deleted_count != 1 {
            return Err(CONFLICT);
        }
        tx.session.commit_transaction().await.map_err(|e| {
            if e.contains_label("UnknownTransactionCommitResult") {
                CONFLICT
            } else {
                write(e)
            }
        })?;
        Ok(row)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deletion_order_and_ownership() {
        assert!(matches!(
            ORDER,
            [
                Ledger,
                Mailbox,
                Inventory,
                ..,
                StarWorkspace,
                Recruitment,
                RecruitmentSync,
                Calendar,
                Redeem,
                Achievement,
                Bond,
                Connections
            ]
        ));
        let unique = ORDER
            .iter()
            .map(std::mem::discriminant)
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(unique.len(), 33);
    }
}
