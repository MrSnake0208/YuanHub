use super::{Catalogs, mongo, owner_filter};
use mongodb::{
    bson::{DateTime, Document, doc},
    options::ReturnDocument,
};
use yuanhub_application::{
    battle::*,
    inventory::{Result, err, storage},
};

fn table(kind: Kind) -> &'static str {
    match kind {
        Kind::Draft => "battle_drafts",
        Kind::Panel => "battle_panel_drafts",
        Kind::Preset => "battle_presets",
    }
}
fn owner(s: Scope<'_>) -> Document {
    owner_filter(s.user, s.account)
}
fn item(s: Scope<'_>, id: &str) -> Document {
    let mut q = owner(s);
    q.insert("_id", id);
    q
}
fn decode(kind: Kind, d: Document) -> Result<Record> {
    let text = |key: &str| d.get_str(key).map(str::to_owned).map_err(|_| storage());
    let (name, payload) = match kind {
        Kind::Draft | Kind::Panel => ("title", "payloadJson"),
        Kind::Preset => ("name", "membersJson"),
    };
    Ok(Record {
        id: text("_id")?,
        slot: d.get_i32("slot").map_err(|_| storage())?,
        content: Content {
            name: text(name)?,
            game: text("game")?,
            payload: text(payload)?,
        },
        revision: d
            .get_i64("revision")
            .or_else(|_| d.get_i32("revision").map(i64::from))
            .map_err(|_| storage())?,
        updated: chrono::DateTime::from_timestamp_millis(
            d.get_datetime("updatedAt")
                .map_err(|_| storage())?
                .timestamp_millis(),
        )
        .ok_or_else(storage)?,
    })
}
fn fields(kind: Kind, c: &Content, now: DateTime) -> Document {
    match kind {
        Kind::Draft | Kind::Panel => {
            doc! {"title":&c.name,"game":&c.game,"payloadJson":&c.payload,"updatedAt":now}
        }
        Kind::Preset => doc! {"name":&c.name,"membersJson":&c.payload,"updatedAt":now},
    }
}
fn encode(s: Scope<'_>, r: &Record) -> Document {
    let now = DateTime::from_millis(r.updated.timestamp_millis());
    let mut d = doc! {"_id":&r.id,"userId":s.user,"accountId":s.account,"slot":r.slot,"revision":r.revision};
    d.extend(fields(s.kind, &r.content, now));
    match s.kind {
        Kind::Draft | Kind::Panel => {
            d.insert("createdAt", now);
            d.insert("_class", "com.lhs.share.hub.repository.entity.BattleDraft");
        }
        Kind::Preset => {
            d.insert("game", &r.content.game);
            d.insert("_class", "com.lhs.share.hub.repository.entity.BattlePreset");
        }
    }
    d
}
fn duplicate(e: mongodb::error::Error) -> bool {
    mongo(e).1["code"] == "duplicate"
}
#[async_trait::async_trait]
impl Store for Catalogs {
    async fn game(&self, s: Scope<'_>) -> Result<String> {
        self.account(s.user, s.account, None).await.map_err(|e| {
            if e.0 == 404 {
                err(404, "account_not_found", "Account not found")
            } else {
                storage()
            }
        })
    }
    async fn list(&self, s: Scope<'_>) -> Result<Vec<Record>> {
        let mut cursor = self
            .rows(table(s.kind))
            .find(owner(s))
            .sort(doc! {"updatedAt":-1})
            .await
            .map_err(|_| storage())?;
        let mut rows = Vec::new();
        while cursor.advance().await.map_err(|_| storage())? {
            rows.push(decode(
                s.kind,
                cursor.deserialize_current().map_err(|_| storage())?,
            )?);
        }
        Ok(rows)
    }
    async fn find(&self, s: Scope<'_>, id: &str) -> Result<Option<Record>> {
        self.rows(table(s.kind))
            .find_one(item(s, id))
            .await
            .map_err(|_| storage())?
            .map(|d| decode(s.kind, d))
            .transpose()
    }
    async fn ensure_panel_index(&self) -> Result<()> {
        self.panel_index
            .get_or_try_init(|| async {
                let index = mongodb::IndexModel::builder()
                    .keys(doc! {"userId":1,"accountId":1,"slot":1})
                    .options(
                        mongodb::options::IndexOptions::builder()
                            .name("battle_panel_draft_slot".to_owned())
                            .unique(true)
                            .build(),
                    )
                    .build();
                self.rows(table(Kind::Panel))
                    .create_index(index)
                    .await
                    .map_err(|_| storage())?;
                Ok(())
            })
            .await
            .copied()
    }
    async fn insert(&self, s: Scope<'_>, record: &Record) -> Result<bool> {
        let rows = self.rows(table(s.kind));
        if let Err(e) = rows.insert_one(encode(s, record)).await {
            if !duplicate(e) {
                return Err(storage());
            }
            if s.kind == Kind::Preset {
                let mut q = owner(s);
                q.insert("game", &record.content.game);
                q.insert("name", &record.content.name);
                if rows.find_one(q).await.map_err(|_| storage())?.is_some() {
                    return Err(name_conflict());
                }
            }
            return Ok(false);
        }
        Ok(true)
    }
    async fn replace(
        &self,
        s: Scope<'_>,
        id: &str,
        revision: i64,
        content: Content,
    ) -> Result<Option<Record>> {
        let mut q = item(s, id);
        q.insert("revision", revision);
        let update = doc! {"$set":fields(s.kind,&content,DateTime::now()),"$inc":{"revision":1i64}};
        self.rows(table(s.kind))
            .find_one_and_update(q, update)
            .return_document(ReturnDocument::After)
            .await
            .map_err(|e| {
                if s.kind == Kind::Preset && duplicate(e) {
                    name_conflict()
                } else {
                    storage()
                }
            })?
            .map(|d| decode(s.kind, d))
            .transpose()
    }
    async fn delete(&self, s: Scope<'_>, id: &str) -> Result<bool> {
        Ok(self
            .rows(table(s.kind))
            .delete_one(item(s, id))
            .await
            .map_err(|_| storage())?
            .deleted_count
            > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn battle_bson_fields_and_update_mask() {
        for kind in [Kind::Draft, Kind::Panel, Kind::Preset] {
            let scope = Scope {
                user: "u",
                account: "a",
                kind,
            };
            let record = Record {
                id: "id".into(),
                slot: 4,
                content: Content {
                    name: "n".into(),
                    game: "g".into(),
                    payload: "[]".into(),
                },
                revision: 1,
                updated: chrono::DateTime::from_timestamp_millis(1001).unwrap(),
            };
            let d = encode(scope, &record);
            assert_eq!(d.get_i32("slot").unwrap(), 4);
            assert_eq!(d.get_i64("revision").unwrap(), 1);
            assert_eq!(
                d.get_datetime("updatedAt").unwrap().timestamp_millis(),
                1001
            );
            assert_eq!(d.contains_key("createdAt"), kind != Kind::Preset);
            assert_eq!(
                d.get_str(if kind != Kind::Preset {
                    "payloadJson"
                } else {
                    "membersJson"
                })
                .unwrap(),
                "[]"
            );
            assert_eq!(
                fields(kind, &record.content, DateTime::from_millis(0)).contains_key("game"),
                kind != Kind::Preset
            );
            assert_eq!(decode(kind, d).unwrap().updated, record.updated);
        }
    }
}
