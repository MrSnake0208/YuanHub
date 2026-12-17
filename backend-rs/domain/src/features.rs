use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const REGISTRY: &str = include_str!("../../../backend/src/main/resources/yuanhub/feature-settings.tsv");
const PRESET: &str = "YUANHUB_FEATURE_PRESET";
const PROFILE: &str = "YUANHUB_INSTANCE_PROFILE";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShareMode {
    Full,
    Structured,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Value {
    Flag(bool),
    Mode(ShareMode),
}

impl Value {
    fn parse(kind: &str, raw: &str) -> Result<Self, &'static str> {
        match (kind, raw) {
            ("BOOL", "true") => Ok(Self::Flag(true)),
            ("BOOL", "false") => Ok(Self::Flag(false)),
            ("ENUM(full|structured|disabled)", "full") => Ok(Self::Mode(ShareMode::Full)),
            ("ENUM(full|structured|disabled)", "structured") => Ok(Self::Mode(ShareMode::Structured)),
            ("ENUM(full|structured|disabled)", "disabled") => Ok(Self::Mode(ShareMode::Disabled)),
            _ => Err("invalid feature setting"),
        }
    }

    fn canonical(self) -> &'static str {
        match self {
            Self::Flag(true) => "true",
            Self::Flag(false) => "false",
            Self::Mode(ShareMode::Full) => "full",
            Self::Mode(ShareMode::Structured) => "structured",
            Self::Mode(ShareMode::Disabled) => "disabled",
        }
    }

    fn enabled(self) -> bool {
        !matches!(self, Self::Flag(false) | Self::Mode(ShareMode::Disabled))
    }
}

#[derive(Serialize)]
pub struct FeatureValue {
    pub value: Value,
    pub source: &'static str,
}

#[derive(Serialize)]
pub struct PublicConfig {
    pub revision: String,
    pub features: IndexMap<&'static str, Value>,
    pub schema_version: i32,
}

#[derive(Serialize)]
pub struct ReleaseConfig {
    pub instance_profile: &'static str,
    pub input_fingerprint: String,
    pub full_revision: String,
    pub public_revision: String,
    pub items: IndexMap<&'static str, FeatureValue>,
    pub schema_version: i32,
}

pub struct Settings {
    pub public: PublicConfig,
    pub release: ReleaseConfig,
}

// Only the digest uses sorted keys. Response objects follow registration order.
fn digest<'a>(pairs: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    let mut hash = Sha256::new();
    for (key, value) in pairs.collect::<BTreeMap<_, _>>() {
        hash.update(format!("{key}={value}\n"));
    }
    hex::encode(hash.finalize())
}

impl Settings {
    pub fn resolve(env: &BTreeMap<String, String>) -> Result<Self, &'static str> {
        let controlled = match env.get(PROFILE).map(String::as_str) {
            None => false,
            Some("controlled") => true,
            _ => return Err("invalid instance profile"),
        };
        let mut inputs: BTreeMap<_, _> = env.iter()
            .filter(|(name, _)| name.starts_with("YUANHUB_FEATURE_"))
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let fingerprint = if inputs.is_empty() {
            String::new()
        } else {
            format!("sha256:{}", digest(inputs.iter().map(|(&key, &value)| (key, value))))
        };
        let full = match inputs.remove(PRESET) {
            Some("full") => true,
            Some("core") => false,
            None if !controlled => true,
            _ => return Err("missing or invalid feature preset"),
        };
        let mut items = IndexMap::<_, FeatureValue>::new();
        let mut features = IndexMap::new();
        for line in REGISTRY.lines().skip(1).filter(|s| !s.starts_with('#')) {
            let fields: Vec<_> = line.split('\t').collect();
            let &[key, name, kind, on, off, policy, visible, requires, _] = fields.as_slice() else {
                return Err("invalid registry row");
            };
            if items.contains_key(key) || !matches!(visible, "true" | "false")
                || !(policy == "STRICT" || (policy == "COMPAT" && key == "dataSync"))
            {
                return Err("invalid registry policy");
            }
            let core = Value::parse(kind, off)?;
            let default = Value::parse(kind, on)?;
            let (mut value, mut source) = match inputs.remove(name) {
                Some(raw) => (Value::parse(kind, raw)?, "override"),
                None if controlled && policy == "STRICT" => (core, "controlled-default"),
                None if full => (default, "preset(full)"),
                None => (core, "preset(core)"),
            };
            for dependency in requires.split(',').filter(|dep| *dep != "-") {
                let required = items.get(dependency).ok_or("missing feature dependency")?;
                if !required.value.enabled() && source != "controlled-default" {
                    (value, source) = (core, "dependency");
                }
            }
            if controlled && key == "externalAnalysis" && value.enabled() {
                return Err("external analysis forbidden in controlled mode");
            }
            items.insert(key, FeatureValue { value, source });
            if visible == "true" {
                features.insert(key, value);
            }
        }
        if !inputs.is_empty() {
            return Err("unsupported feature variable");
        }
        let revision = format!("p-{}", digest(features.iter().map(|(&key, v)| (key, v.canonical()))));
        let full_revision = format!("f-{}", digest(items.iter().map(|(&key, v)| (key, v.value.canonical()))));
        Ok(Self {
            public: PublicConfig { revision: revision.clone(), features, schema_version: 1 },
            release: ReleaseConfig {
                instance_profile: if controlled { "controlled" } else { "uncontrolled" },
                input_fingerprint: fingerprint,
                full_revision,
                public_revision: revision,
                items,
                schema_version: 1,
            },
        })
    }

    pub fn view_mode(&self, key: &str) -> ShareMode {
        match self.public.features.get("onlineShare") {
            Some(Value::Mode(mode)) if self.public.features.get(key) == Some(&Value::Flag(true)) => *mode,
            _ => ShareMode::Disabled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controlled_profile_and_dependency_policy() {
        let mut env = BTreeMap::from([(PROFILE.into(), "controlled".into())]);
        assert!(Settings::resolve(&env).is_err());
        env.insert(PRESET.into(), "full".into());
        let settings = Settings::resolve(&env).unwrap();
        assert_eq!(settings.release.items["dataSync"].source, "dependency");
        assert_eq!(settings.release.items["shareStarBag"].source, "controlled-default");
        env.insert("YUANHUB_FEATURE_EXTERNAL_ANALYSIS".into(), "true".into());
        assert!(Settings::resolve(&env).is_err());
    }

    #[test]
    fn changing_private_values_does_not_change_the_public_digest() {
        let base = Settings::resolve(&BTreeMap::new()).unwrap();
        assert_eq!(base.public.features.len(), 11);
        assert!(!base.public.features.contains_key("samplePosts"));
        let mut env = BTreeMap::from([("YUANHUB_FEATURE_SAMPLE_POSTS".into(), "false".into())]);
        let changed = Settings::resolve(&env).unwrap();
        assert_eq!(base.public.revision, changed.public.revision);
        assert_ne!(base.release.full_revision, changed.release.full_revision);
        env.insert("YUANHUB_FEATURE_UNKNOWN".into(), "false".into());
        assert!(Settings::resolve(&env).is_err());
    }
}
