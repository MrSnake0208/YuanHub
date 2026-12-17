use super::*;
use crate::evidence::date;
use mongodb::bson::Bson;

fn storage<E>(_: E) -> Error { Error::Storage }
fn string(d: &Document, k: &str) -> Result<String> { d.get_str(k).map(String::from).map_err(storage) }
fn optional<T>(d: &Document,k: &str, f: impl FnOnce(&Document,&str)->Result<T>) -> Result<Option<T>> {
    match d.get(k) { None|Some(Bson::Null) => Ok(None), _ => f(d,k).map(Some) }
}
fn time(d: &Document,k: &str) -> Result<Time> {
    Time::from_timestamp_millis(d.get_datetime(k).map_err(storage)?.timestamp_millis()).ok_or(Error::Storage)
}
fn strings(d: &Document,k: &str) -> Result<Vec<String>> {
    d.get_array(k).map_err(storage)?.iter().map(|s|s.as_str().map(String::from).ok_or(Error::Storage)).collect()
}
fn content(d: &Document,k: &str) -> Result<Content> {
    let c = d.get_document(k).map_err(storage)?;
    Ok(Content { title:string(c,"title")?, aliases:strings(c,"aliases")?, markdown:string(c,"markdown")?,
        category_id:optional(c,"categoryId",string)?.unwrap_or_else(||DEFAULT.into()),
        page_keys:optional(c,"pageKeys",strings)?.unwrap_or_default(),
        sort_order:optional(c,"sortOrder",|d,k|d.get_i32(k).map_err(storage))?.unwrap_or(0) })
}
fn encode(c: &Content) -> Document {
    doc!{"title":&c.title,"aliases":c.aliases.clone(),"markdown":&c.markdown,
        "categoryId":&c.category_id,"pageKeys":c.page_keys.clone(),"sortOrder":c.sort_order}
}
pub fn article(d: Document) -> Result<Article> {
    let published = optional(&d,"published",|d,k| {
        let p = d.get_document(k).map_err(storage)?;
        Ok(Publication {content:content(p,"content")?,revision:p.get_i64("revision").map_err(storage)?,
            published_at:time(p,"publishedAt")?,published_by:string(p,"publishedBy")?,
            history_version:optional(p,"historyVersion",|d,k|d.get_i64(k).map_err(storage))?})
    })?;
    Ok(Article { id:string(&d,"_id")?,working:content(&d,"working")?,published,
        last_revision:optional(&d,"lastRevision",|d,k|d.get_i64(k).map_err(storage))?.unwrap_or(0),
        withdrawn:optional(&d,"withdrawn",|d,k|d.get_bool(k).map_err(storage))?,
        deleted_by:optional(&d,"deletedBy",string)?,deleted_at:optional(&d,"deletedAt",time)?,
        updated_by:optional(&d,"updatedBy",string)?,updated_at:optional(&d,"updatedAt",time)?,
        version:d.get_i64("version").map_err(storage)? })
}
pub fn row(a: &Article) -> Document {
    let mut d = doc!{"_id":&a.id,"working":encode(&a.working),"lastRevision":a.last_revision,"version":a.version,
        "_class":"com.lhs.share.hub.repository.entity.HelpArticle"};
    if let Some(p) = &a.published {
        let mut published = doc!{"content":encode(&p.content),"revision":p.revision,
            "publishedAt":date(p.published_at),"publishedBy":&p.published_by};
        if let Some(v) = p.history_version { published.insert("historyVersion",v); }
        d.insert("published",published);
    }
    if let Some(v) = a.withdrawn { d.insert("withdrawn",v); }
    if let Some(v) = &a.deleted_by { d.insert("deletedBy",v); }
    if let Some(v) = a.deleted_at { d.insert("deletedAt",date(v)); }
    if let Some(v) = &a.updated_by { d.insert("updatedBy",v); }
    if let Some(v) = a.updated_at { d.insert("updatedAt",date(v)); }
    d
}
pub fn snapshot(a: &Article, action: &str) -> Document {
    let mut d = doc!{"_id":format!("{}:{}",a.id,a.version),"articleId":&a.id,"version":a.version,
        "action":action,"content":encode(&a.working),"_class":"com.lhs.share.hub.repository.entity.HelpArticleRevision"};
    if let Some(v) = &a.updated_by { d.insert("actor",v); }
    if let Some(v) = a.updated_at { d.insert("createdAt",date(v)); }
    d
}
pub fn revision(d: Document) -> Result<Revision> {
    Ok(Revision {id:string(&d,"_id")?,article_id:string(&d,"articleId")?,version:d.get_i64("version").map_err(storage)?,
        action:string(&d,"action")?,actor:optional(&d,"actor",string)?,created_at:optional(&d,"createdAt",time)?,
        content:content(&d,"content")?})
}
#[derive(Default)]
pub struct Catalog { pub entries: Vec<Category>, pub version: Option<i64> }
impl Catalog {
    pub fn decode(d: Option<Document>) -> Result<Self> {
        let Some(d) = d else { return Ok(Self::default()); };
        let mut entries = vec![];
        if d.contains_key("entries") {
            for e in d.get_array("entries").map_err(storage)? {
                let c = e.as_document().ok_or(Error::Storage)?;
                entries.push(Category {id:string(c,"_id").or_else(|_|string(c,"id"))?,name:string(c,"name")?});
            }
        }
        Ok(Self {entries,version:Some(d.get_i64("version").map_err(storage)?)})
    }
    pub fn encode(&self) -> Document {
        let entries = self.entries.iter().map(|c|doc!{"_id":&c.id,"name":&c.name}).collect::<Vec<_>>();
        doc!{"_id":"categories","entries":entries,"version":self.version.map_or(0,|v|v+1),
            "_class":"com.lhs.share.hub.repository.entity.HelpCategoryCatalog"}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_snapshot_and_versions() {
        let a = article(doc!{"_id":"abc","working":{"title":"t","aliases":[],"markdown":"body"},"version":0_i64}).unwrap();
        assert_eq!(a.working.category_id,DEFAULT);
        let stored = row(&a);
        assert!(!stored.contains_key("published"));
        assert_eq!(stored.get_i64("version").unwrap(),0);
        let rev = revision(snapshot(&a,"BASELINE")).unwrap();
        assert_eq!(rev.id,"abc:0");
        assert_eq!(rev.actor,None);
        assert_eq!(rev.content,a.working);
    }
}
