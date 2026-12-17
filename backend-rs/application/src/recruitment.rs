use crate::admin::{Authorization, Permission};
use serde_json::Value;
use std::collections::HashMap;
pub use yuanhub_domain::recruitment::*;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Public,
    Export,
    ImportPreview,
    ImportCommit,
    SyncBatches,
    UndoPreview,
    UndoCommit,
    Archive,
    Events,
    Batches,
    Command,
    List,
    Create,
    Update,
    Import,
    Me,
    Access,
    Mode,
    Users,
    Grant,
    Revoke,
}
pub struct Request {
    pub op: Op,
    pub actor: String,
    pub id: String,
    pub query: HashMap<String, String>,
    pub body: Value,
}
impl Request {
    pub fn param(&self, k: &str) -> Option<&str> {
        self.query.get(k).map(String::as_str)
    }
    pub fn required(&self, k: &str) -> Result<&str> {
        self.param(k).ok_or_else(binding)
    }
    pub fn int(&self, k: &str, d: i32) -> Result<i32> {
        self.param(k).filter(|s| !s.is_empty()).map_or(Ok(d), |s| {
            s.split(',')
                .next()
                .unwrap_or("")
                .trim()
                .parse()
                .map_err(|_| binding())
        })
    }
}
#[async_trait::async_trait]
pub trait Store: Send + Sync {
    async fn execute(&self, c: Request) -> Result<Value>;
}
pub async fn execute(store: &dyn Store, auth: &Authorization, c: Request) -> Result<Value> {
    use Op::*;
    if c.op != Public && c.actor.is_empty() {
        return Err(err(401, "unauthorized", "请先登录"));
    }
    let rule = match c.op {
        Public => {
            game(c.required("game")?)?;
            None
        }
        ImportPreview | ImportCommit | SyncBatches | UndoPreview | UndoCommit | Export
        | Archive | Events | Batches | Command => None,
        Me => {
            if !auth.active(&c.actor).await.map_err(|_| storage())? {
                return Err(err(
                    401,
                    "recruitment_account_unavailable",
                    "账号不可用，请重新登录或联系管理员。",
                ));
            }
            None
        }
        List | Create | Update | Import => {
            Some((Permission::Recruitment, "需要招募卡池目录管理权限"))
        }
        Access | Mode | Users | Grant | Revoke => {
            Some((Permission::RecruitmentAccess, "需要招募档案访问管理权限"))
        }
    };
    if let Some((permission, msg)) = rule
        && !auth
            .has_permission(&c.actor, permission)
            .await
            .map_err(|_| storage())?
    {
        return Err(err(403, "forbidden", msg));
    }
    store.execute(c).await
}

// Only the open API adapter may supply a principal after checking the read scope.
// The write ceiling must be evaluated against the live connection and exact pair.
pub struct Principal {
    pub user: String,
    pub account: String,
    pub connection: String,
    pub version: i64,
    pub existing_pairs_only: bool,
}
#[async_trait::async_trait]
pub trait SyncAuthorization<T: Send>: Send + Sync {
    async fn can_upload(&self, p: &Principal, pair: &str, tx: &mut T) -> Result<bool>;
}
pub enum SyncCall {
    Pair(Vec<u8>),
    Preview(Vec<u8>),
    Page(Vec<u8>),
    Commit(Vec<u8>),
    Ack(Vec<u8>),
    Receipt {
        pair: String,
        epoch: String,
        request: String,
    },
    Document {
        pair: String,
        epoch: String,
        request: String,
        result: String,
    },
}
pub enum SyncResponse {
    Json(Value),
    Document(Vec<u8>),
}
#[async_trait::async_trait]
pub trait SyncStore: Send + Sync {
    type Tx: Send;
    async fn synchronize(
        &self,
        principal: &Principal,
        auth: &dyn SyncAuthorization<Self::Tx>,
        call: SyncCall,
    ) -> Result<SyncResponse>;
}
