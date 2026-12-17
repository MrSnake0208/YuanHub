pub use yuanhub_domain::demo::{Create, Demo};
pub struct Storage;
#[async_trait::async_trait]
pub trait Store: Send + Sync {
    async fn insert(&self, request: Create) -> Result<Demo, Storage>;
    async fn get(&self, id: &str) -> Result<Option<Demo>, Storage>;
    async fn list(&self) -> Result<Vec<Demo>, Storage>;
}
