use super::*;
use std::collections::HashMap;
fn account_error(e: Error) -> Error {
    if e.0 == 404 {
        err(404, "missing", "账号不存在")
    } else {
        e
    }
}
fn check_game(g: &str, actual: &str) -> Result<()> {
    let expected = match g {
        "daihao" => "代号鸢",
        "ru" => "如鸢",
        _ => return Err(err(400, "game", "游戏仅支持 daihao 或 ru")),
    };
    if expected != actual {
        return Err(err(400, "game", "游戏与子账号所属游戏不一致"));
    }
    Ok(())
}
fn missing(k: &str) -> Error {
    err(400, "missing", format!("请求参数缺失:{k}"))
}
impl Catalogs {
    async fn insert_missing(&self, t: &str, row: Document) -> Result<()> {
        match self.rows(t).insert_one(row).await.map_err(mongo) {
            Ok(_) => Ok(()),
            Err(e) if e.1["code"] == "duplicate" => Ok(()),
            Err(e) => Err(e),
        }
    }
    async fn seed_rows(&self, table: &str, rows: Vec<Document>) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        // An ordered insert stops at the first error. Only a definite duplicate
        // allows processing the remaining rows, in the original order.
        let Err(error) = self.rows(table).insert_many(&rows).ordered(true).await else {
            return Ok(());
        };
        let ErrorKind::InsertMany(batch) = error.kind.as_ref() else {
            return Err(mongo(error));
        };
        let Some([duplicate]) = batch.write_errors.as_deref() else {
            return Err(storage());
        };
        if batch.write_concern_error.is_some()
            || !matches!(duplicate.code, 11000 | 11001 | 12582)
            || duplicate.index >= rows.len()
        {
            return Err(storage());
        }
        for row in rows.into_iter().skip(duplicate.index + 1) {
            self.insert_missing(table, row).await?;
        }
        Ok(())
    }
    pub(super) async fn seed(&self) -> Result<()> {
        let mut data: Value = serde_json::from_str(include_str!(
            "../../../../backend/src/main/resources/ledger/catalog-v1.json"
        ))
        .map_err(|_| storage())?;
        for (k, t, class) in [
            ("packages", PACKAGE, "LedgerCatalogPackage"),
            ("campaigns", CAMPAIGN, "LedgerCampaign"),
        ] {
            let mut rows = Vec::new();
            for row in data[k].as_array_mut().ok_or_else(storage)? {
                ledger::fill(row, true);
                rows.push(write(row, class)?);
            }
            self.seed_rows(t, rows).await?;
        }
        let settings = &mut data["settings"];
        settings["id"] = json!("default");
        ledger::fill(settings, true);
        self.insert_missing(SETTINGS, write(settings, "LedgerCatalogSettings")?)
            .await?;
        for g in ["daihao", "ru"] {
            self.insert_missing(
                SETTINGS,
                write(
                    &json!({"id":format!("counter:{g}"),"last_id":999999}),
                    "LedgerCatalogSequence",
                )?,
            )
            .await?
        }
        Ok(())
    }
    pub(super) async fn catalog(&self, c: Command) -> Result<Value> {
        if matches!(c.op, Catalog | AdminCatalog) {
            let public = c.op == Catalog;
            // Spring sorts the collection scan stably. Mongo sort can reorder ties across games.
            let mut packages = self.list(PACKAGE, doc! {}, doc! {}).await?;
            for p in &mut packages {
                ledger::fill(p, false);
                *p = fields(
                    p,
                    "id game content_id name points draws limit price_usd price_cny category sort_id extra enabled version updated_at quota_batch",
                )
            }
            packages.retain(|p| !public || p["enabled"] == true);
            packages.sort_by_key(|p| (p["sort_id"].as_i64(), p["content_id"].as_i64()));
            let mut campaigns = self.list(CAMPAIGN, doc! {}, doc! {}).await?;
            campaigns.retain(|p| !public || p["status"] == "published");
            campaigns.sort_by_key(|c| instant(&c["ends_at"]).ok());
            for p in &mut campaigns {
                ledger::fill(p, false);
                *p = fields(
                    p,
                    "id game name starts_at ends_at time_zone status tiers source_note version updated_at",
                );
                let tiers = p["tiers"].as_array_mut().ok_or_else(storage)?;
                tiers.retain(|t| !public || t["enabled"] == true);
                for t in tiers {
                    *t = fields(t, "points rewards sort_id enabled");
                    for r in t["rewards"].as_array_mut().ok_or_else(storage)? {
                        *r = fields(r, "name count")
                    }
                }
            }
            let mut settings = self
                .one(SETTINGS, doc! {"_id":"default"})
                .await?
                .ok_or_else(|| err(503, "missing", "公共目录尚未初始化"))?;
            ledger::fill(&mut settings, false);
            return Ok(
                json!({"packages":packages,"campaigns":campaigns,"settings":fields(&settings,"id exchange_rate version updated_at")}),
            );
        }
        let (table, class, id) = match c.op {
            Settings => (SETTINGS, "LedgerCatalogSettings", "default"),
            CreatePackage | UpdatePackage => (PACKAGE, "LedgerCatalogPackage", c.id.as_str()),
            _ => (CAMPAIGN, "LedgerCampaign", c.id.as_str()),
        };
        let old = if id.is_empty() {
            Value::Null
        } else {
            self.one(table, doc! {"_id":id})
                .await?
                .ok_or_else(|| match table {
                    PACKAGE => err(404, "missing", "礼包不存在"),
                    CAMPAIGN => err(404, "missing", "活动不存在"),
                    _ => err(503, "missing", "默认设置未初始化"),
                })?
        };
        let mut value = match table {
            PACKAGE => ledger::package(&c.body, &old)?,
            CAMPAIGN => ledger::campaign(&c.body, &old, c.op == PreviewCampaign)?,
            _ => ledger::settings(&c.body, &old)?,
        };
        if c.op == PreviewCampaign {
            return Ok(value);
        }
        if c.op == CreatePackage {
            let game = s(&value["game"]).to_string();
            let counter = self
                .rows(SETTINGS)
                .find_one_and_update(
                    doc! {"_id":format!("counter:{game}"),"lastId":{"$lt":999999999_i64}},
                    doc! {"$inc":{"lastId":1_i64}},
                )
                .return_document(ReturnDocument::After)
                .await
                .map_err(mongo)?
                .ok_or_else(storage)?;
            let n = counter.get_i64("lastId").map_err(|_| storage())?;
            value["id"] = json!(format!("{game}:{n}"));
            value["content_id"] = json!(n)
        }
        self.save(table, class, &value, old["version"].as_i64())
            .await
            .map_err(|e| if e.0 == 409 { ledger::conflict() } else { e })?;
        self.public_ledger.invalidate(None);
        let resource = if table == SETTINGS {
            "settings:default"
        } else {
            s(&value["id"])
        };
        let mut audit = crate::admin::audit(
            &c.actor,
            "LEDGER_CATALOG_UPDATED",
            &format!("ledger:{resource}"),
            doc! {"ledger":{"value":audit_value(class,&old)}},
            doc! {"ledger":{"value":audit_value(class,&value)}},
            Utc::now(),
        );
        if old.is_null() {
            audit.remove("before");
        }
        self.rows(crate::admin::LOGS)
            .insert_one(audit)
            .await
            .map_err(mongo)?;
        Ok(value)
    }
    pub(super) async fn plans(&self, c: Command) -> Result<Value> {
        let table = self.rows(PLAN);
        let mut owner = doc! {"userId":&c.actor};
        let absent = || err(404, "missing", format!("方案不存在: {}", c.id));
        let old = if !c.id.is_empty() {
            owner.insert("_id", crate::auth::user_id(&c.id));
            self.one(PLAN, owner.clone()).await?.ok_or_else(absent)?
        } else {
            Value::Null
        };
        if c.op == Plan {
            return Ok(plan::response(&old, false));
        }
        if c.op == DeletePlan {
            if table.delete_one(owner).await.map_err(mongo)?.deleted_count == 0 {
                return Err(absent());
            }
            return Ok(json!(true));
        }
        let account = if c.op == Plans {
            c.param("account_id")
        } else {
            c.body["account_id"].as_str()
        };
        if let Some(a) = account {
            let game = self
                .account(&c.actor, a, None)
                .await
                .map_err(account_error)?;
            if c.op != Plans
                && c.body["version"] != if game == "代号鸢" { "daihao" } else { "ru" }
            {
                return Err(err(400, "game", "方案版本与账号所属游戏不一致"));
            }
        }
        if c.op == Plans {
            if let Some(v) = c.param("version") {
                owner.insert("version", v);
            }
            if let Some(a) = account {
                owner.insert("accountId", doc! {"$in":[a,null]});
            }
            let rows = self.list(PLAN, owner, doc! {"updatedAt":-1}).await?;
            return Ok(Value::Array(
                rows.iter().map(|r| plan::response(r, true)).collect(),
            ));
        }
        if c.op == CreatePlan
            && table.count_documents(owner.clone()).await.map_err(mongo)? as i64 >= self.max
        {
            return Err(err(
                429,
                "limit",
                format!("方案数量已达上限({}),请删除后再创建", self.max),
            ));
        }
        if !old["account_id"].is_null() && account.is_some_and(|a| old["account_id"] != a) {
            return Err(err(409, "account", "方案已绑定其他游戏账号"));
        }
        if !old["pricing"].is_null() && c.body["pricing"].is_null() {
            return Err(err(
                409,
                "pricing",
                "此方案包含新版币种或折扣设置，请刷新页面后再保存",
            ));
        }
        let now = Utc::now();
        let mut v = plan::normalize(&c.body, now.timestamp_millis())?;
        if account.is_none() {
            v["account_id"] = old["account_id"].clone()
        }
        v["user_id"] = json!(c.actor);
        v["updated_at"] = json!(now);
        v["created_at"] = if old.is_null() {
            json!(now)
        } else {
            old["created_at"].clone()
        };
        v["shared"] = json!(false);
        let row = write(&v, "LedgerPlan")?;
        if old.is_null() {
            let id = table.insert_one(row).await.map_err(mongo)?.inserted_id;
            v["id"] = json!(id.as_object_id().ok_or_else(storage)?.to_hex())
        } else {
            if table
                .replace_one(owner, row)
                .await
                .map_err(mongo)?
                .matched_count
                == 0
            {
                return Err(absent());
            }
            v["id"] = json!(c.id)
        }
        Ok(plan::response(&v, false))
    }
    pub(super) async fn purchases(&self, c: Command) -> Result<Value> {
        if c.op == Purchases {
            let a = c.param("account_id").ok_or_else(|| missing("account_id"))?;
            let g = c.param("game").ok_or_else(|| missing("game"))?;
            check_game(
                g,
                &self
                    .account(&c.actor, a, None)
                    .await
                    .map_err(account_error)?,
            )?;
            let packages = self
                .list(PACKAGE, doc! {"game":g,"enabled":{"$ne":false}}, doc! {})
                .await?;
            let keys: HashMap<_, _> = packages
                .iter()
                .filter_map(|p| Some((p["content_id"].as_i64()?, s(&p["quota_batch"]))))
                .collect();
            let rows = self
                .list(
                    PURCHASE,
                    doc! {"userId":&c.actor,"accountId":a,"game":g},
                    doc! {},
                )
                .await?;
            return Ok(Value::Array(
                rows.iter()
                    .filter(|r| {
                        r["content_id"]
                            .as_i64()
                            .and_then(|id| keys.get(&id).copied())
                            == r["quota_key"].as_str()
                            && r["quota_key"].is_string()
                    })
                    .map(|r| fields(r, "content_id quota_key purchased_qty updated_at"))
                    .collect(),
            ));
        }
        let p: ledger::Purchase = ledger::decode(&c.body)?;
        let mut tx = self.begin().await?;
        let actual = self
            .account(&c.actor, &p.account_id, Some(&mut tx))
            .await
            .map_err(account_error)?;
        check_game(&p.game, &actual)?;
        let pkg = self
            .rows(PACKAGE)
            .find_one(doc! {"_id":format!("{}:{}",p.game,p.content_id)})
            .session(&mut tx)
            .await
            .map_err(mongo)?
            .map(read)
            .transpose()?
            .unwrap_or_default();
        ledger::quantity(&p, &pkg)?;
        let mut q = doc! {"userId":&c.actor,"accountId":&p.account_id};
        self.fence(&q, &actual, &mut tx).await?;
        q.extend(doc! {"game":&p.game,"contentId":p.content_id,"quotaKey":&p.quota_key});
        let rows = self.rows(PURCHASE);
        let at = if p.purchased_qty == 0 {
            rows.delete_many(q).session(&mut tx).await.map_err(mongo)?;
            None
        } else if let Some(r) = rows
            .find_one(q.clone())
            .session(&mut tx)
            .await
            .map_err(mongo)?
            && r.get_i32("purchasedQty").ok() == Some(p.purchased_qty)
        {
            Some(*r.get_datetime("updatedAt").map_err(|_| storage())?)
        } else {
            let now = DateTime::now();
            rows.update_one(q,doc!{"$set":{"purchasedQty":p.purchased_qty,"updatedAt":now}}).upsert(true).session(&mut tx).await.map_err(mongo)?;
            Some(now)
        };
        tx.commit_transaction().await.map_err(mongo)?;
        Ok(
            json!({"content_id":p.content_id,"quota_key":p.quota_key,"purchased_qty":p.purchased_qty,"updated_at":at.and_then(|d|chrono::DateTime::from_timestamp_millis(d.timestamp_millis()))}),
        )
    }
}

// Admin logs store the data class rendering in ledger.value.
fn audit_value(class: &str, v: &Value) -> String {
    let keys = match class {
        "LedgerCatalogPackage" => {
            "id game content_id name points draws limit price_usd price_cny category sort_id extra enabled version updated_at quota_batch"
        }
        "LedgerCampaign" => {
            "id game name starts_at ends_at time_zone status tiers source_note version updated_at"
        }
        "LedgerTier" => "points rewards sort_id enabled",
        "LedgerReward" => "name count",
        _ => "id exchange_rate version updated_at",
    };
    let attrs = keys
        .split_whitespace()
        .map(|k| {
            let text = match &v[k] {
                Value::Array(items) => {
                    let child = if k == "tiers" {
                        "LedgerTier"
                    } else {
                        "LedgerReward"
                    };
                    format!(
                        "[{}]",
                        items
                            .iter()
                            .map(|r| audit_value(child, r))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
                Value::String(t) => t.clone(),
                other => other.to_string(),
            };
            format!("{}={text}", codec::camel(k))
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("{class}({attrs})")
}
