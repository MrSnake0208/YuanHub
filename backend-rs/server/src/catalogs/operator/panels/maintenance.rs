// Private file DTOs have stricter binding than existing Mongo documents.
// Validate the exact documents to be inserted through the normal read path.
use super::*;
use mongodb::bson::serialize_to_document;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs::File, io::Read};

// JSON keys are integers in the rule model, BSON document keys are strings.
#[derive(Serialize, Deserialize)]
#[serde(try_from = "BTreeMap<String, T>", bound(deserialize = "T: Deserialize<'de>"))]
struct Steps<T>(BTreeMap<String, T>);

impl<T> TryFrom<BTreeMap<String, T>> for Steps<T> {
    type Error = &'static str;

    fn try_from(entries: BTreeMap<String, T>) -> std::result::Result<Self, Self::Error> {
        let mut steps = BTreeMap::new();
        for (key, value) in entries {
            let key = key.parse::<i32>().map_err(|_| "invalid step")?;
            if steps.insert(key.to_string(), value).is_some() {
                return Err("duplicate step");
            }
        }
        Ok(Self(steps))
    }
}

type Table = Steps<Attributes>;

#[derive(Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Attributes {
    hp: i64,
    hp_percent: i64,
    attack: i64,
    attack_percent: i64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Potential {
    step: i32,
    attributes: Attributes,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Operator {
    #[serde(rename(serialize = "_id"))]
    id: String,
    version: String,
    source_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    operator_id: Option<String>,
    rarity: i32,
    max_star: i32,
    base: Attributes,
    experience: Table,
    breakthrough: Table,
    star: Table,
    potential: Steps<Potential>,
    potential_extra: Table,
    #[serde(skip_serializing_if = "Option::is_none")]
    awake: Option<Attributes>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Star {
    #[serde(rename(serialize = "_id"))]
    id: String,
    version: String,
    source_id: String,
    series: i32,
    quality: i32,
    kind: String,
    max_level: i32,
    levels: Table,
    breakthrough: Table,
    name: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Kizuna {
    series: indexmap::IndexSet<i32>,
    qualities: Table,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RuleSet {
    #[serde(rename(serialize = "_id"))]
    id: String,
    games: indexmap::IndexSet<String>,
    operator_count: i32,
    star_count: i32,
    kizunas: Vec<Kizuna>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Bundle {
    rule_set: RuleSet,
    operators: Vec<Operator>,
    stars: Vec<Star>,
}

struct Import {
    rules: panel::Rules,
    set: Document,
    operators: Vec<Document>,
    stars: Vec<Document>,
}

fn row(value: &impl Serialize, class: &str) -> Result<Document> {
    let mut doc = serialize_to_document(value).map_err(discard)?;
    doc.insert("_class", format!("com.lhs.share.hub.repository.entity.{class}"));
    Ok(doc)
}

impl Import {
    fn parse(bytes: &[u8]) -> Result<Self> {
        if !(1..=10_000_000).contains(&bytes.len()) { return Err(storage()); }
        let bundle: Bundle = serde_json::from_slice(bytes).map_err(discard)?;
        let version = &bundle.rule_set.id;
        let game = bundle.rule_set.games.first().ok_or_else(storage)?;
        let mut set = row(&bundle.rule_set, "PanelRuleSet")?;
        set.insert("_id", crate::auth::user_id(version));
        let operators = bundle.operators.iter().map(|op| row(op, "OperatorPanelRule")).collect::<Result<Vec<_>>>()?;
        let stars = bundle.stars.iter().map(|star| row(star, "StarPanelRule")).collect::<Result<Vec<_>>>()?;
        let rules = panel::Rules::load(game, version, read(set.clone())?,
            operators.iter().cloned().map(read).collect::<Result<_>>()?,
            stars.iter().cloned().map(read).collect::<Result<_>>()?)?;
        Ok(Self { rules, set, operators, stars })
    }
}

impl Panels {
    async fn ensure_rule_indexes(&self) -> Result<()> {
        for table in ["operator_panel_rules", "star_panel_rules"] {
            let unique = IndexOptions::builder().unique(true).build();
            self.rows(table).create_index(IndexModel::builder()
                .keys(doc!{"version":1,"sourceId":1}).options(unique).build()).await.map_err(mongo)?;
        }
        let mapped = IndexOptions::builder().unique(true)
            .partial_filter_expression(doc!{"operatorId":{"$type":2}}).build();
        self.rows("operator_panel_rules").create_index(IndexModel::builder()
            .keys(doc!{"version":1,"operatorId":1}).options(mapped).build()).await.map_err(mongo)?;
        if !self.db.list_collection_names().await.map_err(mongo)?.iter().any(|name| name=="panel_rule_sets") {
            self.db.create_collection("panel_rule_sets").await.map_err(mongo)?;
        }
        Ok(())
    }

    async fn insert_rules(&self, import: Import) -> Result<()> {
        self.ensure_rule_indexes().await?;
        let mut tx = self.db.client().start_session().await.map_err(mongo)?;
        tx.start_transaction().await.map_err(mongo)?;
        self.rows("panel_rule_sets").insert_one(import.set).session(&mut tx).await.map_err(mongo)?;
        self.rows("operator_panel_rules").insert_many(import.operators).session(&mut tx).await.map_err(mongo)?;
        self.rows("star_panel_rules").insert_many(import.stars).session(&mut tx).await.map_err(mongo)?;
        tx.commit_transaction().await.map_err(mongo)
    }

    pub async fn maintenance(args: &[String]) -> std::result::Result<String, &'static str> {
        let import = match args {
            [op, file] if op == "import" => {
                let mut bytes = Vec::new();
                File::open(file).and_then(|f| f.take(10_000_001).read_to_end(&mut bytes))
                    .map_err(|_| "Cannot read private rule file")?;
                Some(Import::parse(&bytes).map_err(|_| "Invalid panel rule file")?)
            }
            [op, game, _] if op == "activate" && game_ok(game) => None,
            _ => return Err("Usage: import <private-bundle.json> | activate <game> <version>"),
        };
        let uri = std::env::var("PANEL_HUB_MONGO_URI").map_err(|_| "PANEL_HUB_MONGO_URI is required")?;
        let client = mongodb::Client::with_uri_str(uri).await.map_err(|_| "Invalid panel database configuration")?;
        let db = client.default_database().ok_or("URI must explicitly name the Hub database")?;
        let panels = Panels::new(db);
        let rules = match &import {
            Some(bundle) => &bundle.rules,
            None => &*panels.load_version(&args[1], &args[2]).await.map_err(|_| "Invalid or missing panel version")?,
        };
        let catalog = panels.list(CATALOG, doc!{}, doc!{"operatorId":1}).await.map_err(|_| "Cannot read catalog")?;
        rules.validate_catalog(&catalog).map_err(|_| "Panel catalog mismatch")?;
        let version = rules.version.clone();
        if let Some(bundle) = import {
            panels.insert_rules(bundle).await.map_err(|_| "Import failed; check indexes and version before retrying")?;
            Ok(format!("Imported {version}; not activated"))
        } else {
            let game = &args[1];
            let id = format!("active:{game}");
            let active = write(&json!({"id":id,"version":version}), "ActivePanelRuleSet")
                .map_err(|_| "Invalid active version")?;
            panels.rows("panel_rule_sets").replace_one(doc!{"_id":id},active).upsert(true)
                .await.map_err(|_| "Activation failed; check active version before retrying")?;
            Ok(format!("Activated {version} for {game}"))
        }
    }
}
