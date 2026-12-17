use chrono::{DateTime, Utc};
use pulldown_cmark::{Event, Options, Parser, Tag};
use serde::{Serialize, Deserialize};
use std::collections::BTreeMap;

pub type Time = DateTime<Utc>;
pub type Result<T> = std::result::Result<T, Error>;
#[derive(Debug)]
pub enum Error {
    Storage,
    Permission(i32, String),
    Api(u16, &'static str, String, Option<Vec<usize>>),
}
pub fn api(status: u16, code: &'static str, message: &str) -> Error {
    Error::Api(status,code,message.into(),None)
}
pub fn invalid(message: &str) -> Error { api(422,"schema_validation_failed",message) }
pub fn missing() -> Error { api(404,"help_article_not_found","帮助文章不存在或已下线") }
pub fn conflict() -> Error { api(409,"version_conflict","帮助内容已被其他人修改，请重新加载") }

pub const DEFAULT: &str = "uncategorized";
pub const PAGES: [(&str,&str);5] = [
    ("star","星石识别"), ("battle-images","配队与操作图"), ("inventory","库存"),
    ("operator","密探名册"), ("recruitment","招募档案"),
];
pub fn page(key: &str) -> bool { PAGES.iter().any(|p|p.0==key) }
pub fn search(q: &str) -> Result<String> {
    let term = q.trim();
    if term.is_empty() || q.encode_utf16().count()>120 || term.chars().any(char::is_control) {
        return Err(invalid("关键词须为 1 至 120 个字符"));
    }
    Ok(format!("\\Q{}\\E",term.replace("\\E","\\E\\\\E\\Q")))
}

fn absolute(value: &str) -> bool {
    let Some((scheme,tail)) = value.split_once("://") else { return false };
    let authority = tail.split(['/', '?', '#']).next().unwrap_or_default();
    matches!(scheme.to_ascii_lowercase().as_str(),"http"|"https") && !authority.is_empty()
        && authority.is_ascii() && !authority.contains(['@','_'])
        && !value.chars().any(|c|c.is_whitespace() || c.is_control() || c=='\\')
        && url::Url::parse(value).is_ok_and(|u|u.host().is_some())
}

pub fn validate_markdown(raw: &str) -> Result<()> {
    if raw.trim().is_empty() { return Err(invalid("发布前请填写 Markdown 正文")); }
    let normalized = raw.replace("\r\n","\n").replace('\r',"\n");
    let breaks: Vec<_> = normalized.match_indices('\n').map(|(i,_)|i).collect();
    let mut issues: BTreeMap<usize,Vec<&str>> = BTreeMap::new();
    for (event,span) in Parser::new_ext(&normalized,Options::ENABLE_TABLES).into_offset_iter() {
        let reason = match event {
            Event::Start(Tag::CodeBlock(_)) => "代码块",
            Event::Start(Tag::HtmlBlock) | Event::InlineHtml(_) => "原始 HTML",
            Event::Start(Tag::Image{dest_url,..}) if !absolute(&dest_url) => "图片须使用完整公开网址",
            _ => continue,
        };
        let line = breaks.partition_point(|i|*i<span.start)+1;
        let reasons = issues.entry(line).or_default();
        if !reasons.contains(&reason) { reasons.push(reason); }
    }
    if issues.is_empty() { return Ok(()); }
    let summary = issues.iter().take(12).map(|(line,kinds)|format!("第 {line} 行（{}）",kinds.join("、")))
        .collect::<Vec<_>>().join("、");
    let mut message = format!("发布前请修正 {summary}");
    if issues.len()>12 { message.push_str(&format!("，共 {} 行",issues.len())); }
    Err(Error::Api(422,"help_markdown_unsupported",message,Some(issues.into_keys().collect())))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Category { pub id: String, pub name: String }
pub fn uncategorized() -> Category { Category { id:DEFAULT.into(),name:"未分类".into() } }
pub fn category_index(entries: &[Category], id: &str) -> Result<usize> {
    if id==DEFAULT { return Err(invalid("未分类为固定分类")); }
    entries.iter().position(|c|c.id==id).ok_or_else(||api(404,"help_category_not_found","分类不存在，请重新加载"))
}
pub fn category_name(entries: &[Category], raw: &str, exclude: Option<&str>) -> Result<String> {
    let name = raw.trim();
    if name.is_empty() || name.encode_utf16().count()>24 { return Err(invalid("分类名称须为 1 至 24 个字符")); }
    if name=="未分类" || entries.iter().any(|c|Some(c.id.as_str())!=exclude && c.name.to_lowercase()==name.to_lowercase()) {
        return Err(api(409,"help_category_name_conflict","分类名称已被使用"));
    }
    Ok(name.into())
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Content {
    pub title: String, pub aliases: Vec<String>, pub markdown: String,
    pub category_id: String, pub page_keys: Vec<String>, pub sort_order: i32,
}
pub struct Draft {
    pub title: String, pub aliases: Vec<Option<String>>, pub markdown: String,
    pub category_id: Option<String>, pub page_keys: Option<Vec<String>>, pub sort_order: Option<i32>,
}
impl Draft {
    pub fn normalize(self, old: Option<&Content>) -> Result<Content> {
        let valid = |s: &str|!s.trim().is_empty() && s.encode_utf16().count()<=120;
        if !valid(&self.title) { return Err(invalid("问题标题须为 1 至 120 个字符")); }
        if self.aliases.len()>10 { return Err(invalid("常用问法最多填写 10 条")); }
        let aliases = self.aliases.into_iter().map(|s|s.filter(|s|valid(s)).map(|s|s.trim().into())
            .ok_or_else(||invalid("每条常用问法须为 1 至 120 个字符"))).collect::<Result<_>>()?;
        if self.markdown.encode_utf16().count()>50000 { return Err(invalid("Markdown 正文最多 50000 个字符")); }
        let mut keys = self.page_keys.or_else(||old.map(|c|c.page_keys.clone())).unwrap_or_default();
        if keys.len()>PAGES.len() || keys.iter().any(|k|!page(k)) { return Err(invalid("包含未知的关联页面")); }
        keys.sort();
        keys.dedup();
        Ok(Content { title:self.title.trim().into(), aliases, markdown:self.markdown,
            category_id:self.category_id.or_else(||old.map(|c|c.category_id.clone())).unwrap_or_else(||DEFAULT.into()),
            page_keys:keys, sort_order:self.sort_order.or_else(||old.map(|c|c.sort_order)).unwrap_or(0) })
    }
}
#[derive(Clone, Debug)]
pub struct Publication {
    pub content: Content, pub revision: i64, pub published_at: Time, pub published_by: String,
    pub history_version: Option<i64>,
}
#[derive(Clone, Debug)]
pub struct Article {
    pub id: String, pub working: Content, pub published: Option<Publication>, pub last_revision: i64,
    pub withdrawn: Option<bool>, pub deleted_by: Option<String>, pub deleted_at: Option<Time>,
    pub updated_by: Option<String>, pub updated_at: Option<Time>, pub version: i64,
}
#[derive(Serialize)]
pub struct Revision {
    pub id: String, pub article_id: String, pub version: i64, pub action: String, pub actor: Option<String>,
    pub created_at: Option<Time>, pub content: Content,
}
pub enum Change { Save(Draft), Publish, Withdraw, Delete, Restore, History(i64) }

impl Article {
    pub fn new(id: String, draft: Draft, actor: &str, now: Time) -> Result<Self> {
        if !(2..=48).contains(&id.len()) || id.starts_with('-') || id.ends_with('-')
            || !id.bytes().all(|b|b.is_ascii_lowercase() || b.is_ascii_digit() || b==b'-') {
            return Err(invalid("文章 ID 须为 2 至 48 个小写英文字母、数字或连字符，首尾须为字母或数字"));
        }
        Ok(Self { id, working:draft.normalize(None)?, published:None, last_revision:0, withdrawn:None,
            deleted_by:None, deleted_at:None, updated_by:Some(actor.into()), updated_at:Some(now), version:0 })
    }
    pub fn status(&self) -> &'static str {
        if self.deleted_at.is_some() { return "DELETED"; }
        match &self.published {
            Some(p) if p.content==self.working => "PUBLISHED",
            Some(_) => "UNPUBLISHED_CHANGES",
            None if self.withdrawn.unwrap_or(self.last_revision>0) => "WITHDRAWN",
            None => "DRAFT",
        }
    }
    pub fn check(&self, version: i64, change: &Change) -> Result<()> {
        if version!=self.version { return Err(conflict()); }
        if self.deleted_at.is_some()!=matches!(change,Change::Restore) {
            return Err(api(409,"help_article_deleted_state","文章删除状态已变化，请重新加载"));
        }
        Ok(())
    }
    pub fn edit(&mut self, actor: &str, now: Time, change: Change, history: Option<Content>) -> Result<&'static str> {
        let action = match change {
            Change::Save(d) => { self.working = d.normalize(Some(&self.working))?; "SAVED" }
            Change::Publish => {
                validate_markdown(&self.working.markdown)?;
                self.last_revision += 1;
                self.published = Some(Publication { content:self.working.clone(), revision:self.last_revision,
                    published_at:now, published_by:actor.into(), history_version:Some(self.version+1) });
                self.withdrawn = Some(false);
                "PUBLISHED"
            }
            Change::Withdraw => {
                if self.published.take().is_none() { return Err(api(409,"help_article_not_published","当前文章没有可撤下的公开版本")); }
                self.withdrawn = Some(true);
                "WITHDRAWN"
            }
            Change::Delete => {
                self.deleted_by = Some(actor.into());
                self.deleted_at = Some(now);
                self.published = None;
                "DELETED"
            }
            Change::Restore => {
                self.deleted_by = None;
                self.deleted_at = None;
                self.published = None;
                self.withdrawn = Some(false);
                "RESTORED"
            }
            Change::History(_) => { self.working = history.ok_or(Error::Storage)?; "HISTORY_RESTORED" }
        };
        self.touch(actor,now);
        Ok(action)
    }
    pub fn touch(&mut self, actor: &str, now: Time) {
        self.version += 1;
        self.updated_by = Some(actor.into());
        self.updated_at = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn markdown_reports_ordered_lines_and_checks_destinations() {
        let e = validate_markdown("# 标题\n\n|甲|乙|\n|---|---|\n\n```js\ncode\n```\n\n文字 <b>原始</b>\n![x](/media/x)").unwrap_err();
        assert!(matches!(e,Error::Api(422,"help_markdown_unsupported",_,Some(v)) if v==[6,10,11]));
        assert!(validate_markdown("![x](https://example.com/media/x)").is_ok());
        assert!(validate_markdown("![x](https://@example.com/media/x)").is_err());
    }
    #[test]
    fn history_does_not_replace_publication() {
        let draft = Draft {title:" t ".into(),aliases:vec![],markdown:"text".into(),category_id:None,
            page_keys:Some(vec!["star".into(),"star".into()]),sort_order:None};
        let mut a = Article::new("aa".into(),draft,"a",Time::UNIX_EPOCH).unwrap();
        a.edit("a",Time::UNIX_EPOCH,Change::Publish,None).unwrap();
        let mut old = a.working.clone();
        old.title = "old".into();
        a.edit("b",Time::UNIX_EPOCH,Change::History(0),Some(old)).unwrap();
        assert_eq!(a.status(),"UNPUBLISHED_CHANGES");
        assert_eq!(a.published.unwrap().content.title,"t");
        assert_eq!(a.working.page_keys,["star"]);
        assert_eq!(search("a.*").unwrap(),"\\Qa.*\\E");
    }
}
