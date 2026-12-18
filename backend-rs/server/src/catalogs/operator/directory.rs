use super::*;
use files::{IMAGES, digest, field, url};
fn missing() -> Error {
    err(404, "operator_not_found", "Operator not found")
}
fn conflict() -> Error {
    err(409, "operator_conflict", "Operator already exists")
}
fn seed(v: &Value, version: &str) -> Result<Document> {
    let mut r = fields(v, "name alias prof games rarity");
    r["operator_id"] = v["id"].clone();
    r["special_oddity_name"] = json!(
        v["specialOddityName"]
            .as_str()
            .map(str::trim)
            .filter(|n| !n.is_empty())
    );
    r["sp_of"] = v["spOf"].clone();
    r["sub_prof"] = json!(array(&v["subProf"]));
    r["catalog_version"] = json!(version);
    r["created_at"] = timestamp();
    if r["rarity"].is_null() {
        r["rarity"] = json!(5)
    }
    if r["name"].is_null() {
        r["name"] = v["id"].clone()
    }
    if r["prof"].is_null() {
        r["prof"] = json!([])
    }
    if array(&r["games"]).is_empty() {
        r["games"] = json!(["如鸢", "代号鸢"])
    }
    r["discs"] = json!(
        array(&v["discs"])
            .iter()
            .map(|d| fields(d, "ot_name abbreviation color desp aliases desp_aliases"))
            .collect::<Vec<_>>()
    );
    r["star_stones"] = if array(&v["starStones"]).is_empty() {
        json!([{"name":"主星石","type":"main"},{"name":"辅星石","type":"assist"}])
    } else {
        json!(
            array(&v["starStones"])
                .iter()
                .map(|x| fields(x, "name type"))
                .collect::<Vec<_>>()
        )
    };
    write(&r, "OperatorCatalogEntity")
}
fn backfill(old: &Value, resource: &Value, version: &Value) -> Document {
    let mut set = doc! {};
    for (key, k) in [
        ("sp_of", "spOf"),
        ("special_oddity_name", "specialOddityName"),
    ] {
        if old[key].is_null()
            && let Some(name) = resource[k]
                .as_str()
                .map(str::trim)
                .filter(|x| !x.is_empty())
        {
            set.insert(k, name);
            if k == "specialOddityName" {
                set.insert("catalogVersion", s(version));
            }
        }
    }
    set
}
impl Catalogs {
    pub(in crate::catalogs) async fn maa_catalog(&self) -> Result<Value> {
        let mut tx = self.db.client().start_session().await.map_err(mongo)?;
        let rows = self.directory(&mut tx, doc! {}).await?;
        let version = rows
            .iter()
            .map(|c| s(&c["catalog_version"]))
            .max()
            .ok_or_else(storage)?;
        let mut out = vec![];
        for c in rows.iter().filter(|c| !array(&c["discs"]).is_empty()) {
            let mut item = json!({"id":c["operator_id"],"name":c["name"],"name_en":c["name"],"alias":s(&c["alias"]),"alt_name":c["name"],"rarity":c["rarity"]});
            for key in ["avatar", "xinzhi"] {
                let hash = format!("{key}_sha256");
                if let (Some(url), Some(h)) = (c[key].as_str(), c[&hash].as_str())
                    && (key != "avatar" || !h.trim().is_empty())
                {
                    item[format!("{key}_url")] = json!(format!(
                        "{url}?v={}",
                        h.chars().take(16).collect::<String>()
                    ));
                    item[hash] = json!(h);
                }
            }
            item["prof"] = c["prof"].clone();
            item["subProf"] = c["sub_prof"].clone();
            item["games"] = c["games"].clone();
            let mut discs = Vec::new();
            for d in array(&c["discs"]) {
                let mut disc = json!({
                    "ot_name":d["ot_name"],"abbreviation":s(&d["abbreviation"]),
                    "color":s(&d["color"]),"desp":s(&d["desp"])
                });
                for k in ["aliases", "desp_aliases"] {
                    if !array(&d[k]).is_empty() {
                        disc[k] = d[k].clone()
                    }
                }
                discs.push(disc);
            }
            item["discs"] = Value::Array(discs);
            out.push(item)
        }
        let professions: Value = serde_json::from_str(include_str!(
            "../../../../../backend/src/main/resources/operator/professions.json"
        ))
        .map_err(discard)?;
        if array(&professions).is_empty() {
            return Err(storage());
        }
        Ok(
            json!({"OPERATORS":out,"PROFESSIONS":professions,"catalog_schema_version":1,"catalog_version":version}),
        )
    }
    pub(super) async fn directory(&self, tx: &mut Tx, filter: Document) -> Result<Vec<Value>> {
        let mut cursor = self
            .rows(CATALOG)
            .find(filter)
            .sort(doc! {"operatorId":1})
            .session(&mut *tx)
            .await
            .map_err(mongo)?;
        let mut all = vec![];
        while let Some(row) = cursor.next(&mut *tx).await {
            let entry = read(row.map_err(mongo)?)?;
            if !entry["operator_id"].is_string()
                || !entry["games"].is_array()
                || !entry["catalog_version"].is_string()
            {
                return Err(storage());
            }
            all.push(entry)
        }
        Ok(all)
    }
    pub(in crate::catalogs) async fn ensure_operators(&self) -> Result<()> {
        self.operators
            .seeded
            .get_or_try_init(|| async {
                let seed_rows: Vec<Value> = serde_json::from_str(include_str!(
                    "../../../../../backend/src/main/resources/operator/operators.json"
                ))
                .map_err(discard)?;
                let mut tx = self.begin().await?;
                let old = self.directory(&mut tx, doc! {}).await?;
                let date = chrono::Local::now().date_naive().to_string();
                let version = timestamp();
                let col = self.rows(CATALOG);
                let resources: HashMap<_, _> = seed_rows.iter().map(|v| (s(&v["id"]), v)).collect();
                let mut rows = old;
                if rows.is_empty() {
                    for v in seed_rows.iter().filter(|v| !s(&v["id"]).trim().is_empty()) {
                        let d = seed(v, &date)?;
                        col.insert_one(&d).session(&mut tx).await.map_err(mongo)?;
                        rows.push(read(d)?);
                    }
                }
                for row in rows {
                    let id = s(&row["operator_id"]);
                    let mut set = resources
                        .get(id)
                        .map(|v| backfill(&row, v, &version))
                        .unwrap_or_default();
                    // Reads and field-level updates share the same Mongo snapshot. A competing
                    // edit aborts the transaction. An explicit empty link must stay cleared.
                    for group in ["xinzhi", "portrait", "avatar"] {
                        if group == "xinzhi" && !resources.contains_key(id) {
                            continue;
                        }
                        if row[format!("{group}_link")].is_null()
                            && let Some(link) = self.images.initial(group, id)
                        {
                            set.insert(format!("{group}Link"), link);
                            if group != "xinzhi" && row[format!("{group}_crop")].is_null() {
                                let crop = self.images.initial_crop(group, id).map_err(discard)?;
                                set.insert(format!("{group}Crop"), mongodb::bson::serialize_to_document(&crop).map_err(discard)?);
                            }
                        }
                    }
                    for i in IMAGES {
                        if let Some(hash) = self.operators.files.backfill(i, id).await? {
                            let k = field(i);
                            if row[k].is_null() || row[format!("{k}_sha256")] != hash {
                                set.insert(k, url(i, id));
                                set.insert(format!("{k}Sha256"), hash);
                            }
                        }
                    }
                    if !set.is_empty() {
                        col.update_one(doc! {"operatorId":id}, doc! {"$set":set})
                            .session(&mut tx)
                            .await
                            .map_err(mongo)?;
                    }
                }
                tx.commit_transaction().await.map_err(mongo)?;
                Ok::<(), Error>(())
            })
            .await
            .map(|_| ())
    }
    pub(in crate::catalogs) async fn public_operators(&self) -> Result<Arc<Value>> {
        self.ensure_operators().await?;
        self.operators.public.get("",async {
            let mut tx = self.begin().await?;
            let rows = self.directory(&mut tx,doc!{}).await?;
            let version = self.operators.last_version.read().map_err(discard)?.clone()
                .or_else(|| rows.iter().map(|x|s(&x["catalog_version"])).max().map(str::to_owned))
                .unwrap_or_else(||chrono::Local::now().date_naive().to_string());
            let values = rows.iter().map(|v|catalog::public_response(v,&self.images)).collect::<Result<Vec<_>>>()?;
            tx.commit_transaction().await.map_err(mongo)?;
            Ok(Arc::new(json!({"format":"myshare-operator-catalog","version":1,"catalog_version":version,"operators":values})))
        }).await
    }
    pub(super) async fn manage_operators(&self, c: &Command) -> Result<Value> {
        self.ensure_operators().await?;
        let _lock = self.operators.edits.lock().await;
        let mut tx = self.begin().await?;
        let col = self.rows(CATALOG);
        let id = if c.op == Create {
            s(&c.body["id"])
        } else {
            &c.id
        };
        let q = doc! {"operatorId":id};
        if c.op == Admin {
            let all = self.directory(&mut tx, doc! {}).await?;
            tx.commit_transaction().await.map_err(mongo)?;
            return all
                .iter()
                .map(|r| catalog::response(r, true))
                .collect::<Result<Vec<_>>>()
                .map(Value::Array);
        }
        if c.op == Update && c.body["id"] != id {
            return Err(invalid("Path id and body id must match"));
        }
        let version = timestamp();
        let value = match c.op {
            Create | Update => {
                let mut all = self.directory(&mut tx, doc! {}).await?;
                let old = all.iter().find(|v| v["operator_id"] == id);
                if c.op == Create && old.is_some() {
                    return Err(conflict());
                }
                if c.op == Update && old.is_none() {
                    return Err(missing());
                }
                let mut v = catalog::edit(&c.body, old.unwrap_or(&Value::Null), &all, &self.images)?;
                v["catalog_version"] = version.clone();
                let row = if c.op == Create {
                    v["created_at"] = timestamp();
                    col.insert_one(write(&v, "OperatorCatalogEntity")?)
                        .session(&mut tx)
                        .await
                        .map_err(|e| {
                            let e = mongo(e);
                            if e.1["code"] == "duplicate" {
                                conflict()
                            } else {
                                e
                            }
                        })?;
                    v
                } else {
                    let mut set = write(&v, "OperatorCatalogEntity")?;
                    set.remove("_class");
                    let mut unset = doc! {};
                    for k in ["spOf", "alias"] {
                        if !set.contains_key(k) {
                            unset.insert(k, "");
                        }
                    }
                    read(
                        col.find_one_and_update(q, doc! {"$set":set,"$unset":unset})
                            .return_document(ReturnDocument::After)
                            .session(&mut tx)
                            .await
                            .map_err(mongo)?
                            .ok_or_else(missing)?,
                    )?
                };
                all.retain(|o| o["operator_id"] != id);
                all.push(row.clone());
                self.sync_game_links(&all, Some(id), &mut tx)
                    .await
                    .map_err(|e| {
                        if e.0 == 409 {
                            err(409, "catalog_sync_conflict", "目录已变化，请重新保存")
                        } else {
                            e
                        }
                    })?;
                catalog::response(&row, true)?
            }
            Delete => {
                if self.in_tx(CATALOG, q.clone(), &mut tx).await?.is_none() {
                    return Err(missing());
                }
                if self
                    .in_tx(CATALOG, doc! {"spOf":id}, &mut tx)
                    .await?
                    .is_some()
                {
                    return Err(err(
                        409,
                        "operator_has_forms",
                        "Remove movie-form relations before deleting their base",
                    ));
                }
                col.delete_one(q).session(&mut tx).await.map_err(mongo)?;
                col.find_one_and_update(doc! {}, doc! {"$set":{"catalogVersion":s(&version)}})
                    .sort(doc! {"operatorId":1})
                    .session(&mut tx)
                    .await
                    .map_err(mongo)?;
                json!(true)
            }
            Image(kind) => {
                if self.in_tx(CATALOG, q.clone(), &mut tx).await?.is_none() {
                    return Err(missing());
                }
                self.operators
                    .files
                    .change(kind, id, c.file.as_deref())
                    .await?;
                let k = field(kind);
                let hash = format!("{k}Sha256");
                let update = if let Some(file) = &c.file {
                    doc! {"$set":{(k):url(kind,id),(hash):digest(file)}}
                } else {
                    doc! {"$unset":{(k):"",(hash):""}}
                };
                let d = col
                    .find_one_and_update(q, update)
                    .return_document(ReturnDocument::After)
                    .session(&mut tx)
                    .await
                    .map_err(mongo)?
                    .ok_or_else(missing)?;
                catalog::response(&read(d)?, true)?
            }
            _ => return Err(storage()),
        };
        let result = tx.commit_transaction().await;
        if matches!(c.op, Create | Update | Delete) {
            *self.operators.last_version.write().map_err(discard)? =
                result.is_ok().then(|| s(&version).to_owned());
        }
        self.operators.public.invalidate(None);
        self.public_recruitment.invalidate(None);
        result.map_err(mongo)?;
        if c.op == Delete {
            for i in IMAGES {
                let _ = self.operators.files.change(i, id, None).await;
            }
        }
        Ok(value)
    }
}
/// Scoped to one transaction. Point reads (including misses) and the reverse form index
/// are shared by all patches in one record, never by successive imports.
#[derive(Default)]
pub(super) struct RecordCatalog {
    pub entries: HashMap<String, Value>,
    forms: HashMap<String, Vec<String>>,
}
impl RecordCatalog {
    pub async fn load(&mut self, db: &Catalogs, tx: &mut Tx, ids: &[String]) -> Result<()> {
        let missing: Vec<_> = ids
            .iter()
            .filter(|id| !self.entries.contains_key(*id))
            .cloned()
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        for row in db
            .directory(tx, doc! {"operatorId":{"$in":&missing}})
            .await?
        {
            self.entries.insert(s(&row["operator_id"]).into(), row);
        }
        for id in missing {
            self.entries.entry(id).or_default();
        }
        Ok(())
    }
    pub async fn members(&mut self, db: &Catalogs, tx: &mut Tx, id: &str) -> Result<Vec<String>> {
        let base = self.entries[id]["sp_of"].as_str().unwrap_or(id).to_owned();
        if !self.forms.contains_key(&base) {
            let bases: HashSet<String> = self
                .entries
                .values()
                .filter(|v| !v.is_null())
                .map(|v| v["sp_of"].as_str().unwrap_or(s(&v["operator_id"])))
                .filter(|k| !self.forms.contains_key(*k))
                .map(str::to_owned)
                .collect();
            let bases: Vec<_> = bases.into_iter().collect();
            for k in &bases {
                self.forms.insert(k.clone(), vec![k.clone()]);
            }
            for v in db.directory(tx, doc! {"spOf":{"$in":bases}}).await? {
                let key = s(&v["operator_id"]).to_owned();
                let names = self.forms.get_mut(s(&v["sp_of"])).ok_or_else(storage)?;
                if !names.contains(&key) {
                    names.push(key.clone());
                }
                self.entries.insert(key, v);
            }
        }
        self.forms.get(&base).cloned().ok_or_else(storage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resource_codec_and_missing_only_backfill() {
        let node = json!({"id":"char_a","specialOddityName":" Test ","spOf":"char_b","discs":[{"ot_name":"A","desp_aliases":["B"]}]});
        let doc = seed(&node, "v1").unwrap();
        assert_eq!(doc.get_i32("rarity").unwrap(), 5);
        assert!(doc.get_datetime("createdAt").is_ok());
        assert_eq!(doc.get_str("operatorId").unwrap(), "char_a");
        let row = read(doc).unwrap();
        assert_eq!(row["discs"][0]["desp_aliases"][0], "B");
        assert!(backfill(&row, &node, &json!("v2")).is_empty());
        let delta = backfill(&json!({"sp_of":"char_c"}), &node, &json!("v2"));
        assert_eq!(
            delta,
            doc! {"specialOddityName":"Test","catalogVersion":"v2"}
        );
    }
    #[test]
    fn shared_resources_parse_and_project() {
        let rules: Value = serde_json::from_str(include_str!(
            "../../../../../backend/src/main/resources/operator/relationships.json"
        ))
        .unwrap();
        profile::validate_rules(&rules).unwrap();
        let raw: Vec<Value> = serde_json::from_str(include_str!(
            "../../../../../backend/src/main/resources/operator/operators.json"
        ))
        .unwrap();
        let rows = raw
            .iter()
            .map(|v| read(seed(v, "v").unwrap()).unwrap())
            .collect::<Vec<_>>();
        assert!(!rows.is_empty());
        for row in &rows {
            catalog::response(row, false).unwrap();
        }
        let snapshot = profile::snapshot("如鸢", &rules, &rows).unwrap();
        assert!(
            snapshot["operators"]
                .as_object()
                .is_some_and(|m| !m.is_empty())
        );
    }
}
