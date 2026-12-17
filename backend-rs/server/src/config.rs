//! Spring keys stay intact. Never derive Debug for configuration or include values in errors.
use serde_json::Value;
use std::{collections::BTreeMap, fs, io::ErrorKind, str::FromStr, time::Duration};
use yuanhub_api::{HttpOptions, limits::Limits};
use yuanhub_application::system::Info;

type Map = BTreeMap<String, String>;
type Result<T> = std::result::Result<T, &'static str>;
const BASE: &str = include_str!("../../resources/application.yml");
const LOCAL: &str = include_str!("../../resources/application-local.yml");
const TEMPLATE: &str = include_str!("../../resources/application-template.yml");

pub struct Properties {
    pub profiles: Vec<String>,
    values: Map,
}

pub struct Databases {
    pub maa_uri: String,
    pub hub_uri: String,
    pub redis_url: String,
    pub host: String,
    pub port: u16,
    pub database: i64,
    pub username: String,
    pub password: String,
}

fn flatten(values: &mut Map, key: &str, value: Value) {
    match value {
        Value::Object(fields) => {
            for (field, value) in fields {
                let name = if key.is_empty() { field } else { format!("{key}.{field}") };
                flatten(values, &name, value);
            }
        }
        Value::Array(items) => {
            // Spring replaces a sequence across profiles instead of appending to it.
            let prefix = format!("{key}.");
            values.retain(|k, _| !k.starts_with(&prefix));
            for (i, item) in items.into_iter().enumerate() {
                flatten(values, &format!("{key}.{i}"), item);
            }
        }
        Value::String(text) => { values.insert(key.to_owned(), text); }
        Value::Null => { values.insert(key.to_owned(), String::new()); }
        scalar => { values.insert(key.to_owned(), scalar.to_string()); }
    }
}

fn yaml(values: &mut Map, text: &str) -> Result<()> {
    let doc = yaml_serde::from_str(text).map_err(|_| "invalid application YAML")?;
    flatten(values, "", doc);
    Ok(())
}

fn override_for<'a>(env: &'a Map, key: &str) -> Option<&'a str> {
    let upper = key.to_ascii_uppercase().replace('.', "_");
    env.get(key).or_else(|| env.get(&upper.replace('-', "")))
        .or_else(|| env.get(&upper.replace('-', "_"))).map(String::as_str)
}

fn resolve<'a>(raw: &'a str, env: &'a Map, values: &'a Map, depth: u8) -> Result<&'a str> {
    let Some(expr) = raw.strip_prefix("${").and_then(|s| s.strip_suffix('}')) else {
        return Ok(raw);
    };
    if depth == 0 {
        return Err("cyclic application property");
    }
    let (key, fallback) = expr.split_once(':').map_or((expr, None), |(k, v)| (k, Some(v)));
    if !values.contains_key(key) && let Some(value) = override_for(env, key) {
        return Ok(value);
    }
    let next = values.get(key).map(String::as_str).or(fallback).ok_or("missing application property")?;
    resolve(next, env, values, depth - 1)
}

fn external(path: &str) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => Err("cannot read application YAML"),
    }
}

impl Properties {
    pub fn load(env: &Map) -> Result<Self> {
        Self::build(env, external)
    }

    fn build(env: &Map, read: impl Fn(&str) -> Result<Option<String>>) -> Result<Self> {
        let mut packaged = Map::new();
        yaml(&mut packaged, BASE)?;
        for (key, default) in [("yuanassist-recruitment-paused","true"),("yuanassist-recruitment-sync-write","false")] {
            packaged.entry(format!("share.openapi.{key}")).or_insert_with(|| default.into());
        }
        let sync_key = "share.openapi.yuanassist-recruitment-sync-actions";
        packaged.entry(sync_key.to_owned()).or_insert_with(|| yuanhub_application::recruitment::sync::ACTIONS.to_owned());
        let mut files = Map::new();
        for path in ["application.yml", "config/application.yml"] {
            if let Some(text) = read(path)? {
                yaml(&mut files, &text)?;
            }
        }
        let mut json = Map::new();
        if let Some(text) = env.get("SPRING_APPLICATION_JSON") {
            flatten(&mut json, "", serde_json::from_str(text).map_err(|_| "invalid SPRING_APPLICATION_JSON")?);
        }
        let key = "spring.profiles.active";
        let active = json.get(key).map(String::as_str).or_else(|| override_for(env, key))
            .or_else(|| files.get(key).map(String::as_str)).unwrap_or(&packaged[key]);
        let profiles: Vec<_> = active.split(',').map(str::trim).filter(|s| !s.is_empty())
            .map(str::to_owned).collect();
        for profile in &profiles {
            if !profile.bytes().all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c)) {
                return Err("invalid profile");
            }
            match profile.as_str() {
                "local" => yaml(&mut packaged, LOCAL)?,
                "template" => yaml(&mut packaged, TEMPLATE)?,
                _ => {}
            }
            for dir in ["", "config/"] {
                if let Some(text) = read(&format!("{dir}application-{profile}.yml"))? {
                    yaml(&mut files, &text)?;
                }
            }
        }
        packaged.extend(files);
        for (name, value) in env {
            if let Some((index, field)) = name.strip_prefix("SHARE_MAILS_").and_then(|s| s.split_once('_'))
                && index.parse::<usize>().is_ok()
            {
                packaged.insert(format!("share.mails.{index}.{}", field.to_ascii_lowercase()), value.clone());
            }
        }
        for (key, value) in &mut packaged {
            if let Some(replacement) = override_for(env, key) {
                *value = replacement.to_owned();
            }
        }
        packaged.extend(json);
        let mut values = Map::new();
        for (key, raw) in &packaged {
            values.insert(key.clone(), resolve(raw, env, &packaged, 8)?.to_owned());
        }
        Ok(Self { profiles, values })
    }

    pub fn active(&self, profile: &str) -> bool {
        self.profiles.iter().any(|s| s == profile)
    }

    pub fn get(&self, key: &str) -> &str {
        self.values.get(key).map(String::as_str).unwrap_or_default()
    }

    pub(crate) fn has_prefix(&self, prefix: &str) -> bool {
        self.values.keys().any(|key| key.starts_with(prefix))
    }

    pub fn parse<T: FromStr>(&self, key: &'static str) -> Result<T> {
        self.get(key).trim().parse().map_err(|_| key)
    }

    pub fn info(&self) -> Info {
        Info {
            title: self.get("share.info.title").into(),
            description: self.get("share.info.description").into(),
            version: self.get("share.info.version").into(),
            product_version: self.get("share.info.product-version").into(),
        }
    }

    pub fn databases(&self) -> Result<Databases> {
        let maa_uri = self.get("spring.data.mongodb.uri");
        if maa_uri.trim().is_empty() {
            return Err("missing spring.data.mongodb.uri");
        }
        Ok(Databases {
            maa_uri: maa_uri.to_owned(),
            hub_uri: self.get("share.mongo.hub-uri").into(),
            redis_url: self.get("spring.data.redis.url").into(),
            host: self.get("spring.data.redis.host").into(),
            port: self.parse("spring.data.redis.port")?,
            database: self.parse("spring.data.redis.database")?,
            username: self.get("spring.data.redis.username").into(),
            password: self.get("spring.data.redis.password").into(),
        })
    }

    pub fn http(&self) -> Result<HttpOptions> {
        Ok(HttpOptions {
            jwt_header: self.parse("share.jwt.header")?,
            internal_proxies: self.get("server.tomcat.remoteip.internal-proxies").into(),
            local_ready: self.active("local") && !self.active("prod"),
            compression: self.parse("server.compression.enabled")?,
            origins: self.get("share.cors.allowed-origin-patterns").into(),
            limits: Limits {
                file: size(self.get("spring.servlet.multipart.max-file-size"))?,
                multipart: size(self.get("spring.servlet.multipart.max-request-size"))?,
                form: size(self.get("server.tomcat.max-http-form-post-size"))?,
                parts: self.parse("server.tomcat.max-part-count")?,
            },
        })
    }

    pub fn shutdown_timeout(&self) -> Result<Duration> {
        let raw = self.get("spring.lifecycle.timeout-per-shutdown-phase");
        let (n, factor) = if let Some(n) = raw.strip_suffix("ms") {
            (n, 1)
        } else if let Some(n) = raw.strip_suffix('s') {
            (n, 1000)
        } else if let Some(n) = raw.strip_suffix('m') {
            (n, 60000)
        } else {
            (raw, 1)
        };
        n.parse::<u64>().ok().and_then(|n| n.checked_mul(factor)).map(Duration::from_millis)
            .ok_or("invalid shutdown timeout")
    }
}

fn size(raw: &str) -> Result<usize> {
    let end = raw.find(|c: char| !c.is_ascii_digit()).unwrap_or(raw.len());
    let (amount, unit) = raw.split_at(end);
    let factor = match unit {
        "" | "B" => 1,
        "KB" => 1024,
        "MB" => 1024 * 1024,
        "GB" => 1024 * 1024 * 1024,
        _ => return Err("invalid size unit"),
    };
    amount.parse::<usize>().ok().and_then(|n| n.checked_mul(factor)).ok_or("invalid size")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_defaults_and_nested_placeholders() {
        let env = Map::from([("SERVER_PORT".into(), "9000".into())]);
        let config = Properties::build(&env, |_| Ok(None)).unwrap();
        assert!(config.active("dev"));
        assert!(config.databases().is_err());
        assert_eq!(config.get("management.server.port"), "9000");
        assert_eq!(config.shutdown_timeout().unwrap(), Duration::from_secs(30));
        let http = config.http().unwrap();
        assert_eq!(http.limits.file, 12 * 1024 * 1024);
        assert_eq!(http.limits.multipart, 50 * 1024 * 1024);
        assert_eq!(http.limits.form, 30 * 1024);
        assert_eq!(http.limits.parts, 50);
    }

    #[test]
    fn profile_overlay_environment_and_json_precedence() {
        let mut env = Map::from([
            ("SPRING_PROFILES_ACTIVE".into(), "local".into()),
            ("SHARE_MONGO_HUB_URI".into(), String::new()),
            ("YUANHUB_BACKEND_VERSION".into(), "v1".into()),
            ("SERVER_PORT".into(), "9000".into()),
            ("SPRING_APPLICATION_JSON".into(), r#"{"server":{"port":9001}}"#.into()),
        ]);
        let config = Properties::build(&env, |file| {
            Ok((file == "config/application-local.yml").then(|| "server.port: 8999".into()))
        }).unwrap();
        assert!(config.http().unwrap().local_ready);
        assert_eq!(config.get("server.port"), "9001");
        assert_eq!(config.get("management.server.port"), "9001");
        assert_eq!(config.info().version, "v1");
        assert!(config.databases().unwrap().hub_uri.is_empty());
        env.insert("SPRING_PROFILES_ACTIVE".into(), "local,prod".into());
        let config = Properties::build(&env, |_| Ok(None)).unwrap();
        assert!(!config.http().unwrap().local_ready);
    }
}
