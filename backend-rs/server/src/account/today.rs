use super::*;
use std::collections::HashMap;

fn levels(rows: HashMap<String, Bson>, game: &str) -> Option<usize> {
    let mut merged = HashMap::new();
    for key in ["*", "universal", game] {
        let Some(values) = rows.get(key) else { continue; };
        for item in values.as_array()? {
            let entry = item.as_document()?;
            merged.insert(entry.get_str("id").ok()?, entry.get("level"));
        }
    }
    let mut count = 0;
    for value in merged.values() {
        let level = match value.as_ref()? {
            Bson::Int32(n) => i64::from(*n),
            Bson::Int64(n) => *n,
            _ => return None,
        };
        if level < 0 { return None; }
        if level > 0 { count += 1; }
    }
    Some(count)
}

#[async_trait]
impl Today for Hub {
    async fn summary(&self, account: &Account) -> Result<Summary> {
        let mut query = owner(account);
        query.insert("$expr", doc!{"$and":[{"$eq":[{"$type":"$userId"},"string"]},
            {"$eq":[{"$type":"$accountId"},"string"]}]});
        let mut filter = query.clone();
        filter.insert("game", doc!{"$in":["*","universal",&account.game]});
        let mut cursor = self.rows("operator_current").aggregate([
            doc!{"$match":filter}, doc!{"$sort":{"updatedAt":-1}},
            doc!{"$project":{"_id":0,"game":1,"levels":{"$switch":{"branches":[
                {"case":{"$eq":[{"$type":"$entries"},"missing"]},"then":[]},
                {"case":{"$eq":[{"$type":"$entries"},"object"]},"then":{"$map":{
                    "input":{"$objectToArray":"$entries"},"as":"entry","in":{"id":"$$entry.k","level":"$$entry.v.starLevel"}
                }}}
            ],"default":null}}}},
        ]).await.map_err(storage)?;
        let mut rows = HashMap::new();
        while cursor.advance().await.map_err(storage)? {
            let mut row = cursor.deserialize_current().map_err(storage)?;
            let game = row.get_str("game").map_err(storage)?.to_owned();
            rows.entry(game).or_insert_with(|| row.remove("levels").unwrap_or(Bson::Null));
        }
        let mut cursor = self.rows("star_state_current").aggregate([
            doc!{"$match":query},
            doc!{"$project":{"_id":0,"ids":{"$cond":[{"$isArray":"$inventory"},
                {"$map":{"input":"$inventory","as":"star","in":"$$star.instanceId"}},null]}}},
        ]).await.map_err(storage)?;
        let star_count = if cursor.advance().await.map_err(storage)? {
            let row = cursor.deserialize_current().map_err(storage)?;
            row.get_array("ids").ok().filter(|ids| ids.iter().all(|s| s.as_str().is_some_and(|id| !id.is_empty()))).map(Vec::len)
        } else { Some(0) };
        Ok(Summary { account_id: account.account.clone(), operator_count: levels(rows, &account.game), star_count })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_overrides_and_invalid_levels() {
        let mut rows = HashMap::new();
        rows.insert("*".into(), Bson::Array(vec![doc!{"id":"a","level":1}.into()]));
        rows.insert("universal".into(), Bson::Array(vec![doc!{"id":"a","level":0_i64}.into()]));
        assert_eq!(levels(rows.clone(), DEFAULT_GAME), Some(0));
        rows.insert(DEFAULT_GAME.into(), Bson::Array(vec![doc!{"id":"a","level":-1}.into()]));
        assert_eq!(levels(rows, DEFAULT_GAME), None);
    }
}
