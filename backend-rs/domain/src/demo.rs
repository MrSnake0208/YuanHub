use chrono::{DateTime, Utc};
use serde::Serialize;

pub struct Create {
    pub name: String,
    pub description: Option<String>,
}
impl Create {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.name.trim().is_empty() {
            return Err("name 不能为空");
        }
        if self.name.encode_utf16().count() > 50 {
            return Err("name 最长 50 个字符");
        }
        if self
            .description
            .as_ref()
            .is_some_and(|s| s.encode_utf16().count() > 200)
        {
            return Err("description 最长 200 个字符");
        }
        Ok(())
    }
}
#[derive(Serialize)]
pub struct Demo {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}
