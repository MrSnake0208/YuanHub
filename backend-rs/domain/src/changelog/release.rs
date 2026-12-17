use super::*;
use regex::Regex;
use serde::Deserialize;
use serde_json::json;
use std::sync::LazyLock;

#[derive(Deserialize)]
#[serde(deny_unknown_fields,rename_all="camelCase")]
pub struct Release {
    #[serde(alias="version_label")]
    version_label: Option<String>,
    title: Option<String>,
    #[serde(alias="release_date")]
    release_date: Option<String>,
    sections: Option<Vec<Section>>,
    notify: Option<bool>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Section { label: Option<String>, items: Option<Vec<Item>> }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Item { module: Option<String>, text: Option<String> }

fn bounded(raw: Option<String>, field: &str, max: usize) -> Result<String> {
    let raw = raw.unwrap_or_default();
    let s = raw.trim();
    if s.encode_utf16().count() > max { return Err(invalid(field,&format!("{field} 长度不能超过 {max}"))); }
    Ok(s.into())
}

impl Release {
    pub fn draft(self, now: Time, media: &dyn Media) -> Result<Entry> {
        static VERSION: LazyLock<Regex> = LazyLock::new(||Regex::new(
            r"^(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)(?:-[0-9A-Za-z]+(?:\.[0-9A-Za-z]+)*)?$").unwrap());
        let raw = bounded(self.version_label,"version_label",40)?;
        let bare = raw.strip_prefix('v').unwrap_or(&raw);
        if !VERSION.is_match(bare) {
            return Err(invalid("version_label","版本号须为 X.Y.Z，可包含预发布后缀（例如 -beta.1）"));
        }
        let label = bounded(Some(format!("v{bare}")),"version_label",40)?;
        let title = normalize(&self.title.unwrap_or_else(||format!("YuanHub {label}")),"title",120)?;
        date(self.release_date.as_deref(),now)?;
        let sections = self.sections.unwrap_or_default();
        if sections.len()>12 { return Err(invalid("sections","分类不能超过 12 个")); }
        let mut groups = vec![];
        let mut count = 0;
        for s in sections {
            let heading = bounded(s.label,"sections.label",60)?;
            let items = s.items.unwrap_or_default();
            if items.is_empty() { continue; }
            if heading.is_empty() { return Err(invalid("sections.label","分类标题不能为空")); }
            count += items.len();
            groups.push((heading,items));
        }
        if count==0 { return Err(invalid("sections","至少需要一条更新条目")); }
        if count>100 { return Err(invalid("sections","条目不能超过 100 条")); }
        let mut content = vec![];
        for (heading,items) in groups {
            content.push(json!({"type":"heading","attrs":{"level":3},"content":[{"type":"text","text":heading}]}));
            let mut list = vec![];
            for item in items {
                let text = bounded(item.text,"sections.items.text",500)?;
                if text.is_empty() { return Err(invalid("sections.items.text","条目描述不能为空")); }
                let module = item.module.as_deref().unwrap_or("").trim();
                if module.encode_utf16().count()>40 { return Err(invalid("sections.items.module","模块名不能超过 40 个字符")); }
                let inline = if module.is_empty() { json!([{"type":"text","text":text}]) } else {
                    json!([{"type":"text","text":module,"marks":[{"type":"bold"}]},{"type":"text","text":format!(" {text}")}])
                };
                list.push(json!({"type":"listItem","content":[{"type":"paragraph","content":inline}]}));
            }
            content.push(json!({"type":"bulletList","content":list}));
        }
        Entry::create(format!("chg_release_{label}"),"system:release",now,Draft {
            title,label,body:json!({"type":"doc","content":content}),date:self.release_date,notify:self.notify.or(Some(false)),
        },media)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Deny;
    impl Media for Deny {
        fn resolve(&self,_:&str,_:&str,_:bool,_:&str) -> Result<String> { Err(Error::Storage) }
        fn publish(&self,_:&Revision) -> Result<()> { Err(Error::Storage) }
    }
    #[test]
    fn strict_body_and_review_cycle() {
        for raw in [r#"{"sections":[null]}"#,r#"{"notify":"true"}"#,r#"{"title":"x","title":"y"}"#,
            r#"{"sections":[{"items":[{"users":[]}]}]}"#,"{} {}"] {
            assert!(serde_json::from_str::<Release>(raw).is_err());
        }
        let request: Release = serde_json::from_value(json!({"version_label":"1.0.0-beta.2",
            "sections":[{"label":"更新","items":[{"text":"说明","module":"导航"}]}]})).unwrap();
        let now = "2026-01-31T16:00:00Z".parse().unwrap();
        let mut entry = request.draft(now,&Deny).unwrap();
        assert_eq!(entry.id,"chg_release_v1.0.0-beta.2");
        assert_eq!(entry.draft_day().to_string(),"2026-02-01");
        assert!(!entry.working.as_ref().unwrap().revision.notify);
        entry.change("editor",false,0,Action::Submit,now,&Deny).unwrap();
        assert!(entry.change("system:release",false,1,Action::Approve,now,&Deny).is_err());
        assert!(entry.change("r",false,0,Action::Approve,now,&Deny).is_err());
        entry.change("r",false,1,Action::Reject("重写".into()),now,&Deny).unwrap();
        entry.change("editor",false,2,Action::Submit,now,&Deny).unwrap();
        assert_eq!(entry.change("r",false,3,Action::Approve,now,&Deny).unwrap(),Some("CHANGELOG_PUBLISHED"));
        assert!(entry.working.is_none());
        entry.change("r",false,4,Action::Withdraw,now,&Deny).unwrap();
        assert!(entry.change("r",false,5,Action::Withdraw,now,&Deny).is_err());
    }
}
