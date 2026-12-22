use crate::admin::{Authorization, SUPER};
use chrono::Utc;
use serde_json::{Value, json};
pub use yuanhub_domain::yearreview::*;

pub struct Scope<'a> {
    pub user: &'a str,
    pub id: &'a str,
    pub game: &'a str,
    pub period: Period,
}
#[async_trait::async_trait]
pub trait Store: Send + Sync {
    async fn account(&self, user: &str, id: &str) -> Read<Option<(String, String)>>;
    async fn journey(&self, s: &Scope<'_>) -> Read<Value>;
    async fn records(&self, s: &Scope<'_>) -> Read<Value>;
    async fn coins(&self, s: &Scope<'_>) -> Read<Value>;
    async fn snapshot(&self, s: &Scope<'_>) -> Read<Value>;
}
#[async_trait::async_trait]
pub trait Statistics: Send + Sync {
    async fn operators(&self, s: &Scope<'_>) -> Read<Value>;
    async fn hearts(&self, s: &Scope<'_>) -> Read<Value>;
    async fn draws(&self, s: &Scope<'_>) -> Read<(Value, Read<Value>)>;
}
fn section(name: &str, result: Read<Value>) -> Value {
    match result {
        Ok(data) => json!({"status":"ready","data":data,"error_code":null}),
        Err(_) => {
            json!({"status":"unavailable","data":null,"error_code":format!("{name}_unavailable")})
        }
    }
}
pub enum Error {
    Forbidden,
    Year,
    Missing,
    Storage,
}
pub async fn review(
    auth: &Authorization,
    store: &dyn Store,
    stats: &dyn Statistics,
    user: &str,
    id: &str,
    year: i32,
) -> Result<Value, Error> {
    #[cfg(feature = "parity-clock")]
    let now = crate::parity_time().map_err(|_| Error::Storage)?.unwrap_or_else(Utc::now);
    #[cfg(not(feature = "parity-clock"))]
    let now = Utc::now();
    if !player_window_open(year, now) {
        let roles = auth.roles(user).await.map_err(|_| Error::Storage)?;
        if !roles.contains(SUPER) && !roles.contains("PLATFORM_ADMIN") {
            return Err(Error::Forbidden);
        }
    }
    let period = Period::new(year, now).ok_or(Error::Year)?;
    let (name, game) = store
        .account(user, id)
        .await
        .map_err(|_| Error::Storage)?
        .filter(|(_, g)| yuanhub_domain::account::game(g).is_ok())
        .ok_or(Error::Missing)?;
    let s = Scope {
        user,
        id,
        game: &game,
        period,
    };
    let mut result = json!({"year":year,"timezone":"Asia/Shanghai","from_date":s.period.from,"through_date":s.period.through,"generated_at":now,"account":{"id":id,"name":name,"game":game}});
    result["journey"] = section("journey", store.journey(&s).await);
    result["records"] = section("records", store.records(&s).await);
    result["operators"] = section("operators", stats.operators(&s).await);
    result["baijinbi"] = section("baijinbi", store.coins(&s).await);
    result["inventory"] = section("inventory", store.snapshot(&s).await);
    result["hearts"] = section("hearts", stats.hearts(&s).await);
    let (recruitment, pulls) = match stats.draws(&s).await {
        Ok((r, p)) => (Ok(r), p),
        Err(_) => (Err(Unavailable), Err(Unavailable)),
    };
    result["recruitment"] = section("recruitment", recruitment);
    result["pulls"] = section("pulls", pulls);
    Ok(result)
}
