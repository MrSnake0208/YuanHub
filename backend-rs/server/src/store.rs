use crate::config::Databases;
use async_trait::async_trait;
use mongodb::{Client, Database, IndexModel, bson::doc, options::{ClientOptions, IndexOptions}};
use redis::{IntoConnectionInfo, RedisConnectionInfo, RedisResult, aio::ConnectionManager, cmd};
use std::time::Duration;
use yuanhub_application::clients::{MAX_VERSIONS, VersionStore};

pub struct Stores {
    pub maa: Database,
    pub hub: Database,
    pub redis: ConnectionManager,
}

// Each batch belongs to one startup phase. Never overlap legacy cleanup,
// seeding or readiness with unfinished index builds.
#[derive(Default)]
pub(crate) struct Indexes(indexmap::IndexMap<&'static str, Vec<IndexModel>>);

impl Indexes {
    pub fn add(&mut self, table: &'static str, index: IndexModel) {
        self.0.entry(table).or_default().push(index);
    }

    pub async fn create(self, db: &Database) -> mongodb::error::Result<()> {
        let build = async |(table, indexes): (&str, Vec<IndexModel>)| {
            db.collection::<mongodb::bson::Document>(table).create_indexes(indexes).await
        };
        // Limit concurrent Mongo builds to two independent collections. Await
        // both even on error, then propagate failures in declaration order.
        let mut batches = self.0.into_iter();
        while let Some(first) = batches.next() {
            if let Some(second) = batches.next() {
                let (a, b) = tokio::join!(biased; build(first), build(second));
                a?;
                b?;
            } else {
                build(first).await?;
            }
        }
        Ok(())
    }
}

// Spring @Indexed uses the property path, including the parent of an embedded field.
pub(crate) fn ascending(field: &str) -> IndexModel {
    IndexModel::builder().keys(doc! { (field): 1 })
        .options(IndexOptions::builder().name(field.to_owned()).build()).build()
}

async fn mongo(uri: &str) -> Result<Client, &'static str> {
    let mut options = ClientOptions::parse(uri).await.map_err(|_| "invalid Mongo configuration")?;
    let max = options.max_pool_size.filter(|&n| n > 0).unwrap_or(100);
    options.min_pool_size.get_or_insert(max.min(5));
    options.max_idle_time.get_or_insert(Duration::from_secs(300));
    // Keep compression opt-in via the URI. Most authenticated reads exchange
    // multiple small messages where per-message zlib costs more than it saves.
    Client::with_options(options).map_err(|_| "cannot initialize Mongo client")
}

fn redis(config: &Databases) -> RedisResult<ConnectionManager> {
    let info = if !config.redis_url.is_empty() {
        config.redis_url.as_str().into_connection_info()?
    } else {
        let mut settings = RedisConnectionInfo::default().set_db(config.database);
        if !config.username.is_empty() {
            settings = settings.set_username(&config.username);
        }
        if !config.password.is_empty() {
            settings = settings.set_password(&config.password);
        }
        (config.host.as_str(), config.port).into_connection_info()?.set_redis_settings(settings)
    };
    redis::Client::open(info)?.get_connection_manager_lazy(Default::default())
}

impl Stores {
    pub async fn connect(config: &Databases) -> Result<Self, &'static str> {
        let primary = mongo(&config.maa_uri).await?;
        let maa = primary.default_database().unwrap_or_else(|| primary.database("MaaBackend"));
        let hub = if config.hub_uri.trim().is_empty() {
            primary.database("HubBackend")
        } else {
            // Exact same URI reuses both the client and its explicit database name.
            let client = if config.hub_uri.trim() == config.maa_uri.trim() {
                primary
            } else {
                mongo(&config.hub_uri).await?
            };
            client.default_database().unwrap_or_else(|| client.database("HubBackend"))
        };
        let redis = redis(config).map_err(|_| "invalid Redis configuration")?;
        Ok(Self { maa, hub, redis })
    }
}

pub struct ClientVersions(pub ConnectionManager);

impl ClientVersions {
    async fn write(&self, key: &str, version: &str, count: i64) -> RedisResult<()> {
        let mut conn = self.0.clone();
        if !cmd("HEXISTS").arg(key).arg(version).query_async::<bool>(&mut conn).await?
            && cmd("HLEN").arg(key).query_async::<usize>(&mut conn).await? >= MAX_VERSIONS
        {
            tracing::info!("daily version limit reached");
            return Ok(());
        }
        cmd("HINCRBY").arg(key).arg(version).arg(count).query_async::<i64>(&mut conn).await?;
        if cmd("EXPIRE").arg(key).arg(8 * 86_400).query_async::<bool>(&mut conn).await.is_err() {
            tracing::warn!("failed to expire client version counts");
        }
        Ok(())
    }
}

#[async_trait]
impl VersionStore for ClientVersions {
    async fn entries(&self, date: &str) -> Vec<(String, String)> {
        let key = format!("yuanhub:client-version:{date}");
        cmd("HGETALL").arg(key).query_async(&mut self.0.clone()).await.unwrap_or_else(|_| {
            tracing::warn!("failed to read client version counts");
            Vec::new()
        })
    }

    async fn increment(&self, date: &str, version: &str, count: i64) -> bool {
        if self.write(&format!("yuanhub:client-version:{date}"), version, count).await.is_err() {
            tracing::warn!("failed to increment client version count");
            return false;
        }
        true
    }
}
