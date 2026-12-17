use super::*;
use mongodb::{Collection, Database};
use yuanhub_application::{
    account::{self, Account},
    sharing::{Projection, Tags},
};

pub struct Panels {
    db: Database,
    cache: crate::cache::Cache<Arc<panel::Rules>>,
}
impl Panels {
    pub fn new(db: Database) -> Self {
        Self {
            db,
            cache: crate::cache::Cache::new(i64::MAX, 4),
        }
    }
    fn rows(&self, name: &str) -> Collection<Document> {
        self.db.collection(name)
    }
    async fn one(&self, name: &str, q: Document) -> Result<Value> {
        let mut cursor = self.rows(name).find(q).limit(2).await.map_err(mongo)?;
        if !cursor.advance().await.map_err(mongo)? {
            return Ok(Value::Null);
        }
        let row = read(cursor.deserialize_current().map_err(mongo)?)?;
        if cursor.advance().await.map_err(mongo)? {
            return Err(storage());
        }
        Ok(row)
    }
    async fn list(&self, name: &str, q: Document, sort: Document) -> Result<Vec<Value>> {
        let mut cursor = self.rows(name).find(q).sort(sort).await.map_err(mongo)?;
        let mut rows = vec![];
        while cursor.advance().await.map_err(mongo)? {
            let doc = cursor.deserialize_current().map_err(mongo)?;
            rows.push(if name == CURRENT {
                records::document(doc)?
            } else {
                read(doc)?
            });
        }
        Ok(rows)
    }
    pub(super) async fn rules(&self, game: &str) -> Result<Option<Arc<panel::Rules>>> {
        if !game_ok(game) {
            return Err(storage());
        }
        let active = self
            .one("panel_rule_sets", doc! {"_id":format!("active:{game}")})
            .await?;
        if active.is_null() {
            return Ok(None);
        }
        let version = active["version"].as_str().ok_or_else(storage)?;
        let rules = self
            .cache
            .get(version, async {
                let set = self
                    .one(
                        "panel_rule_sets",
                        doc! {"_id":crate::auth::user_id(version)},
                    )
                    .await?;
                let operators = self
                    .list(
                        "operator_panel_rules",
                        doc! {"version":version},
                        doc! {"sourceId":1},
                    )
                    .await?;
                let stars = self
                    .list(
                        "star_panel_rules",
                        doc! {"version":version},
                        doc! {"sourceId":1},
                    )
                    .await?;
                panel::Rules::load(game, version, set, operators, stars).map(Arc::new)
            })
            .await?;
        if !rules.supports(game) {
            return Err(storage());
        }
        Ok(Some(rules))
    }
    pub(super) async fn catalog(&self, ids: Option<&[String]>) -> Result<Vec<Value>> {
        let filter = ids
            .map(|v| doc! {"operatorId":{"$in":v.to_vec()}})
            .unwrap_or_default();
        self.list(CATALOG, filter, doc! {"operatorId":1}).await
    }
    async fn current(&self, user: &str, id: &str) -> Result<Vec<Value>> {
        let rows = self
            .list(CURRENT, owner_filter(user, id), doc! {"updatedAt":-1})
            .await?;
        if rows
            .iter()
            .any(|r| r["user_id"] != user || r["account_id"] != id)
        {
            return Err(storage());
        }
        Ok(rows)
    }
    async fn stars(&self, user: &str, id: &str, shared: bool) -> Result<(Value, Value)> {
        let loadouts = self
            .one("star_loadout_current", owner_filter(user, id))
            .await?;
        let state = if !shared || !loadouts.is_null() {
            self.one("star_state_current", owner_filter(user, id))
                .await?
        } else {
            Value::Null
        };
        for row in [&loadouts, &state] {
            if !row.is_null() && (row["user_id"] != user || row["account_id"] != id) {
                return Err(storage());
            }
        }
        Ok((state, loadouts))
    }
    async fn public_box(&self, row: &Account) -> Result<(panel::Snapshot, Value)> {
        let rows = self.current(&row.user, &row.account).await?;
        let (entries, updated) = projection::sources(&rows, &row.game, row.game_changed.is_some())?;
        let mut catalog = HashMap::new();
        let mut duplicate = HashSet::new();
        for c in self.catalog(None).await? {
            if !array(&c["games"]).contains(&json!(row.game))
                || !matches!(c["rarity"].as_i64(), Some(3..=5))
            {
                continue;
            }
            let id = c["operator_id"].as_str().ok_or_else(storage)?.to_owned();
            if catalog.insert(id.clone(), c).is_some() {
                duplicate.insert(id);
            }
        }
        catalog.retain(|id, _| !duplicate.contains(id));
        let entries = entries
            .into_iter()
            .filter_map(|(id, e)| {
                let filtered = projection::visible_entry(&e, catalog.get(&id)?)?;
                Some((id, filtered))
            })
            .collect();
        Ok((
            panel::Snapshot {
                entries,
                catalog,
                rules: None,
                state: Value::Null,
                equipped: Value::Null,
            },
            updated,
        ))
    }
    async fn projected(&self, row: &Account, enhanced: bool, views: &[String]) -> Result<Value> {
        let (mut data, updated) = self.public_box(row).await?;
        let mut growth = HashMap::new();
        for r in self
            .list(
                ANNOTATIONS,
                owner_filter(&row.user, &row.account),
                doc! {"operatorId":1},
            )
            .await?
        {
            if r["user_id"] == row.user
                && r["account_id"] == row.account
                && after_switch(row, &r["created_at"])
            {
                growth.insert(
                    s(&r["operator_id"]).to_owned(),
                    s(&r["growth_state"]).to_owned(),
                );
            }
        }
        if !data.entries.is_empty() {
            let (state, equipped) = self.stars(&row.user, &row.account, true).await?;
            if !state.is_null()
                && state["generation"].is_i64()
                && state["generation"].as_i64()
                    == Some(equipped["generation"].as_i64().unwrap_or(0))
                && state["share_game_since"] == json!(row.game_changed)
                && state["inventory"].is_array()
            {
                data.state = state
            }
            data.equipped = equipped;
            if enhanced && projection::can_calculate(&data) {
                data.rules = self.rules(&row.game).await?
            }
        }
        Ok(projection::view(row, &data, updated, &growth, views))
    }
}
fn after_switch(row: &Account, date: &Value) -> bool {
    row.game_changed.is_none_or(|time| {
        s(date)
            .parse::<chrono::DateTime<chrono::Utc>>()
            .is_ok_and(|d| d > time)
    })
}
#[async_trait::async_trait]
impl Projection for Panels {
    async fn tags(&self, row: &Account, members: Option<&Value>) -> account::Result<Option<Tags>> {
        let org = self
            .one(ORGANIZATION, owner_filter(&row.user, &row.account))
            .await
            .map_err(|_| account::UNAVAILABLE)?;
        let Some(revision) = org["revision"].as_i64().filter(|n| *n > 0) else {
            return Ok(None);
        };
        if org["user_id"] != row.user
            || org["account_id"] != row.account
            || !after_switch(row, &org["updated_at"])
        {
            return Ok(None);
        }
        let Ok(payload) = serde_json::from_str::<Value>(s(&org["payload_json"])) else {
            return Ok(None);
        };
        let snapshot;
        let visible = match members {
            Some(v) => v.as_object().ok_or(account::UNAVAILABLE)?,
            None => {
                snapshot = self
                    .public_box(row)
                    .await
                    .map_err(|_| account::UNAVAILABLE)?
                    .0;
                &snapshot.entries
            }
        };
        Ok(
            projection::tags(&payload["tags"], visible).map(|(tags, digest)| Tags {
                tags,
                digest,
                revision,
            }),
        )
    }
    async fn operator(
        &self,
        row: &Account,
        enhanced: bool,
        views: &[String],
    ) -> account::Result<Value> {
        self.projected(row, enhanced, views)
            .await
            .map_err(|_| account::UNAVAILABLE)
    }
    async fn star(&self, row: &Account, views: &[String]) -> account::Result<Value> {
        let state = self
            .one("star_state_current", owner_filter(&row.user, &row.account))
            .await
            .map_err(|_| account::UNAVAILABLE)?;
        if !state.is_null()
            && (state["user_id"] != row.user
                || state["account_id"] != row.account
                || state["share_game_since"] != json!(row.game_changed))
        {
            return Err(account::NOT_SHARED);
        }
        Ok(yuanhub_application::star::public(&row.game, views, &state))
    }
}
impl Catalogs {
    pub(in crate::catalogs) async fn match_roster(&self, a: &Account) -> Result<(Value, Value)> {
        let panels = &self.contributions.panels;
        let rows = records::select(panels.current(&a.user, &a.account).await?, Some(&a.game))?;
        let current = rows.first().cloned().unwrap_or_default();
        let entries = current["entries"].as_object().cloned().unwrap_or_default();
        let (state, equipped) = panels.stars(&a.user, &a.account, false).await?;
        let ids: Vec<_> = entries.keys().cloned().collect();
        let mut catalog = HashMap::new();
        let rules = if ids.is_empty() {
            None
        } else {
            self.ensure_operators().await?;
            for c in panels.catalog(Some(&ids)).await? {
                if array(&c["games"]).contains(&json!(a.game)) {
                    catalog.insert(s(&c["operator_id"]).to_owned(), c);
                }
            }
            panels.rules(&a.game).await?
        };
        let data = panel::Snapshot {
            entries,
            catalog,
            rules,
            state,
            equipped,
        };
        let latest = [
            &current["updated_at"],
            &data.state["updated_at"],
            if !data.state.is_null() && data.equipped["generation"] == data.state["generation"] {
                &data.equipped["updated_at"]
            } else {
                &Value::Null
            },
        ]
        .into_iter()
        .filter_map(|v| v.as_str()?.parse::<chrono::DateTime<chrono::Utc>>().ok())
        .max();
        Ok((json!(latest), data.match_entries()))
    }
    pub(super) async fn panel_request(&self, user: &str, mut r: panel::Request) -> Result<Value> {
        let game = self.account(user, &r.account, None).await?;
        r.after_owner()?;
        let panels = &self.contributions.panels;
        let rows = panels.current(user, &r.account).await?;
        let entries = records::select(rows, Some(&game))?
            .into_iter()
            .next()
            .and_then(|mut r| r["entries"].take().as_object().cloned())
            .unwrap_or_default();
        let (state, equipped) = panels.stars(user, &r.account, false).await?;
        let rules = panels.rules(&game).await?;
        let catalog = panels
            .catalog(Some(&r.ids))
            .await?
            .into_iter()
            .filter(|c| array(&c["games"]).contains(&json!(game)))
            .map(|c| (s(&c["operator_id"]).to_owned(), c))
            .collect();
        let data = panel::Snapshot {
            rules,
            catalog,
            entries,
            state,
            equipped,
        };
        tokio::task::spawn_blocking(move || data.run(&r))
            .await
            .map_err(discard)?
    }
    pub(in crate::catalogs) async fn annual_operators(
        &self,
        user: &str,
        account: &str,
        game: &str,
    ) -> Result<Value> {
        let mut q = owner_filter(user, account);
        q.insert("game", game);
        let row = self
            .rows(CURRENT)
            .find_one(q)
            .await
            .map_err(mongo)?
            .map(records::document)
            .transpose()?
            .unwrap_or_default();
        let catalog = self
            .contributions
            .panels
            .catalog(None)
            .await?
            .into_iter()
            .map(|c| (s(&c["operator_id"]).to_owned(), c))
            .collect();
        projection::annual(
            row["entries"].as_object().unwrap_or(&Default::default()),
            &catalog,
        )
    }
}
