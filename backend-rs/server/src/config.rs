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
        Value::Array(items) if matches!(key, "spring.profiles.active"
            | "management.endpoints.web.exposure.include"
            | "management.endpoint.health.group.readiness.include"
            | "share.cors.allowed-origin-patterns") => {
            values.insert(key.into(), items.into_iter()
                .map(|item| item.as_str().unwrap_or_default().to_owned()).collect::<Vec<_>>().join(","));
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

fn resolve(raw: &str, env: &Map, values: &Map, depth: u8) -> Result<String> {
    let mut rest = raw;
    let mut result = String::new();
    while let Some((before, tail)) = rest.split_once("${") {
        if depth == 0 {
            return Err("cyclic application property");
        }
        result.push_str(before);
        let mut nesting = 0;
        let mut separator = None;
        let end = tail.char_indices().find_map(|(i, ch)| {
            match ch {
                '{' => nesting += 1,
                '}' if nesting == 0 => return Some(i),
                '}' => nesting -= 1,
                ':' if nesting == 0 && separator.is_none() => separator = Some(i),
                _ => (),
            }
            None
        }).ok_or("invalid application placeholder")?;
        let key = resolve(&tail[..separator.unwrap_or(end)], env, values, depth - 1)?;
        let next = values.get(&key).map(String::as_str)
            .or_else(|| override_for(env, &key))
            .or_else(|| separator.map(|i| &tail[i+1..end]))
            .ok_or("missing application property")?;
        result.push_str(&resolve(next, env, values, depth - 1)?);
        rest = &tail[end+1..];
    }
    result.push_str(rest);
    Ok(result)
}

fn load_files(files: &mut Map, dirs: &[String], suffix: &str, read: &impl Fn(&str) -> Result<Option<String>>) -> Result<()> {
    for dir in dirs {
        for ext in ["yaml", "yml", "properties"] {
            let file = format!("{dir}application{suffix}.{ext}");
            let Some(text) = read(&file)? else { continue };
            if ext == "properties" {
                for line in text.lines().map(str::trim).filter(|s| !s.is_empty() && !s.starts_with(['#','!'])) {
                    let (k,v) = line.split_once(['=', ':']).ok_or("invalid properties line")?;
                    files.insert(k.trim().into(),v.trim().into());
                }
            } else {
                yaml(files, &text)?;
            }
        }
    }
    Ok(())
}

fn normalized(key: &str) -> String {
    key.to_ascii_lowercase().replace(['-', '_'], "")
}

fn overlay(values: &mut Map, source: Map) {
    let known: Map = values.keys().map(|k| (normalized(k), k.clone())).collect();
    for (key, value) in source {
        values.insert(known.get(&normalized(&key)).cloned().unwrap_or(key), value);
    }
}

fn external(path: &str) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => Err("cannot read application configuration"),
    }
}

impl Properties {
    pub fn load(env: &Map) -> Result<Self> {
        let mut cli = Map::new();
        for arg in std::env::args().skip(1) {
            let (k,v) = arg.strip_prefix("--").and_then(|a| a.split_once('='))
                .filter(|(k,_)| !k.is_empty()).ok_or("expected --property=value")?;
            cli.insert(k.into(),v.into());
        }
        Self::build(env, cli, external)
    }

    pub(crate) fn build(env: &Map, mut cli: Map, read: impl Fn(&str) -> Result<Option<String>>) -> Result<Self> {
        let mut packaged = Map::new();
        yaml(&mut packaged, BASE)?;
        packaged.entry("share.growth.export-users".to_owned()).or_default();
        for (key, default) in [("yuanassist-recruitment-paused","true"),("yuanassist-recruitment-sync-write","false")] {
            packaged.entry(format!("share.openapi.{key}")).or_insert_with(|| default.into());
        }
        let sync_key = "share.openapi.yuanassist-recruitment-sync-actions";
        packaged.entry(sync_key.to_owned()).or_insert_with(|| yuanhub_application::recruitment::sync::ACTIONS.to_owned());
        let mut json = Map::new();
        let cli_json = cli.remove("spring.application.json");
        if let Some(text) = cli_json.as_ref().or_else(|| env.get("SPRING_APPLICATION_JSON")) {
            flatten(&mut json, "", serde_json::from_str(text).map_err(|_| "invalid SPRING_APPLICATION_JSON")?);
        }
        let setting = |key: &str| cli.get(key).or_else(|| json.get(key)).map(String::as_str).or_else(|| override_for(env,key));
        let mut dirs = vec![String::new(), "config/".into()];
        if let Some(extra) = setting("spring.config.additional-location") {
            for raw in extra.split(',').map(str::trim) {
                let dir = raw.strip_prefix("optional:").unwrap_or(raw);
                let dir = dir.strip_prefix("file:").unwrap_or(dir);
                if !dir.ends_with('/') || dir.contains(':') { return Err("expected a local configuration directory"); }
                dirs.push(dir.to_owned());
            }
        }
        let mut files = Map::new();
        load_files(&mut files, &dirs, "", &read)?;
        let key = "spring.profiles.active";
        let active = setting(key).or_else(|| files.get(key).map(String::as_str)).unwrap_or(&packaged[key]);
        let active = resolve(active, env, &files, 16)?;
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
            load_files(&mut files, &dirs, &format!("-{profile}"), &read)?;
        }
        overlay(&mut packaged, files);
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
        overlay(&mut packaged, json);
        overlay(&mut packaged, cli);
        let mut values = Map::new();
        for (key, raw) in &packaged {
            values.insert(key.clone(), resolve(raw, env, &packaged, 16)?);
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

    pub fn parse<T: FromStr + 'static>(&self, key: &'static str) -> Result<T> {
        let value = self.get(key).trim();
        if std::any::TypeId::of::<T>() == std::any::TypeId::of::<bool>() {
            return match value.to_ascii_lowercase().as_str() {
                "true" | "1" | "on" | "yes" => "true",
                "false" | "0" | "off" | "no" => "false",
                _ => return Err(key),
            }.parse().map_err(|_| key);
        }
        value.parse().map_err(|_| key)
    }

    pub fn scheduled(&self) -> Result<bool> {
        Ok(!cfg!(test) && !self.active("test") && !self.active("agent-test")
            && !self.parse::<bool>("share.agent-test.enabled")? && self.parse("share.scheduling.enabled")?)
    }

    pub fn size(&self, key: &str) -> Result<usize> {
        size(self.get(key))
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
            api_docs: self.parse("springdoc.api-docs.enabled")?,
            swagger_ui: self.parse("springdoc.swagger-ui.enabled")?,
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
        let raw = self.get("spring.lifecycle.timeout-per-shutdown-phase").trim().to_ascii_lowercase();
        let raw = raw.as_str();
        let (n, factor) = if let Some(n) = raw.strip_suffix("ms") {
            (n, 1)
        } else if let Some(n) = raw.strip_suffix('s') {
            (n, 1000)
        } else if let Some(n) = raw.strip_suffix('m') {
            (n, 60000)
        } else if let Some(n) = raw.strip_suffix('h') {
            (n, 3600000)
        } else {
            (raw, 1)
        };
        n.trim().parse::<u64>().ok().and_then(|n| n.checked_mul(factor)).map(Duration::from_millis)
            .ok_or("invalid shutdown timeout")
    }
}

fn size(raw: &str) -> Result<usize> {
    let raw = raw.trim().to_ascii_uppercase();
    let end = raw.find(|c: char| !c.is_ascii_digit()).unwrap_or(raw.len());
    let (amount, unit) = raw.split_at(end);
    let factor = match unit.trim() {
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
        let config = Properties::build(&env, Map::new(), |_| Ok(None)).unwrap();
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
    fn cleanup_pauses_are_independent_and_reject_invalid_values() {
        let load = |env: Map| Properties::build(&env, Map::new(), |_| Ok(None)).unwrap();
        let media = "share.media.cleanup-paused";
        let closure = "share.account-closure.paused";
        for (name, key, other) in [
            ("SHARE_MEDIA_CLEANUP_PAUSED", media, closure),
            ("SHARE_ACCOUNT_CLOSURE_PAUSED", closure, media),
        ] {
            assert!(!load(Map::new()).parse::<bool>(key).unwrap());
            let env = |value: &str| Map::from([(name.into(), value.into())]);
            let paused = load(env("true"));
            assert!(paused.parse::<bool>(key).unwrap());
            assert!(!paused.parse::<bool>(other).unwrap());
            assert!(paused.parse::<bool>("share.scheduling.enabled").unwrap());
            assert!(load(env("invalid")).parse::<bool>(key).is_err());
        }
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
        let config = Properties::build(&env, Map::new(), |file| {
            Ok((file == "config/application-local.yml").then(|| "server.port: 8999".into()))
        }).unwrap();
        assert!(config.http().unwrap().local_ready);
        assert_eq!(config.get("server.port"), "9001");
        assert_eq!(config.get("management.server.port"), "9001");
        assert_eq!(config.info().version, "v1");
        assert!(config.databases().unwrap().hub_uri.is_empty());
        env.insert("SPRING_PROFILES_ACTIVE".into(), "local,prod".into());
        let config = Properties::build(&env, Map::new(), |_| Ok(None)).unwrap();
        assert!(!config.http().unwrap().local_ready);
    }
}
