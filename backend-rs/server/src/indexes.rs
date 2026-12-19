//! The offline checker reads the same ordered definitions as the Mongo adapters.
use crate::store::Indexes;
use indexmap::IndexMap;
use mongodb::{
    IndexModel,
    bson::Document,
    error::{Error, Result},
    options::IndexOptions,
};
use serde::Deserialize;
use std::{sync::LazyLock, time::Duration};

#[derive(Deserialize)]
struct Batch {
    action: String,
    collections: IndexMap<String, Vec<Spec>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Spec {
    name: String,
    alias: Option<String>,
    key: IndexMap<String, i32>,
    unique: Option<bool>,
    sparse: Option<bool>,
    expire_after_seconds: Option<u64>,
    partial_filter_expression: Option<Document>,
    #[serde(default)]
    always: bool,
}

impl Spec {
    fn model(&self, existing: &[String]) -> IndexModel {
        let name = self.alias.as_ref().filter(|a| existing.contains(a)).unwrap_or(&self.name);
        let options = IndexOptions::builder()
            .name(name.clone())
            .unique(self.unique)
            .sparse(self.sparse)
            .expire_after(self.expire_after_seconds.map(Duration::from_secs))
            .partial_filter_expression(self.partial_filter_expression.clone())
            .build();
        let keys: Document = self.key.iter().map(|(k, v)| (k.clone(), (*v).into())).collect();
        IndexModel::builder().keys(keys).options(options).build()
    }
}

static PLAN: LazyLock<serde_json::Result<IndexMap<String, Batch>>> =
    LazyLock::new(|| serde_json::from_str(include_str!("indexes.json")));

fn invalid() -> Error {
    Error::custom("invalid embedded index plan")
}

fn batch(name: &str, action: &str) -> Result<&'static Batch> {
    PLAN.as_ref().ok().and_then(|p| p.get(name)).filter(|b| b.action == action).ok_or_else(invalid)
}

pub(crate) fn grouped(name: &str, auto: bool) -> Result<Indexes> {
    let mut indexes = Indexes::default();
    for (table, specs) in &batch(name, "createIndex")?.collections {
        for spec in specs.iter().filter(|s| auto || s.always) {
            indexes.add(table, spec.model(&[]));
        }
    }
    Ok(indexes)
}

pub(crate) fn models(name: &str, table: &str) -> Result<Vec<IndexModel>> {
    let specs = batch(name, "createIndex")?.collections.get(table).ok_or_else(invalid)?;
    Ok(specs.iter().map(|s| s.model(&[])).collect())
}

pub(crate) fn single(name: &str, table: &str) -> Result<IndexModel> {
    let [model]: [_; 1] = models(name, table)?.try_into().map_err(|_| invalid())?;
    Ok(model)
}

pub(crate) fn users(existing: &[String]) -> Result<Vec<IndexModel>> {
    let specs = batch("users", "createIndex")?.collections.get("maa_user").ok_or_else(invalid)?;
    Ok(specs.iter().map(|s| s.model(existing)).collect())
}

// The historical repair matches ordered field names, regardless of direction.
pub(crate) fn legacy_star(table: &str, index: &IndexModel) -> Result<Option<&'static str>> {
    let specs = batch("legacy_star", "dropIndex")?.collections.get(table).ok_or_else(invalid)?;
    let [spec] = specs.as_slice() else { return Err(invalid()) };
    let matches = index.keys.keys().eq(spec.key.keys()) && index.options.as_ref().is_some_and(|o|
        o.unique == spec.unique && o.name.as_ref() == Some(&spec.name));
    Ok(matches.then_some(&spec.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mongodb::bson::doc;
    use std::collections::HashSet;

    #[test]
    fn manifest_round_trips_ordered_mongo_definitions() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let raw: serde_json::Value = serde_json::from_str(include_str!("indexes.json"))?;
        let mut names = HashSet::new();
        for (id, group) in PLAN.as_ref().map_err(|_| invalid())? {
            let db = &raw[id]["database"];
            assert!(db == "identity" || db == "business");
            let phase = &raw[id]["phase"];
            assert!(matches!(phase.as_str(), Some("startup" | "first-use" | "cleanup")));
            assert_eq!(group.action, if phase == "cleanup" { "dropIndex" } else { "createIndex" });
            for (table, specs) in &group.collections {
                for (i, spec) in specs.iter().enumerate() {
                    assert!(names.insert((db.as_str(), table, &spec.name)));
                    let mut expected = raw[id]["collections"][table][i].clone();
                    let fields = expected.as_object_mut().ok_or_else(invalid)?;
                    fields.remove("alias");
                    fields.remove("always");
                    let model = spec.model(&[]);
                    assert!(model.keys.keys().eq(expected["key"].as_object().ok_or_else(invalid)?.keys()));
                    assert_eq!(serde_json::to_value(model)?, expected, "{table} {}", spec.name);
                }
            }
        }
        assert_eq!(names.len(), 185);
        let old = users(&["email_1".into()])?;
        assert_eq!(old[1].options.as_ref().and_then(|o| o.name.as_deref()), Some("email_1"));
        let legacy = "state.idx_star_state_owner";
        let mut model = IndexModel::builder().keys(doc!{"state.userId":1,"state.accountId":-1})
            .options(IndexOptions::builder().name(legacy.to_owned()).unique(true).build()).build();
        assert_eq!(legacy_star("star_completion", &model)?, Some(legacy));
        model.keys = doc!{"state.accountId":1,"state.userId":1};
        assert_eq!(legacy_star("star_completion", &model)?, None);
        Ok(())
    }
}
