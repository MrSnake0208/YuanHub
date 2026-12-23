use crate::{account::*, auth::{Failure, Principal}};
use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

#[derive(Serialize, Deserialize, Clone)]
pub struct Target {
    pub hash: String,
    pub entity: String,
    pub identity: String,
}

pub struct Flow {
    pub id: String,
    pub choices: Vec<Target>,
    pub until: Time,
    pub selected: Option<Target>,
    pub version: Option<String>,
    pub confirmation: Option<String>,
    pub deadline: Option<Time>,
    pub status: String,
    pub completed: bool,
}

pub struct Selection {
    pub target: Target,
    pub confirmation: String,
    pub request: String,
    pub version: String,
    pub deadline: Time,
}

#[async_trait]
pub trait Revocations: Send + Sync {
    async fn verified(&self, id: String, user: &str, owner: &str, targets: Vec<Target>, until: Time, expires: Time) -> Result<()>;
    async fn choices(&self, owner: &str, selection: &str) -> Result<Flow>;
    async fn select(&self, id: &str, owner: &str, selection: Selection) -> Result<()>;
    async fn claim(&self, owner: &str, confirmation: &str) -> Result<(Flow, bool)>;
    async fn receipt(&self, owner: &str, request: &str) -> Result<Flow>;
}

fn random() -> String { URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>()) }
fn stamp(ms: i64) -> Result<Time> { Time::from_timestamp_millis(ms).ok_or(STORAGE) }

fn profiles(rows: &[Account], user: &str) -> Result<()> {
    let mut names = HashSet::new();
    let mut ids = HashSet::new();
    if rows.iter().any(|r| r.user != user || r.id.trim().is_empty() || r.name.trim().is_empty()
        || r.game.trim().is_empty() || !names.insert((r.game.trim(), r.name.trim())) || !ids.insert(&r.account))
    { return Err(Error(409, "ambiguous_profile", "暂时无法确认档案，请刷新后再试")); }
    Ok(())
}

fn result(flow: &Flow) -> &'static str {
    if flow.status == "completed" && flow.completed { return "completed"; }
    if flow.deadline.is_none_or(|d| d <= Utc::now()) || flow.confirmation.is_none() || flow.version.is_none() { return "unknown"; }
    match flow.status.as_str() { "processing" => "processing", "ready" => "not_submitted", _ => "unknown" }
}

impl Service {
    async fn binding(&self, p: &Principal, password: Option<String>) -> Result<String> {
        let fresh = self.users.auth.fresh_user(p).await.map_err(|e| if e == Failure::Storage { STORAGE } else { LOGIN })?;
        let (user, encoded) = self.users.store.password(&fresh.id).await.map_err(|_| STORAGE)?;
        if user.id != fresh.id || user.status <= 0 || user.password_changed != fresh.password_changed { return Err(LOGIN); }
        if let Some(raw) = password && !self.users.store.matches(raw, encoded.clone()).await.map_err(|_| STORAGE)? {
            return Err(Error(403, "verification_failed", "身份验证未通过"));
        }
        let changed = if user.password_changed == i64::MIN { "-1000000000-01-01T00:00:00Z".to_owned() }
            else { instant(stamp(user.password_changed)?) };
        let token = &p.access;
        Ok(hash(&[&self.versions.instance[0], &self.versions.instance[1], &token.sub,
            token.jti.as_deref().unwrap_or("null"), &token.refresh_iat.map_or_else(|| "null".into(), |n| n.to_string()),
            &instant(stamp(token.iat)?), &changed, &encoded]))
    }

    async fn bound(&self, p: &Principal, owner: &str) -> Result<()> {
        if self.binding(p, None).await? != owner { return Err(LOGIN); }
        Ok(())
    }

    async fn emergency(&self, row: &Account) -> Result<String> {
        row.grant.next()?;
        self.issue(row, self.system.snapshots.snapshot().await, "emergency", (&row.name, instant(row.created)))
    }

    async fn target(&self, p: &Principal, work: &mut dyn Work, target: &Target, expected: Option<&str>) -> Result<Account> {
        let rows = work.list(&p.user().id).await?;
        profiles(&rows, &p.user().id)?;
        let mut matches = rows.into_iter().filter(|r| r.id == target.entity);
        let row = matches.next().ok_or(ABSENT)?;
        if matches.next().is_some() { return Err(ABSENT); }
        if expected.is_some() { Versions::check(expected, &self.emergency(&row).await?)?; }
        if row.identity() != target.identity { return Err(REVISION); }
        Ok(row)
    }

    pub async fn verify(&self, p: &Principal, password: String) -> Result<Value> {
        let owner = self.binding(p, Some(password)).await?;
        let rows = self.store.work(false).await?.list(&p.user().id).await?;
        profiles(&rows, &p.user().id)?;
        let mut choices = vec![];
        let mut targets = vec![];
        for row in rows {
            let selection = random();
            choices.push(json!({"name":row.name,"game":row.game,"selection":selection}));
            targets.push(Target { hash: hash(&[&selection]), identity: row.identity(), entity: row.id });
        }
        if !targets.is_empty() {
            self.bound(p, &owner).await?;
            let now = Utc::now();
            let expiry = stamp(p.access.exp)?;
            self.store.verified(random(), &p.user().id, &owner, targets, expiry.min(now + TimeDelta::seconds(300)),
                expiry.min(now + TimeDelta::days(1))).await?;
        }
        Ok(Value::Array(choices))
    }

    pub async fn prepare(&self, p: &Principal, selection: &str) -> Result<Value> {
        let owner = self.binding(p, None).await?;
        let key = hash(&[selection]);
        let flow = self.store.choices(&owner, &key).await?;
        let mut targets = flow.choices.into_iter().filter(|t| t.hash == key);
        let target = targets.next().ok_or(ABSENT)?;
        if targets.next().is_some() { return Err(ABSENT); }
        let row = self.target(p, &mut *self.store.work(false).await?, &target, None).await?;
        let confirmation = random();
        let request = random();
        self.bound(p, &owner).await?;
        let now = Utc::now();
        let deadline = flow.until.min(now + TimeDelta::seconds(120));
        let valid = deadline.timestamp() - now.timestamp() - 1;
        if valid <= 0 { return Err(ABSENT); }
        self.store.select(&flow.id, &owner, Selection { target, confirmation: hash(&[&confirmation]),
            request: hash(&[&request]), version: self.emergency(&row).await?, deadline }).await?;
        Ok(json!({"name":row.name,"game":row.game,"confirmation":confirmation,"request":request,"valid_seconds":valid}))
    }

    async fn result_for_owner(&self, p: &Principal, flow: &Flow) -> Result<&'static str> {
        let target = flow.selected.as_ref().ok_or(ABSENT)?;
        if !self.store.work(false).await?.list(&p.user().id).await?.iter()
            .any(|a| a.id == target.entity && a.user == p.user().id) { return Err(ABSENT); }
        Ok(result(flow))
    }

    pub async fn confirm(&self, p: &Principal, confirmation: &str) -> Result<Value> {
        let owner = self.binding(p, None).await?;
        let key = hash(&[confirmation]);
        // A processing claim survives transaction failure. Never replay it against a newer grant.
        let (flow, claimed) = self.store.claim(&owner, &key).await?;
        if !claimed {
            if self.result_for_owner(p, &flow).await? == "completed" { return Ok(json!({"status":"completed"})); }
            return Err(Error(503, "receipt_required", "请核对本次结果"));
        }
        let mut work = self.store.work(true).await?;
        let target = flow.selected.as_ref().ok_or(ABSENT)?;
        let row = self.target(p, &mut *work, target, Some(flow.version.as_deref().ok_or(ABSENT)?)).await?;
        self.bound(p, &owner).await?;
        if flow.deadline.is_none_or(|d| d <= Utc::now()) { return Err(ABSENT); }
        work.share(&row, &row.grant.revoked()?).await?;
        self.bound(p, &owner).await?;
        work.complete(&flow.id, &owner, &key, target).await?;
        work.commit().await?;
        Ok(json!({"status":"completed"}))
    }

    pub async fn receipt(&self, p: &Principal, request: &str) -> Result<Value> {
        let owner = self.binding(p, None).await?;
        let flow = self.store.receipt(&owner, &hash(&[request])).await?;
        Ok(json!({"status":self.result_for_owner(p, &flow).await?}))
    }
}
