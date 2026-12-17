use super::*;
pub(super) fn pair_query(p: &Pair, pending: Option<&str>) -> Document {
    owner(
        &p.user_id,
        &p.account_id,
        doc! {"_id":&p.pair_id,"connectionId":&p.connection_id,"bindingEpoch":&p.binding_epoch,"baseGeneration":p.base_generation,"pendingRequestId":pending},
    )
}
fn result_query(r: &Ticket) -> Document {
    doc! {"_id":r.result_id.as_deref(),"pairId":&r.pair_id,"requestId":&r.request_id}
}
fn receipt_busy() -> Error {
    err(409, "sync_busy", "配对或回执正在变化，请原样重试")
}
impl Catalogs {
    pub(super) async fn current_ticket(
        &self,
        p: &Pair,
        id: &str,
        access: Option<(&Principal, &dyn SyncAuthorization<Tx>)>,
        tx: &mut Tx,
    ) -> Result<Option<Ticket>> {
        let Some(mut r) = self
            .sync_read::<Ticket>(TICKETS, request(&p.user_id, &p.account_id, id), tx)
            .await?
        else {
            return Ok(None);
        };
        r.check(p)?;
        if r.direction == "upload" {
            let (principal, auth) = access.ok_or_else(not_found)?;
            pair::require_upload(auth, principal, p, tx).await?
        }
        if r.status == "WAITING_LOCAL" && r.result_expires_at.is_none_or(|x| x <= now()) {
            r.status = "EXPIRED".into();
            self.finish(p, &r, None, &[], tx).await?;
        }
        Ok(Some(r))
    }
    pub(super) async fn available_pair(&self, p: &mut Pair, tx: &mut Tx) -> Result<()> {
        if let Some(id) = p.pending_request_id.as_deref() {
            if !self
                .current_ticket(p, id, None, tx)
                .await?
                .is_some_and(|r| r.status == "EXPIRED")
            {
                return Err(err(409, "sync_pending", "请先处理待确认结果"));
            }
            p.pending_request_id = None
        }
        Ok(())
    }
    pub(super) async fn result(&self, r: &Ticket, id: &str, tx: &mut Tx) -> Result<Frozen> {
        r.check_result(id, now())?;
        let result = self
            .sync_read::<Frozen>(RESULTS, result_query(r), tx)
            .await?
            .ok_or_else(gone)?;
        r.verify(&result)?;
        Ok(result)
    }
    pub(super) async fn acknowledge(&self, p: &Pair, i: Ack, tx: &mut Tx) -> Result<Value> {
        let mut r = self
            .current_ticket(p, &i.request_id, None, tx)
            .await?
            .ok_or_else(not_found)?;
        if !r.retry_ack(p, &i)? {
            let delta = if i.applied_local_revision.is_some() {
                let result = self.result(&r, &i.result_id, tx).await?;
                serde_json::from_str::<Vec<Base>>(&result.base_delta_json).map_err(|_| storage())?
            } else {
                vec![]
            };
            r.acknowledge(&i, &delta)?;
            self.finish(p, &r, i.applied_local_revision, &delta, tx)
                .await?;
        }
        Ok(r.ack_response())
    }
    async fn finish(
        &self,
        p: &Pair,
        r: &Ticket,
        revision: Option<i64>,
        bases: &[Base],
        tx: &mut Tx,
    ) -> Result<()> {
        let expected = owner(
            &p.user_id,
            &p.account_id,
            doc! {"_id":&r.sync_batch_id,"pairId":&p.pair_id,"status":"WAITING_LOCAL","bindingEpoch":&p.binding_epoch,"baseGeneration":p.base_generation,"resultDigest":r.result_digest.as_deref()},
        );
        if !self.sync_cas(TICKETS,expected,doc!{"$set":{"status":&r.status,"ackHash":r.ack_hash.as_deref(),"baseGeneration":r.base_generation}},tx).await?{return Err(receipt_busy())}
        let mut set = doc! {"baseGeneration":r.base_generation};
        if let Some(n) = revision {
            set.extend(doc! {"confirmedRevision":n,"confirmedDigest":r.result_digest.as_deref()})
        }
        if !self
            .sync_cas(
                PAIRS,
                pair_query(p, Some(&r.request_id)),
                doc! {"$unset":{"pendingRequestId":""},"$set":set},
                tx,
            )
            .await?
        {
            return Err(receipt_busy());
        }
        self.write_bases(p, bases, tx).await?;
        self.rows(RESULTS)
            .delete_one(result_query(r))
            .session(tx)
            .await
            .map_err(mongo)?;
        Ok(())
    }
    async fn write_bases(&self, p: &Pair, bases: &[Base], tx: &mut Tx) -> Result<()> {
        for b in bases {
            if b.pair_id != p.pair_id {
                return Err(ack_conflict());
            }
            let q =
                doc! {"pairId":&p.pair_id,"objectType":&b.object_type,"objectKey":&b.object_key};
            let update = doc! {"$setOnInsert":{"_id":&b.id},"$set":{"localKey":&b.local_key,"commonJson":&b.common_json,"aliasOnly":b.alias_only,"localTombstone":b.local_tombstone.as_deref(),"hubTombstone":b.hub_tombstone.as_deref(),"deducted":b.deducted}};
            self.rows(BASES)
                .update_one(q, update)
                .upsert(true)
                .session(&mut *tx)
                .await
                .map_err(mongo)?;
        }
        Ok(())
    }
    pub(super) async fn start_download(
        &self,
        p: &Pair,
        i: &Commit,
        dir: &str,
        calc: Calculation,
        tx: &mut Tx,
    ) -> Result<Value> {
        let c = calc.candidate.ok_or_else(plan_mismatch)?;
        let mut r = Ticket::new(p, i, dir, &calc.plan, c.ids.clone())?;
        let frozen = r.freeze(c, now())?;
        if !self
            .sync_cas(
                PAIRS,
                pair_query(p, None),
                doc! {"$set":{"pendingRequestId":&r.request_id}},
                tx,
            )
            .await?
        {
            return Err(receipt_busy());
        }
        self.sync_insert(TICKETS, json!(r), tx).await?;
        self.sync_insert(RESULTS, json!(frozen), tx).await?;
        Ok(r.response(p))
    }
    pub(super) async fn record_upload(
        &self,
        p: &Pair,
        result: &Applied,
        tx: &mut Tx,
    ) -> Result<()> {
        let r = &result.ticket;
        if !self.sync_cas(PAIRS,pair_query(p,None),doc!{"$set":{"baseGeneration":r.base_generation,"confirmedRevision":r.expected_local_revision,"confirmedDigest":&r.expected_local_digest}},tx).await?{return Err(err(409,"sync_revision_conflict","配对基线已变化"))}
        self.sync_insert(TICKETS, json!(r), tx).await?;
        self.sync_insert(HISTORY, json!(result.history), tx).await?;
        self.write_bases(p, &result.bases, tx).await
    }
}
