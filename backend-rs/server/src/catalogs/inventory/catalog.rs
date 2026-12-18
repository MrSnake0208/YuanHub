use super::*;
use yuanhub_application::catalogs::images::{ImageLinks, INVALID_LINK};
use indexmap::{IndexMap, IndexSet};
use mongodb::{
    bson::{Binary, spec::BinarySubtype},
    options::ReturnDocument,
};
use std::io::Cursor;
use tokio::sync::OnceCell;

pub(in crate::catalogs) struct Items {
    seed: OnceCell<(String, IndexMap<String, String>)>,
    cache: crate::cache::Cache<Vec<Document>>,
}
impl Items {
    pub(in crate::catalogs) fn new(ttl: i64) -> Self {
        Self {
            seed: OnceCell::new(),
            cache: crate::cache::Cache::new(ttl, 1),
        }
    }
}
fn id_ok(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}
fn strings(d: &Document, k: &str) -> Result<Vec<String>> {
    d.get_array(k)
        .map_err(discard)?
        .iter()
        .map(|v| v.as_str().map(str::to_owned).ok_or_else(storage))
        .collect()
}
fn stamp(t: Time) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)
}
#[async_trait::async_trait]
impl Operators for Catalogs {
    type Tx = Tx;
    async fn agent(&self, id: &str, tx: &mut Tx) -> Result<Option<Agent>> {
        self.rows("operator_catalog")
            .find_one(doc! {"operatorId":id})
            .projection(doc! {"name":1,"games":1})
            .session(tx)
            .await
            .map_err(failure)?
            .map(|d| {
                Ok(Agent {
                    name: text(&d, "name")?.into(),
                    games: strings(&d, "games")?,
                })
            })
            .transpose()
    }
    async fn agents(&self) -> Result<(String, Vec<Value>)> {
        let catalog = self.public_operators().await.map_err(discard)?;
        let version = catalog["catalog_version"].as_str().ok_or_else(storage)?;
        let agents = catalog["operators"]
            .as_array()
            .ok_or_else(storage)?
            .iter()
            .map(|o| json!({"entity_type":"agent","id":o["id"],"name":o["name"]}))
            .collect();
        Ok((version.into(), agents))
    }
}
impl Catalogs {
    pub(super) async fn batch_agents(
        &self,
        batch: &Exchange,
        tx: &mut Tx,
    ) -> Result<HashMap<String, Agent>> {
        let ids = batch
            .records
            .iter()
            .filter(|r| r.entity_type == "agent")
            .flat_map(|r| r.entries.iter().map(|e| e.id.as_str()))
            .collect::<IndexSet<_>>();
        let mut agents = HashMap::new();
        for part in ids.into_iter().collect::<Vec<_>>().chunks(1024) {
            let mut rows = self
                .rows("operator_catalog")
                .find(doc! {"operatorId":{"$in":part.to_vec()}})
                .projection(doc! {"operatorId":1,"name":1,"games":1})
                .session(&mut *tx)
                .await
                .map_err(failure)?;
            while let Some(d) = rows.next(&mut *tx).await {
                let d = d.map_err(failure)?;
                agents.insert(
                    text(&d, "operatorId")?.into(),
                    Agent {
                        name: text(&d, "name")?.into(),
                        games: strings(&d, "games")?,
                    },
                );
            }
        }
        Ok(agents)
    }
    pub(in crate::catalogs) async fn ensure_items(&self) -> Result<&(String, IndexMap<String, String>)> {
        self.items
            .seed
            .get_or_try_init(|| self.seed_items(None))
            .await
    }
    pub(super) async fn seed_for_claim(
        &self,
        tx: &mut Tx,
    ) -> Result<Option<(String, IndexMap<String, String>)>> {
        if self.items.seed.initialized() {
            return Ok(None);
        }
        self.seed_items(Some(tx)).await.map(Some)
    }
    pub(super) fn claim_seed_committed(&self, seed: (String, IndexMap<String, String>)) {
        let _ = self.items.seed.set(seed);
        self.items.cache.invalidate(None);
    }
    async fn seed_items(
        &self,
        mut tx: Option<&mut Tx>,
    ) -> Result<(String, IndexMap<String, String>)> {
        let list: Vec<Value> = serde_json::from_str(include_str!(
            "../../../../../backend/src/main/resources/inventory/items.json"
        ))
        .map_err(discard)?;
        let version = chrono::Local::now().date_naive().to_string();
        let mut categories = IndexMap::new();
        let mut rows = vec![];
        for row in &list {
            let id = row["id"]
                .as_str()
                .filter(|v| id_ok(v))
                .ok_or_else(storage)?;
            let name = row["name"]
                .as_str()
                .filter(|v| !v.trim().is_empty())
                .ok_or_else(storage)?;
            let category = row["category"].as_str().filter(|v| !v.trim().is_empty());
            if categories
                .insert(id.to_string(), category.unwrap_or("未分类").to_owned())
                .is_some()
            {
                return Err(storage());
            }
            let mut d = doc! {
               "entityType":"item", "entityId":id, "name":name,
               "catalogVersion":&version, "aliases":[], "createdAt":DateTime::now(),
               "_class":class("EntityCatalogEntity")
            };
            if let Some(cat) = category {
                d.insert("category", cat);
            }
            if let Some(link) = self.images.initial("items", id) {
                d.insert("iconLink", link);
            }
            rows.push(d);
        }
        for d in rows {
            let mut q = doc! {"entityType":"item","entityId":text(&d,"entityId")?};
            let initial = d.get("iconLink").cloned();
            let items = self.rows(ITEMS);
            let update = items
                .update_one(q.clone(), doc! {"$setOnInsert":d})
                .upsert(true);
            if let Some(session) = tx.as_deref_mut() {
                update.session(session).await.map_err(failure)?;
            } else if let Err(e) = update.await {
                let e = failure(e);
                if e.code != "duplicate"
                    || self
                        .rows(ITEMS)
                        .find_one(q.clone())
                        .await
                        .map_err(failure)?
                        .is_none()
                {
                    return Err(e);
                }
            }
            if let Some(link) = initial {
                q.insert("iconLink", Bson::Null);
                let fill = items.update_one(q, doc! {"$set":{"iconLink":link}});
                if let Some(session) = tx.as_deref_mut() {
                    fill.session(session).await.map_err(failure)?;
                } else {
                    fill.await.map_err(failure)?;
                }
            }
        }
        if tx.is_none() {
            self.items.cache.invalidate(None);
        }
        Ok((version, categories))
    }
    async fn item_rows(&self) -> Result<Vec<Document>> {
        let mut cur = self
            .rows(ITEMS)
            .find(doc! {"entityType":"item"})
            .projection(doc! {"iconBytes":0})
            .sort(doc! {"entityId":1})
            .await
            .map_err(failure)?;
        let mut rows = vec![];
        while cur.advance().await.map_err(failure)? {
            rows.push(cur.deserialize_current().map_err(discard)?);
        }
        Ok(rows)
    }
    pub(super) async fn public_items(&self) -> Result<Value> {
        let (version, seed) = self.ensure_items().await?;
        let (operators, agents) = self.agents().await?;
        let rows = self.items.cache.get("", self.item_rows()).await?;
        let mut latest = version.clone().max(operators);
        let mut entities = vec![];
        for d in rows {
            if let Some(t) = opt(&d, "updatedAt", time)? {
                latest = latest.max(stamp(t))
            }
            entities.push(item(&d, seed, false, &self.images)?);
        }
        entities.extend(agents);
        Ok(
            json!({"format":"myshare-entity-catalog","version":1,"catalog_version":latest,"entities":entities}),
        )
    }
    pub(super) async fn item_catalog(&self, c: &Command) -> Result<Value> {
        if c.op == Catalog {
            return self.public_items().await;
        }
        let (_, seed) = self.ensure_items().await?;
        let rows = self.item_rows().await?;
        let mut categories = seed.values().cloned().collect::<IndexSet<_>>();
        for d in &rows {
            if let Some(cat) = string(d, "category")? {
                categories.insert(cat);
            }
        }
        categories.insert("未分类".to_owned());
        if c.op == Admin {
            return Ok(
                json!({"categories":categories,"items":rows.iter().map(|d|item(d,seed,true,&self.images)).collect::<Result<Vec<_>>>()?}),
            );
        }
        let id = c.body["id"].as_str().ok_or_else(invalid)?;
        let name = c.body["name"].as_str().ok_or_else(invalid)?.trim();
        let category = c.body["category"].as_str().ok_or_else(invalid)?;
        let expected = match &c.body["updated_at"] {
            Value::Null => Bson::Null,
            Value::String(s) => date(instant(s, "updated_at")?).into(),
            _ => return Err(invalid()),
        };
        let bad = |msg| err(422, "invalid_item_catalog_entry", msg);
        if c.op == Update && c.id != id {
            return Err(bad("道具 ID 创建后不可修改"));
        }
        if id.len() > 64 || !id_ok(id) {
            return Err(bad("道具 ID 只能包含小写字母、数字和下划线，最多 64 字符"));
        }
        let link = match &c.body["icon_link"] {
            Value::Null => None,
            Value::String(value) => Some(value.trim()),
            _ => return Err(invalid()),
        };
        if link.is_some_and(|s| !s.is_empty() && !self.images.allowed(s)) {
            return Err(bad(INVALID_LINK));
        }
        if !valid_text(name, 80) || name.chars().any(char::is_control) {
            return Err(bad("道具名称须为 1–80 个字符"));
        }
        if !categories.contains(category) {
            return Err(bad("请从现有道具分类中选择"));
        }
        let old = rows.iter().find(|d| d.get_str("entityId").ok() == Some(id));
        let duplicate = || err(409, "item_id_conflict", "此道具 ID 已存在");
        if c.op == Create && old.is_some() {
            return Err(duplicate());
        }
        if c.op == Update && old.is_none() {
            return Err(err(404, "item_not_found", "道具不存在"));
        }
        let mut at = now();
        if let Some(d) = old
            && let Some(t) = opt(d, "updatedAt", time)?
        {
            at = at.max(
                t.checked_add_signed(chrono::Duration::milliseconds(1))
                    .ok_or_else(storage)?,
            );
        }
        let mut fields = doc! {"name":name,"category":category,"catalogVersion":stamp(at),"updatedBy":&c.user,"updatedAt":date(at)};
        if let Some(value) = link {
            fields.insert("iconLink", value);
        }
        if let Some(file) = &c.file {
            fields.insert(
                "iconBytes",
                Binary {
                    subtype: BinarySubtype::Generic,
                    bytes: icon_png(file)?,
                },
            );
            fields.insert("iconRevision", Uuid::new_v4().to_string());
        }
        let row = if let Some(d) = old {
            let mut patch = doc! {"$set":fields};
            if name != text(d, "name")? {
                patch.insert("$addToSet", doc! {"aliases":text(d,"name")?});
            }
            self.rows(ITEMS)
                .find_one_and_update(
                    doc! {"entityType":"item","entityId":id,"updatedAt":expected},
                    patch,
                )
                .return_document(ReturnDocument::After)
                .projection(doc! {"iconBytes":0})
                .await
                .map_err(failure)?
                .ok_or_else(|| {
                    err(
                        409,
                        "item_changed",
                        "道具已被修改，请返回列表，刷新目录后再编辑",
                    )
                })?
        } else {
            fields.extend(doc!{"entityType":"item","entityId":id,"aliases":[],"createdAt":DateTime::now(),"_class":class("EntityCatalogEntity")});
            self.rows(ITEMS).insert_one(&fields).await.map_err(|e| {
                let e = failure(e);
                if e.code == "duplicate" {
                    duplicate()
                } else {
                    e
                }
            })?;
            fields
        };
        self.items.cache.invalidate(None);
        item(&row, seed, true, &self.images)
    }
}
fn item(d: &Document, seed: &IndexMap<String, String>, admin: bool, images: &ImageLinks) -> Result<Value> {
    let id = text(d, "entityId")?;
    let name = text(d, "name")?;
    let cat = string(d, "category")?
        .or_else(|| seed.get(id).cloned())
        .unwrap_or_else(|| "未分类".into());
    let mut aliases = if d.contains_key("aliases") {
        strings(d, "aliases")?
    } else {
        vec![]
    };
    aliases.retain(|n| n != name);
    let icon =
        string(d, "iconRevision")?.map(|r| format!("/v1/inventory/catalog/icons/{id}/{r}.png"));
    let link = string(d, "iconLink")?.filter(|link| images.allowed(link));
    if admin {
        return Ok(
            json!({"id":id,"name":name,"category":cat,"aliases":aliases,"icon_url":icon,"updated_by":string(d,"updatedBy")?,"updated_at":opt(d,"updatedAt",time)?,"icon_link":link}),
        );
    }
    let mut v = json!({"entity_type":"item","id":id,"name":name,"category":cat});
    if !aliases.is_empty() {
        v["aliases"] = json!(aliases)
    }
    if icon.is_some() {
        v["icon_url"] = json!(icon)
    }
    if let Some(link) = link {
        v["icon_link"] = json!(link);
    }
    Ok(v)
}
fn icon_png(bytes: &[u8]) -> Result<Vec<u8>> {
    let bad = |msg| err(422, "invalid_item_icon", msg);
    if bytes.len() > 200 * 1024 {
        return Err(bad("图标不能超过 200 KB"));
    }
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(bad("请选择透明 PNG 图标"));
    }
    let mut dec = png::Decoder::new(Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND);
    let mut reader = dec.read_info().map_err(|_| bad("无法读取 PNG 图标"))?;
    if reader.info().size() != (100, 100) {
        return Err(bad("图标须为 100 × 100 像素"));
    }
    let mut pixels = vec![0; reader.output_buffer_size().ok_or_else(storage)?];
    let info = reader
        .next_frame(&mut pixels)
        .map_err(|_| bad("无法读取 PNG 图标"))?;
    if !matches!(
        info.color_type,
        png::ColorType::Rgba | png::ColorType::GrayscaleAlpha
    ) {
        return Err(bad("图标须包含透明通道"));
    }
    if (info.width, info.height) != (100, 100) {
        return Err(bad("图标须为 100 × 100 像素"));
    }
    let mut out = vec![];
    let mut enc = png::Encoder::new(&mut out, 100, 100);
    enc.set_color(info.color_type);
    enc.set_depth(info.bit_depth);
    enc.write_header()
        .map_err(discard)?
        .write_image_data(&pixels[..info.buffer_size()])
        .map_err(discard)?;
    Ok(out)
}
