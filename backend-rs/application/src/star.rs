use serde_json::Value;
pub use yuanhub_domain::star::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Current,
    Patch,
    Rebuild,
    Points,
    Restore,
    Loadout,
    PutLoadout,
    Presets,
    PutPresets,
    Context,
    Complete,
    Receipt,
    Preview,
    Import,
    Pending,
    Confirm,
    Discard,
    FullSync,
    Scoped,
    Status,
    Read,
    Ops,
}
impl Op {
    pub fn scope(self) -> Option<i32> {
        match self {
            Self::FullSync | Self::Scoped | Self::Status => Some(30003),
            Self::Read => Some(30004),
            Self::Ops => Some(30005),
            _ => None,
        }
    }
    pub fn reads(self) -> bool {
        matches!(
            self,
            Self::Current
                | Self::Points
                | Self::Loadout
                | Self::Presets
                | Self::Context
                | Self::Receipt
                | Self::Pending
                | Self::Status
                | Self::Read
        )
    }
    pub fn schema(self) -> Error {
        let code = match self {
            Self::Complete => "star_completion_invalid_request",
            Self::PutLoadout => "star_loadout_invalid_snapshot",
            Self::PutPresets => "star_loadout_preset_invalid_snapshot",
            Self::Preview | Self::Import | Self::FullSync | Self::Scoped | Self::Ops => {
                "schema_validation_failed"
            }
            _ => "star_state_invalid_snapshot",
        };
        err(
            422,
            code,
            "Request body does not match the inventory schema",
        )
    }
}
pub struct Command {
    pub user: String,
    pub account: String,
    pub op: Op,
    pub id: String,
    pub body: Value,
}
#[async_trait::async_trait]
pub trait Store: Send + Sync {
    async fn connection(&self, secret: &str, scope: i32) -> Result<(String, String)>;
    async fn bound(&self, user: &str, account: &str) -> Result<()>;
    async fn execute(&self, c: Command) -> Result<Value>;
}
/// Shares the account lifecycle fence with recruitment. No recruitment data writes are authorized here.
#[async_trait::async_trait]
pub trait AccountFence: Send + Sync {
    type Tx: Send;
    async fn fence_star(
        &self,
        user: &str,
        account: &str,
        game: &str,
        tx: &mut Self::Tx,
    ) -> Result<()>;
}
