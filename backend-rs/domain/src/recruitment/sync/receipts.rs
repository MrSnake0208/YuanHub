use super::*;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Commit {
    pub protocol: String,
    pub request_id: String,
    pub pair_id: String,
    pub binding_epoch: String,
    pub preview_id: String,
    pub plan_hash: String,
    pub expected_base_generation: i64,
    pub expected_hub_revision: i64,
    pub local_revision: i64,
    pub local_digest: String,
}
impl Commit {
    pub fn validate(&self) -> Result<()> {
        if self.protocol != PROTOCOL
            || self.expected_base_generation < 0
            || self.expected_hub_revision < 0
            || !(0..i64::MAX).contains(&self.local_revision)
            || [
                &self.request_id,
                &self.pair_id,
                &self.binding_epoch,
                &self.preview_id,
            ]
            .iter()
            .any(|k| !uuid(k))
        {
            return Err(invalid("提交请求的标识或版本不正确"));
        }
        Ok(())
    }
    pub fn rebuild(&self, p: &Pair, preview: &Preview, v: &Value) -> Result<Phone> {
        if self.expected_base_generation != p.base_generation
            || v["hub_revision"] != self.expected_hub_revision
            || v["base_generation"] != self.expected_base_generation
        {
            return Err(err(409, "sync_revision_conflict", "档案或基线版本不符"));
        }
        let dir = s(&v["direction"]);
        if v["local_digest"] != self.local_digest
            || v["local_revision"] != self.local_revision
            || v["plan_hash"] != self.plan_hash
            || self.request_id == preview.request_id
            || !matches!(dir, "download" | "upload" | "normalize")
        {
            return Err(plan_mismatch());
        }
        if v["can_commit"] != true {
            return Err(if dir == "upload" {
                unsupported()
            } else {
                plan_mismatch()
            });
        }
        let legacy = dir == "normalize";
        Phone::read(
            SyncInput {
                protocol: PROTOCOL.into(),
                request_id: preview.request_id.clone(),
                expected_account_id: p.account_id.clone(),
                game: p.game.clone(),
                local_archive_id: p.local_archive_id.clone(),
                replica_id: p.replica_id.clone(),
                local_revision: self.local_revision,
                local_digest: self.local_digest.clone(),
                format: if legacy { "legacy" } else { SCHEMA }.into(),
                document: (!legacy).then(|| preview.frozen_input.clone()),
                legacy_payload: legacy.then(|| preview.frozen_input.clone()),
                pair_id: Some(p.pair_id.clone()),
                binding_epoch: Some(p.binding_epoch.clone()),
                direction: Some(dir.into()),
                selection_ids: v["groups"]
                    .as_array()
                    .ok_or_else(storage)?
                    .iter()
                    .filter_map(|g| g["selected_id"].as_str().map(str::to_string))
                    .collect(),
                preview_id: Some(preview.preview_id.clone()),
            },
            false,
        )
    }
}
pub fn unsupported() -> Error {
    err(
        403,
        "sync_upload_unsupported",
        "当前选择未开放或依赖不一致，请重新核对",
    )
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ack {
    pub protocol: String,
    pub request_id: String,
    pub pair_id: String,
    pub binding_epoch: String,
    pub result_id: String,
    pub result_digest: String,
    pub outcome: String,
    #[serde(deserialize_with = "nullable")]
    pub applied_local_revision: Option<i64>,
}
impl Ack {
    pub fn validate(&self) -> Result<()> {
        if self.protocol != PROTOCOL
            || !matches!(self.outcome.as_str(), "applied" | "stale")
            || (self.outcome == "applied") != self.applied_local_revision.is_some()
            || [
                &self.request_id,
                &self.pair_id,
                &self.binding_epoch,
                &self.result_id,
            ]
            .iter()
            .any(|k| !uuid(k))
        {
            return Err(invalid("回执确认参数不正确"));
        }
        Ok(())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub protocol: String,
    pub pair_id: String,
    pub binding_epoch: String,
    pub preview_id: String,
    pub page: i32,
}
impl Page {
    pub fn validate(&self) -> Result<()> {
        if self.protocol != PROTOCOL
            || self.page < 0
            || [&self.pair_id, &self.binding_epoch, &self.preview_id]
                .iter()
                .any(|k| !uuid(k))
        {
            return Err(invalid("分页请求不正确"));
        }
        Ok(())
    }
}
pub fn page(mut v: Value, index: usize, can_upload: bool) -> Result<Value> {
    let groups = v["groups"].as_array_mut().ok_or_else(storage)?;
    let count = groups.len().div_ceil(50).max(1);
    if index >= count {
        return Err(invalid("预览页码越界"));
    }
    groups.truncate((index + 1) * 50);
    groups.drain(..index * 50);
    if !can_upload && v["direction"] == "upload" {
        v["can_commit"] = json!(false)
    }
    v["page"] = json!(index);
    v["page_count"] = json!(count);
    Ok(v)
}
#[derive(Deserialize, Serialize)]
pub struct Preview {
    pub preview_id: String,
    pub user_id: String,
    pub account_id: String,
    pub pair_id: String,
    pub request_id: String,
    pub request_hash: String,
    pub slot: i32,
    pub frozen_input: String,
    pub response_json: String,
    pub expires_at: DateTime<Utc>,
}
impl Preview {
    pub fn load(&self, user: &str, account: &str, pair: &str, now: DateTime<Utc>) -> Result<Value> {
        if self.user_id != user
            || self.account_id != account
            || self.pair_id != pair
            || self.expires_at <= now
        {
            return Err(expired());
        }
        serde_json::from_str(&self.response_json).map_err(|_| storage())
    }
}
#[derive(Deserialize, Serialize)]
pub struct Ticket {
    pub sync_batch_id: String,
    pub user_id: String,
    pub account_id: String,
    pub connection_id: String,
    pub pair_id: String,
    pub binding_epoch: String,
    pub request_id: String,
    pub request_hash: String,
    pub preview_id: String,
    pub plan_hash: String,
    pub direction: String,
    pub hub_revision: i64,
    pub base_generation: i64,
    pub expected_local_revision: i64,
    pub expected_local_digest: String,
    pub result_id: Option<String>,
    pub result_digest: Option<String>,
    pub result_expires_at: Option<DateTime<Utc>>,
    pub group_ids: Vec<String>,
    pub pending_counts: IndexMap<String, i32>,
    #[serde(default = "waiting")]
    pub status: String,
    pub ack_hash: Option<String>,
}
fn waiting() -> String {
    "WAITING_LOCAL".into()
}
#[derive(Deserialize, Serialize)]
pub struct Frozen {
    pub result_id: String,
    pub pair_id: String,
    pub request_id: String,
    pub document: String,
    pub base_delta_json: String,
    pub expires_at: DateTime<Utc>,
}
pub fn not_found() -> Error {
    err(404, "sync_request_not_found", "未找到当前配对的同步请求")
}
pub fn gone() -> Error {
    err(410, "sync_result_expired", "候选结果已失效，请重新核对")
}
pub fn ack_conflict() -> Error {
    err(409, "sync_ack_conflict", "确认与原请求或已应用结果不符")
}
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
impl Ticket {
    pub fn new(p: &Pair, i: &Commit, dir: &str, plan: &Plan, ids: Vec<String>) -> Result<Self> {
        Ok(Self {
            sync_batch_id: new_id(),
            user_id: p.user_id.clone(),
            account_id: p.account_id.clone(),
            connection_id: p.connection_id.clone(),
            pair_id: p.pair_id.clone(),
            binding_epoch: p.binding_epoch.clone(),
            request_id: i.request_id.clone(),
            request_hash: digest::sync(i)?,
            preview_id: i.preview_id.clone(),
            plan_hash: i.plan_hash.clone(),
            direction: dir.into(),
            hub_revision: i.expected_hub_revision,
            base_generation: p.base_generation,
            expected_local_revision: i.local_revision,
            expected_local_digest: i.local_digest.clone(),
            result_id: None,
            result_digest: None,
            result_expires_at: None,
            pending_counts: plan.pending(&ids),
            group_ids: ids,
            status: waiting(),
            ack_hash: None,
        })
    }
    pub fn freeze(&mut self, c: Candidate, now: DateTime<Utc>) -> Result<Frozen> {
        let id = new_id();
        let expires = now + chrono::Duration::days(1);
        let delta = digest::string(&c.bases)?;
        size(delta.len(), 8 * 1024 * 1024)?;
        self.result_id = Some(id.clone());
        self.result_digest = Some(c.digest());
        self.result_expires_at = Some(expires);
        Ok(Frozen {
            result_id: id,
            pair_id: self.pair_id.clone(),
            request_id: self.request_id.clone(),
            document: c.document,
            base_delta_json: delta,
            expires_at: expires,
        })
    }
    pub fn check(&self, p: &Pair) -> Result<()> {
        if self.pair_id != p.pair_id
            || self.binding_epoch != p.binding_epoch
            || self.connection_id != p.connection_id
            || self.user_id != p.user_id
            || self.account_id != p.account_id
            || !matches!(self.direction.as_str(), "download" | "normalize" | "upload")
        {
            return Err(not_found());
        }
        Ok(())
    }
    pub fn check_result(&self, id: &str, now: DateTime<Utc>) -> Result<()> {
        if self.result_id.as_deref() != Some(id) {
            return Err(not_found());
        }
        if self.status != "WAITING_LOCAL" || self.result_expires_at.is_none_or(|x| x <= now) {
            return Err(gone());
        }
        Ok(())
    }
    pub fn verify(&self, result: &Frozen) -> Result<()> {
        if self.result_expires_at != Some(result.expires_at)
            || self.result_digest.as_ref() != Some(&digest::raw(&result.document))
        {
            return Err(err(409, "sync_digest_mismatch", "候选结果校验失败"));
        }
        Ok(())
    }
    pub fn retry_ack(&self, p: &Pair, i: &Ack) -> Result<bool> {
        if self.result_id.as_ref() != Some(&i.result_id)
            || self.result_digest.as_ref() != Some(&i.result_digest)
        {
            return Err(ack_conflict());
        }
        if let Some(h) = &self.ack_hash {
            return if h == &digest::sync(i)? {
                Ok(true)
            } else {
                Err(ack_conflict())
            };
        }
        if self.status == "EXPIRED" {
            return Err(gone());
        }
        if p.pending_request_id.as_ref() != Some(&self.request_id)
            || p.base_generation != self.base_generation
            || self.status != "WAITING_LOCAL"
        {
            return Err(ack_conflict());
        }
        if i.applied_local_revision
            .is_some_and(|n| n <= self.expected_local_revision || n == i64::MAX)
        {
            return Err(invalid("应用后的本机版本必须递增"));
        }
        Ok(false)
    }
    pub fn acknowledge(&mut self, i: &Ack, delta: &[Base]) -> Result<()> {
        if delta.iter().any(|b| b.pair_id != self.pair_id) {
            return Err(ack_conflict());
        }
        self.ack_hash = Some(digest::sync(i)?);
        self.status = if i.applied_local_revision.is_some() {
            "ACKNOWLEDGED"
        } else {
            "STALE"
        }
        .into();
        if !delta.is_empty() {
            self.base_generation = self
                .base_generation
                .checked_add(1)
                .ok_or_else(ack_conflict)?
        }
        Ok(())
    }
    pub fn ack_response(&self) -> Value {
        json!({"request_id":self.request_id,"result_id":self.result_id,"acknowledged":true,"status":self.status,"base_generation":self.base_generation,"pending_counts":self.pending_counts})
    }
    pub fn response(&self, p: &Pair) -> Value {
        let applied = matches!(self.status.as_str(), "COMMITTED" | "ACKNOWLEDGED");
        json!({"protocol":PROTOCOL,"request_id":self.request_id,"pair_id":p.pair_id,"binding_epoch":p.binding_epoch,"account_id":p.account_id,"game":p.game,"local_archive_id":p.local_archive_id,"replica_id":p.replica_id,"direction":self.direction,"plan_hash":self.plan_hash,"status":self.status,"sync_batch_id":self.sync_batch_id,"hub_revision":self.hub_revision,"base_generation":self.base_generation,"applied_ids":if applied{self.group_ids.as_slice()}else{&[]},"requires_local_apply":self.status=="WAITING_LOCAL","expected_local_revision":self.expected_local_revision,"expected_local_digest":self.expected_local_digest,"result_id":self.result_id,"result_digest":self.result_digest,"result_expires_at":self.result_expires_at,"pending_counts":self.pending_counts})
    }
}
