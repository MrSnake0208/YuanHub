use crate::account::Service;
use serde_json::{Value, json};
use uuid::Uuid;
use yuanhub_domain::stronghold::validate;

pub enum Error {
    Missing,
    Invalid(String),
    Conflict,
    Storage,
}
pub type Result<T> = std::result::Result<T, Error>;
#[async_trait::async_trait]
pub trait Store: Send + Sync {
    async fn game(&self, user: &str, id: &str) -> Result<String>;
    async fn load(&self, user: &str, id: &str) -> Result<Option<(i64, Value)>>;
    async fn replace(
        &self,
        user: &str,
        id: &str,
        game: &str,
        expected: i64,
        payload: String,
    ) -> Result<()>;
}
pub async fn record(
    store: &dyn Store,
    events: &Service,
    user: &str,
    id: &str,
    request: Option<Value>,
) -> Result<Value> {
    let game = store.game(user, id).await?;
    let (revision, mut content) = if let Some(request) = request {
        let (expected, content) = validate(request).map_err(Error::Invalid)?;
        store
            .replace(user, id, &game, expected, content.to_string())
            .await?;
        let revision = expected + 1;
        events
            .publish(
                user,
                id,
                "stronghold",
                &Uuid::new_v4().to_string(),
                json!({"revision":revision,"account_id":id}),
            )
            .await;
        (revision, content)
    } else {
        store
            .load(user, id)
            .await?
            .unwrap_or_else(|| (0, json!({"schema_version":1,"levels":{},"active":{}})))
    };
    if !content.is_object() {
        return Err(Error::Storage);
    }
    content["account_id"] = json!(id);
    content["revision"] = json!(revision);
    Ok(content)
}
