use super::*;
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};
pub(super) mod validation;
use validation::*;
const B: &str = "bond_catalogs";
const A: &str = "achievement_catalogs";
fn table(bond: bool) -> &'static str {
    if bond { B } else { A }
}
fn empty(g: &str, bond: bool) -> Value {
    if bond {
        return json!({"game":g,"revision":0,"published":{"catalog_version":format!("bonds-empty-{g}"),"game":g,"entries":[],"achievement_targets":[]},"draft":[],"history":[],"identities":[],"synced_sources":{},"write_fence":0});
    }
    let content = json!({"game":g,"data_status":"empty","coverage":"","categories":[],"entries":[],"retired_ids":[],"catalog_version":"","reward_items":[],"point_tracks":[],"reward_filter_keys":[]});
    json!({"game":g,"revision":0,"published":{"version":format!("achievement-empty-{g}"),"content":content,"published_at":"1970-01-01T00:00:00Z","published_by":""},"draft":content,"history":[],"identities":{},"issued_ids":[],"category_ids":[],"synced_sources":{}})
}
fn defaults(v: &mut Value, template: &Value) {
    if !v.is_object() {
        return;
    }
    if let Some(m) = template.as_object() {
        for (k, x) in m {
            if v.get(k).is_none() {
                v[k] = x.clone()
            }
        }
    }
}
fn decode(raw: Option<Value>, g: &str, bond: bool) -> Result<Value> {
    let template = empty(g, bond);
    let mut v = raw.unwrap_or_else(|| template.clone());
    if !v["published"].is_object()
        || !bond && (!v["draft"].is_object() || !v["published"]["content"].is_object())
    {
        return Err(storage());
    }
    v.as_object_mut().ok_or_else(storage)?.shift_remove("id");
    defaults(&mut v, &template);
    if bond {
        defaults(&mut v["published"], &template["published"]);
        for k in ["draft", "identities"] {
            for x in v[k].as_array_mut().ok_or_else(storage)? {
                if !x.is_object() {
                    return Err(storage());
                }
                defaults(x, &json!({"status":"active"}))
            }
        }
        for x in v["published"]["entries"]
            .as_array_mut()
            .ok_or_else(storage)?
        {
            if !x.is_object() {
                return Err(storage());
            }
            defaults(x, &json!({"status":"active"}))
        }
    } else {
        for k in ["draft", "published/content"] {
            let x = v.pointer_mut(&format!("/{k}")).ok_or_else(storage)?;
            if !x.is_object() {
                return Err(storage());
            }
            defaults(x, &template["draft"]);
            for cat in x["categories"].as_array_mut().ok_or_else(storage)? {
                if !cat.is_object() {
                    return Err(storage());
                }
                defaults(cat, &json!({"sort":0,"enabled":true}))
            }
        }
    }
    Ok(v)
}
fn inspect(v: &mut Value) -> Result<Vec<String>> {
    let mut issues = vec![];
    for k in ["published/content", "draft"] {
        let rows = v
            .pointer_mut(&format!("/{k}/entries"))
            .and_then(Value::as_array_mut)
            .ok_or_else(storage)?;
        for r in rows {
            normalize_entry(r, k.split_once('/').map_or(k, |(key, _)| key), &mut issues);
        }
    }
    for (i, h) in v["history"]
        .as_array_mut()
        .ok_or_else(storage)?
        .iter_mut()
        .enumerate()
    {
        for r in h["content"]["entries"].as_array_mut().ok_or_else(storage)? {
            normalize_entry(r, &format!("history[{i}]"), &mut issues);
        }
    }
    for (id, r) in v["identities"].as_object_mut().ok_or_else(storage)? {
        normalize_entry(r, &format!("identities[{id}]"), &mut issues);
    }
    Ok(issues)
}
fn conflict() -> Error {
    err(
        409,
        "achievement_catalog_conflict",
        "目录版本冲突，未覆盖其他管理员的修改",
    )
}
// The stored documents omit nulls. Reconstruct the Jackson DTO only on output,
// after compatibility inspection and without changing catalog writes or hashes.
pub(super) fn entry_response(entry: &Value) -> Value {
    fields(entry, "achievement_id game category_id name condition sort is_hidden rewards target linked_metric operator_ids")
}
fn content_response(content: &Value) -> Value {
    let mut out = content.clone();
    out["entries"] = Value::Array(array(&content["entries"]).iter().map(entry_response).collect());
    out
}
fn view(v: &Value, issues: &[String]) -> Value {
    let publication = |row: &Value| {
        let mut out = fields(row, "version content published_at published_by restored_from");
        out["content"] = content_response(&row["content"]);
        out
    };
    let history: Vec<_> = array(&v["history"]).iter().map(publication).collect();
    json!({"revision":v["revision"],"published":publication(&v["published"]),"draft":content_response(&v["draft"]),"history":history,"compatibility_issues":issues,"reward_items":v["draft"]["reward_items"]})
}
fn uid(prefix: &str) -> String {
    format!("{prefix}_{}", Uuid::new_v4().simple())
}
fn aid(g: &str) -> String {
    uid(if g == "如鸢" { "yh_ry" } else { "yh_dhy" })
}
fn push(v: &mut Value, x: Value) -> Result<()> {
    v.as_array_mut().ok_or_else(storage)?.push(x);
    Ok(())
}
fn coverage(v: &mut Value) {
    let empty = array(&v["entries"])
        .iter()
        .all(|e| array(&v["retired_ids"]).contains(&e["achievement_id"]));
    let status = if empty {
        "empty"
    } else if v["data_status"] == "empty" {
        "partial"
    } else {
        s(&v["data_status"])
    }
    .to_owned();
    if v["data_status"] != status || s(&v["coverage"]).trim().is_empty() {
        v["coverage"] = json!(if empty {
            "当前目录暂无成就。"
        } else {
            "当前收录的成就资料。"
        })
    }
    v["data_status"] = json!(status)
}
fn identity(e: &Value) -> Value {
    let mut ids = array(&e["members"]).to_vec();
    ids.sort_by(|a, b| s(a).cmp(s(b)));
    json!([ids, e["action"], e["weather"]])
}
fn link_existing_achievement(dest: &mut Value, entry: &Value, category: &Value) -> Result<bool> {
    let id = s(&entry["achievement_id"]);
    let sources = dest["synced_sources"].as_object().ok_or_else(storage)?;
    let identities = dest["identities"].as_object().ok_or_else(storage)?;
    let existing = array(&dest["draft"]["entries"])
        .iter()
        .chain(identities.values())
        .find(|row| {
            row["name"] == entry["name"]
                && row["condition"] == entry["condition"]
                && !sources.iter().any(|(source, target)| {
                    source != id && *target == row["achievement_id"]
                })
                && [&dest["draft"], &dest["published"]["content"]]
                    .into_iter()
                    .chain(array(&dest["history"]).iter().map(|h| &h["content"]))
                    .flat_map(|content| array(&content["categories"]))
                    .find(|cat| cat["category_id"] == row["category_id"])
                    .is_some_and(|cat| cat["name"] == category["name"])
        });
    let Some(row) = existing else {
        return Ok(false);
    };
    dest["synced_sources"][id] = row["achievement_id"].clone();
    Ok(true)
}
pub(super) fn wide(d: &mut Document) {
    for (k, x) in d.iter_mut() {
        match x {
            Bson::Document(n) => wide(n),
            Bson::Array(a) => {
                for e in a {
                    if let Bson::Document(n) = e {
                        wide(n)
                    }
                }
            }
            Bson::Int32(i) if matches!(k.as_str(), "target" | "at" | "quantity") => {
                *x = Bson::Int64((*i).into())
            }
            _ => {}
        }
    }
}
pub(super) fn encode_catalog(v: &Value, bond: bool) -> Result<Document> {
    let mut copy = v.clone();
    let obj = copy.as_object_mut().ok_or_else(storage)?;
    obj.shift_remove("game");
    obj.shift_remove("synced_sources");
    if !bond {
        obj.shift_remove("identities");
    }
    let mut d = write(
        &copy,
        if bond {
            "BondCatalog"
        } else {
            "AchievementCatalog"
        },
    )?;
    d.insert("_id", s(&v["game"]));
    let mut sources = Document::new();
    for (k, x) in v["synced_sources"].as_object().ok_or_else(storage)? {
        sources.insert(k, s(x));
    }
    d.insert("syncedSources", sources);
    if !bond {
        let mut ids = Document::new();
        for (k, x) in v["identities"].as_object().ok_or_else(storage)? {
            let mut row = write(x, "")?;
            row.remove("_class");
            ids.insert(k, row);
        }
        d.insert("identities", ids);
        wide(&mut d)
    }
    Ok(d)
}
type Imports = HashMap<String, (Value, std::time::Instant)>;
static IMPORTS: LazyLock<Mutex<Imports>> = LazyLock::new(Default::default);
impl Catalogs {
    // Public reads must not deserialize unpublished drafts or historical documents.
    pub(super) async fn published_row(
        &self,
        g: &str,
        bond: bool,
        tx: &mut ClientSession,
    ) -> Result<Value> {
        validate_game(g)?;
        let raw = self
            .rows(table(bond))
            .find_one(doc! {"_id":g})
            .projection(doc! {"published":1})
            .session(tx)
            .await
            .map_err(mongo)?;
        let mut v = empty(g, bond);
        if let Some(raw) = raw {
            v["published"] = read(
                raw.get_document("published")
                    .map_err(|_| storage())?
                    .clone(),
            )?;
            if bond
                && (!v["published"]["catalog_version"].is_string() || v["published"]["game"] != g)
                || !bond
                    && (!v["published"]["version"].is_string()
                        || v["published"]["content"]["game"] != g)
            {
                return Err(storage());
            }
        }
        decode(Some(v), g, bond)
    }
    pub(super) async fn catalog_row(&self, g: &str, bond: bool) -> Result<Value> {
        validate_game(g)?;
        decode(self.one(table(bond), doc! {"_id":g}).await?, g, bond)
    }
    async fn store_catalog(&self, v: &mut Value, bond: bool, tx: &mut ClientSession) -> Result<()> {
        let rev = v["revision"].as_i64().ok_or_else(storage)?;
        v["revision"] = json!(rev.checked_add(1).ok_or_else(conflict)?);
        if tree_bytes(v).len() > 12582912 || array(&v["identities"]).len() > 5000 {
            return Err(invalid("目录含历史身份最多5000条、12MiB"));
        }
        if !bond {
            let mut keys: HashSet<_> = v["identities"]
                .as_object()
                .ok_or_else(storage)?
                .keys()
                .cloned()
                .collect();
            for x in [&v["draft"], &v["published"]["content"]]
                .into_iter()
                .chain(array(&v["history"]).iter().map(|h| &h["content"]))
            {
                for e in array(&x["entries"]) {
                    keys.insert(s(&e["achievement_id"]).to_string());
                }
            }
            if keys.len() > 5000 {
                return Err(invalid("目录含历史身份最多5000条"));
            }
        }
        let d = encode_catalog(v, bond)?;
        let col = self.rows(table(bond));
        if (!bond || rev != 0)
            && col
                .replace_one(doc! {"_id":s(&v["game"]),"revision":rev}, &d)
                .session(&mut *tx)
                .await
                .map_err(mongo)?
                .modified_count
                == 1
        {
            return Ok(());
        }
        if rev != 0 {
            return Err(conflict());
        }
        col.insert_one(d).session(tx).await.map_err(mongo)?;
        Ok(())
    }
    async fn persist_catalog(
        &self,
        v: &mut Value,
        bond: bool,
        ops: &[Value],
        tx: &mut ClientSession,
    ) -> Result<()> {
        self.store_catalog(v, bond, tx).await?;
        if v["game"] == "代号鸢" {
            self.sync_game_links(ops, None, tx).await?;
        }
        Ok(())
    }
    pub(super) async fn sync_game_links(&self, ops: &[Value], operator: Option<&str>, tx: &mut ClientSession) -> Result<()> {
        {
            for b in [true, false] {
                let Some(src) = self.in_tx(table(b), doc! {"_id":"代号鸢"}, tx).await? else {
                    continue;
                };
                let mut src = decode(Some(src), "代号鸢", b)?;
                let mut dest = decode(
                    self.in_tx(table(b), doc! {"_id":"如鸢"}, tx).await?,
                    "如鸢",
                    b,
                )?;
                let initial = dest["synced_sources"].clone();
                let mut added_achievement = false;
                let mut issues = vec![];
                if !b {
                    issues = inspect(&mut src)?;
                    issues.extend(inspect(&mut dest)?)
                }
                let source = if b {
                    &src["published"]
                } else {
                    &src["published"]["content"]
                };
                for e in array(&source["entries"]) {
                    let id = s(&e[if b { "bond_id" } else { "achievement_id" }]);
                    let ids = array(&e[if b { "members" } else { "operator_ids" }]);
                    if ids.is_empty()
                        || operator.is_some_and(|id| !ids.iter().any(|x| x == id))
                        || !available(ops, ids, "如鸢")
                        || !dest["synced_sources"][id].is_null()
                        || b && e["status"] != "active"
                        || !b && array(&source["retired_ids"]).contains(&e["achievement_id"])
                    {
                        continue;
                    }
                    if !issues.is_empty() {
                        return Err(conflict());
                    }
                    let mut next = e.clone();
                    next["game"] = json!("如鸢");
                    if b {
                        let old = array(&dest["identities"])
                            .iter()
                            .find(|x| identity(x) == identity(e));
                        let mapped = old
                            .map(|x| x["bond_id"].clone())
                            .unwrap_or_else(|| json!(uid("bond")));
                        if old.is_none() {
                            next["bond_id"] = mapped.clone();
                            push(&mut dest["draft"], next.clone())?;
                            push(&mut dest["identities"], next)?
                        }
                        dest["synced_sources"][id] = mapped
                    } else {
                        let key = format!("category:{}", s(&e["category_id"]));
                        let cat = array(&source["categories"])
                            .iter()
                            .find(|x| x["category_id"] == e["category_id"])
                            .ok_or_else(conflict)?;
                        if link_existing_achievement(&mut dest, e, cat)? {
                            continue;
                        }
                        let mapped = &dest["synced_sources"][&key];
                        let found = array(&dest["draft"]["categories"]).iter().find(|x| {
                            if mapped.is_null() {
                                x["name"] == cat["name"]
                            } else {
                                x["category_id"] == *mapped
                            }
                        });
                        let cid = if let Some(found) = found {
                            if found["enabled"] == false {
                                return Err(conflict());
                            }
                            found["category_id"].clone()
                        } else {
                            if !mapped.is_null() {
                                return Err(conflict());
                            }
                            let mut new = cat.clone();
                            let cid = json!(uid("cat"));
                            new["category_id"] = cid.clone();
                            push(&mut dest["draft"]["categories"], new)?;
                            push(&mut dest["category_ids"], cid.clone())?;
                            cid
                        };
                        dest["synced_sources"][key] = cid.clone();
                        next["category_id"] = cid;
                        for r in array(&e["rewards"]) {
                            if let Some(existing) = array(&dest["draft"]["reward_items"])
                                .iter()
                                .find(|x| x["item_key"] == r["item_key"])
                            {
                                if existing["name"] != r["name"]
                                    || !array(&existing["games"]).contains(&json!("如鸢"))
                                {
                                    return Err(conflict());
                                }
                            } else {
                                let mut item = array(&source["reward_items"])
                                    .iter()
                                    .find(|x| x["item_key"] == r["item_key"])
                                    .cloned()
                                    .ok_or_else(conflict)?;
                                if !array(&item["games"]).contains(&json!("如鸢")) {
                                    push(&mut item["games"], json!("如鸢"))?
                                }
                                push(&mut dest["draft"]["reward_items"], item)?
                            }
                        }
                        let mapped = json!(aid("如鸢"));
                        next["achievement_id"] = mapped.clone();
                        dest["synced_sources"][id] = mapped.clone();
                        push(&mut dest["issued_ids"], mapped)?;
                        push(&mut dest["draft"]["entries"], next)?;
                        added_achievement = true;
                        coverage(&mut dest["draft"])
                    }
                }
                if initial != dest["synced_sources"] {
                    if b {
                        validate_bonds(&dest["draft"], "如鸢")?
                    } else if added_achievement {
                        validate(&dest["draft"], ops, false)?;
                        if array(&dest["issued_ids"]).len() > 5000 {
                            return Err(conflict());
                        }
                    }
                    self.store_catalog(&mut dest, b, tx).await?
                }
            }
        }
        Ok(())
    }
    pub(super) async fn append_achievement(
        &self,
        entry: &Value,
        revision: i64,
        tx: &mut ClientSession,
    ) -> Result<Value> {
        let g = s(&entry["game"]);
        let mut v = decode(self.in_tx(A, doc! {"_id":g}, tx).await?, g, false)?;
        if v["revision"] != revision || !inspect(&mut v)?.is_empty() {
            return Err(conflict());
        }
        let ops = self.operators(tx).await?;
        let mut x = entry.clone();
        x["sort"] = json!(array(&v["draft"]["entries"]).len());
        x["achievement_id"] = json!(aid(g));
        x["operator_ids"] = json!([]);
        push(&mut v["issued_ids"], x["achievement_id"].clone())?;
        push(&mut v["draft"]["entries"], x.clone())?;
        v["draft"]["catalog_version"] = json!("");
        coverage(&mut v["draft"]);
        validate(&v["draft"], &ops, false)?;
        self.persist_catalog(&mut v, false, &ops, tx).await?;
        Ok(x)
    }
    pub(super) async fn manage(&self, c: Command) -> Result<Value> {
        let g = c.param("game").unwrap_or("");
        validate_game(g)?;
        let bond = matches!(c.op, AdminBond | BondCatalogExport | BondAction);
        let scope = c.param("scope").unwrap_or("");
        if c.op == AchievementCatalogExport && scope == "legacy" {
            let raw = self
                .rows(A)
                .find_one(doc! {"_id":g})
                .await
                .map_err(mongo)?
                .ok_or_else(|| invalid("目录不存在"))?;
            return Ok(
                json!({"format":"yuanhub-achievement-catalog-legacy","document":legacy_value(Bson::Document(raw))?}),
            );
        }
        let mut tx = self.begin().await?;
        let raw = self.in_tx(table(bond), doc! {"_id":g}, &mut tx).await?;
        if c.op == ReviewOptions && raw.is_none() {
            return Err(err(
                409,
                "achievement_catalog_not_ready",
                "目录尚未就绪，请联系维护者",
            ));
        }
        let mut v = decode(raw, g, bond)?;
        let issues = if bond { vec![] } else { inspect(&mut v)? };
        if c.op == AdminBond {
            fn publication(row: &Value) -> Value {
                fields(row, "catalog_version game entries published_at published_by achievement_targets")
            }
            v["published"] = publication(&v["published"]);
            v["history"] = Value::Array(array(&v["history"]).iter().map(publication).collect());
            return Ok(v);
        }
        if matches!(c.op, AdminAchievement | ReviewOptions) {
            return Ok(view(&v, &issues));
        }
        if matches!(c.op, BondCatalogExport | AchievementCatalogExport) {
            if !matches!(scope, "draft" | "published") {
                return Err(invalid("scope 只允许 draft 或 published"));
            }
            if !issues.is_empty() {
                return Err(invalid(
                    "旧目录含待核对资料，请选择 legacy 导出原始文档；标准导出会丢失旧字段，已阻止",
                ));
            }
            if bond {
                return Ok(
                    json!({"format":"yuanhub-bond-catalog","schema_version":1,"game":g,"entries":if scope=="draft"{&v["draft"]}else{&v["published"]["entries"]}}),
                );
            }
            let mut content = v["draft"].clone();
            if scope == "published" {
                content = v["published"]["content"].clone();
                content["catalog_version"] = v["published"]["version"].clone()
            }
            return Ok(
                json!({"format":"yuanhub-achievement-catalog","schema_version":1,"catalog":content_response(&content)}),
            );
        }
        let b = &c.body;
        let revision = b["expected_revision"]
            .as_i64()
            .filter(|x| (0..i64::MAX).contains(x))
            .ok_or_else(|| invalid("expected_revision 必须是非负整数"))?;
        if revision != v["revision"].as_i64().ok_or_else(storage)? || !issues.is_empty() {
            return Err(conflict());
        }
        if !b["restore_version"].is_null() && !b["restore_version"].is_string() {
            return Err(invalid("restore_version 必须为文本"));
        }
        let ops = self.operators(&mut tx).await?;
        let action = c.id.as_str();
        let extra = match action {
            "draft" if bond => "entries",
            "draft" => "catalog",
            "preview" | "publish" => "restore_version",
            "discard" => "",
            "entries" if !bond => "category_id",
            "categories" if !bond => "name",
            "import-preview" if !bond => "document strategy",
            "import-confirm" if !bond => "document strategy preview_token",
            _ => return Err(invalid("未知目录操作")),
        };
        only(b, &format!("expected_revision {extra}"))?;
        match action {
            "draft" if bond => {
                let mut entries = b["entries"].clone();
                for x in entries
                    .as_array_mut()
                    .ok_or_else(|| invalid("entries 必须是数组"))?
                {
                    if !x.is_object() {
                        return Err(invalid("条目必须是对象"));
                    }
                    if x.get("bond_id").is_none() {
                        x["bond_id"] = json!(uid("bond"))
                    }
                    if let Some(ids) = x["members"].as_array_mut() {
                        ids.sort_by(|a, b| s(a).cmp(s(b)))
                    }
                }
                validate_bonds(&entries, g)?;
                let other_game = if g == "如鸢" { "代号鸢" } else { "如鸢" };
                let other = decode(
                    self.in_tx(B, doc! {"_id":other_game}, &mut tx).await?,
                    other_game,
                    true,
                )?;
                let mut by_id = HashMap::new();
                let mut by_identity = HashMap::new();
                for (i, entry) in array(&v["identities"]).iter().enumerate() {
                    let id = entry["bond_id"].clone();
                    by_id.insert(id.clone(), i);
                    by_identity.insert(identity(entry), id);
                }
                for x in array(&entries) {
                    if array(&other["identities"])
                        .iter()
                        .any(|e| e["bond_id"] == x["bond_id"])
                        || array(&x["members"])
                            .iter()
                            .any(|id| !ops.iter().any(|o| o["operator_id"] == *id))
                    {
                        return Err(invalid("羁绊ID属于另一游戏或存在未知密探 ID"));
                    }
                    let ids = v["identities"].as_array_mut().ok_or_else(storage)?;
                    let key = identity(x);
                    let id = &x["bond_id"];
                    if by_identity.get(&key).is_some_and(|old| old != id)
                        || by_id.get(id).is_some_and(|i| identity(&ids[*i]) != key)
                    {
                        return Err(invalid("已分配 ID 不得更换成员、行动或天气"));
                    }
                    if let Some(i) = by_id.get(id) {
                        ids[*i] = x.clone()
                    } else {
                        ids.push(x.clone())
                    }
                }
                v["draft"] = entries
            }
            "draft" => {
                let mut x = b["catalog"].clone();
                if x["game"] != g {
                    return Err(invalid("草稿游戏不匹配"));
                }
                defaults(&mut x, &empty(g, false)["draft"]);
                if array(&x["entries"]).iter().any(|e| {
                    !array(&v["issued_ids"]).contains(&e["achievement_id"])
                        || !v["identities"][s(&e["achievement_id"])].is_null()
                            && !array(&v["draft"]["entries"])
                                .iter()
                                .any(|old| old["achievement_id"] == e["achievement_id"])
                }) || array(&x["categories"])
                    .iter()
                    .any(|e| !array(&v["category_ids"]).contains(&e["category_id"]))
                {
                    return Err(invalid(
                        "新成就和分类必须使用系统生成的 ID；批量新增请省略 ID",
                    ));
                }
                x["catalog_version"] = json!("");
                coverage(&mut x);
                v["draft"] = x
            }
            "entries" => {
                let id = aid(g);
                let n = array(&v["draft"]["entries"]).len();
                push(&mut v["issued_ids"], json!(id))?;
                push(
                    &mut v["draft"]["entries"],
                    json!({"achievement_id":id,"game":g,"category_id":b["category_id"],"name":"","condition":"","sort":n,"operator_ids":[]}),
                )?
            }
            "categories" => {
                let id = uid("cat");
                let n = array(&v["draft"]["categories"]).len();
                push(&mut v["category_ids"], json!(id))?;
                push(
                    &mut v["draft"]["categories"],
                    json!({"category_id":id,"name":b["name"],"sort":n,"enabled":true}),
                )?
            }
            "discard" => {
                v["draft"] = v["published"][if bond { "entries" } else { "content" }].clone()
            }
            "import-preview" | "import-confirm" => {
                let binding = json!([c.actor, g, revision, b["strategy"], b["document"]]);
                let now = std::time::Instant::now();
                if action == "import-confirm"
                    && !IMPORTS
                        .lock()
                        .map_err(|_| storage())?
                        .get(s(&b["preview_token"]))
                        .is_some_and(|(x, t)| x == &binding && *t > now)
                {
                    return Err(conflict());
                }
                let items = import(&mut v, b, &ops)?;
                if action == "import-preview" {
                    let mut cache = IMPORTS.lock().map_err(|_| storage())?;
                    cache.retain(|_, (_, t)| *t > now);
                    if cache.len() >= 100 {
                        return Err(invalid("导入预览过多，请稍后重试"));
                    }
                    let token = Uuid::new_v4().to_string();
                    cache.insert(
                        token.clone(),
                        (binding, now + std::time::Duration::from_secs(900)),
                    );
                    return Ok(
                        json!({"expected_revision":revision,"strategy":b["strategy"],"items":items,"preview_token":token}),
                    );
                }
                if items.iter().any(|x| x["outcome"] == "invalid") {
                    return Err(invalid("导入存在非法条目；未写入任何数据"));
                }
            }
            "preview" | "publish" => {
                let restore = &b["restore_version"];
                let field = if bond { "entries" } else { "content" };
                let old = &v["published"][field];
                let mut candidate = if restore.is_null() {
                    v["draft"].clone()
                } else {
                    if !bond && v["draft"] != *old {
                        return Err(conflict());
                    }
                    array(&v["history"])
                        .iter()
                        .find(|x| x[if bond { "catalog_version" } else { "version" }] == *restore)
                        .ok_or_else(|| invalid("历史版本不存在"))?[field]
                        .clone()
                };
                let mut errors = vec![];
                if bond {
                    for e in array(old) {
                        if !array(&candidate)
                            .iter()
                            .any(|x| x["bond_id"] == e["bond_id"])
                        {
                            let mut e = e.clone();
                            if e["status"] != "invalid" {
                                e["status"] = json!("retired")
                            }
                            push(&mut candidate, e)?
                        }
                    }
                    validate_bonds(&candidate, g)?;
                    for e in array(&candidate) {
                        if e["status"] == "active" && !available(&ops, array(&e["members"]), g) {
                            errors.push(format!(
                                "{}：密探未确认在{g}可用，保留草稿",
                                s(&e["bond_id"])
                            ))
                        }
                    }
                    if action == "preview" {
                        return Ok(
                            json!({"expected_revision":revision,"changes":array(&candidate).iter().filter(|e|!array(old).contains(e)).collect::<Vec<_>>(),"errors":errors}),
                        );
                    }
                } else {
                    coverage(&mut candidate);
                    if let Err(e) = validate(&candidate, &ops, true) {
                        errors.push(s(&e.1["message"]).into())
                    }
                    for e in array(&candidate["entries"]) {
                        let id = s(&e["achievement_id"]);
                        if v["identities"][id]["target"]
                            .as_i64()
                            .is_some_and(|n| n > e["target"].as_i64().unwrap_or(0))
                        {
                            errors.push(format!(
                                "{id}：已发布目标仅可增加，不可降低或清空；请保留原 ID 的口径"
                            ))
                        }
                    }
                    if action == "preview" {
                        return Ok(preview(&v, &candidate, restore, errors));
                    }
                    for e in array(&candidate["entries"]) {
                        if !array(&candidate["retired_ids"]).contains(&e["achievement_id"]) {
                            v["identities"][s(&e["achievement_id"])] = e.clone()
                        }
                    }
                }
                if !errors.is_empty() {
                    return Err(invalid(errors.join("；")));
                }
                let mut history = vec![v["published"].clone()];
                history.extend(array(&v["history"]).iter().take(4).cloned());
                v["history"] = json!(history);
                v["published"] = if bond {
                    json!({"catalog_version":format!("bonds-{}",Uuid::new_v4()),"game":g,"entries":candidate,"published_at":timestamp(),"published_by":c.actor,"achievement_targets":[]})
                } else {
                    compact(
                        json!({"version":format!("catalog-{}-{}",revision+1,Uuid::new_v4()),"content":candidate,"published_at":timestamp(),"published_by":c.actor,"restored_from":restore}),
                    )
                };
                v["draft"] = candidate
            }
            _ => return Err(invalid("未知目录操作")),
        }
        if !bond && action != "discard" {
            validate(&v["draft"], &ops, false)?
        }
        self.persist_catalog(&mut v, bond, &ops, &mut tx).await?;
        tx.commit_transaction().await.map_err(mongo)?;
        if action == "import-confirm" {
            IMPORTS
                .lock()
                .map_err(|_| storage())?
                .remove(s(&b["preview_token"]));
        }
        Ok(if bond { v } else { view(&v, &issues) })
    }
}

fn legacy_value(b: Bson) -> Result<Value> {
    Ok(match b {
        Bson::DateTime(d) => json!(
            chrono::DateTime::from_timestamp_millis(d.timestamp_millis())
                .ok_or_else(storage)?
                .format("%Y-%m-%dT%H:%M:%SZ")
                .to_string()
        ),
        Bson::Array(a) => Value::Array(a.into_iter().map(legacy_value).collect::<Result<_>>()?),
        Bson::Document(d) => {
            let mut v = json!({});
            for (k, x) in d {
                v[k] = legacy_value(x)?
            }
            v
        }
        x => serde_json::to_value(x).map_err(|_| storage())?,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_achievement_only_links_once() {
        let mut dest = empty("如鸢", false);
        dest["draft"]["categories"] = json!([{"category_id":"ry","name":"同类","enabled":false}]);
        dest["draft"]["entries"] = json!([{
            "achievement_id":"yh_ry_a","category_id":"ry","name":"同名","condition":"同条件","operator_ids":[]
        }]);
        let mut entry = json!({
            "achievement_id":"yh_a","category_id":"dh","name":"同名","condition":"同条件","operator_ids":["op"]
        });
        let category = json!({"category_id":"dh","name":"同类"});
        let mut expected = dest.clone();
        expected["synced_sources"]["yh_a"] = json!("yh_ry_a");
        for _ in 0..2 {
            assert!(link_existing_achievement(&mut dest, &entry, &category).unwrap());
            assert_eq!(dest, expected);
        }
        entry["achievement_id"] = json!("yh_b");
        assert!(!link_existing_achievement(&mut dest, &entry, &category).unwrap());
        assert_eq!(dest, expected);
    }
    #[test]
    fn catalog_keys_and_numbers() {
        let mut v = empty("如鸢", false);
        v["identities"]["yh_ry_a"] = json!({"achievement_id":"yh_ry_a","target":1,"rewards":[{"quantity":9007199254740991_i64}]});
        v["synced_sources"]["category:cat_example"] = json!("cat_test");
        let raw = encode_catalog(&v, false).unwrap();
        assert_eq!(
            raw.get_document("identities")
                .unwrap()
                .get_document("yh_ry_a")
                .unwrap()
                .get_i64("target")
                .unwrap(),
            1
        );
        assert_eq!(raw.get_str("_id").unwrap(), "如鸢");
        let stored = read(raw).unwrap();
        assert_eq!(stored["synced_sources"], v["synced_sources"]);
        assert_eq!(stored["identities"], v["identities"]);
    }
    #[test]
    fn reject_unsafe_legacy_targets() {
        let mut v = empty("代号鸢", false);
        v["draft"]["entries"] =
            json!([{"achievement_id":"yh_example","target":2.5,"aliases":["a"]}]);
        assert_eq!(inspect(&mut v).unwrap().len(), 2);
        assert!(v["draft"]["entries"][0]["target"].is_null());
    }
}
