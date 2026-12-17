use super::{Result,Revision,invalid};
use serde_json::Value;

pub trait Media: Send + Sync {
    fn resolve(&self, actor: &str, id: &str, retained: bool, field: &str) -> Result<String>;
    fn publish(&self, revision: &Revision) -> Result<()>;
}

pub(super) fn has_image(node: &Value) -> bool {
    node["type"] == "image" || node["content"].as_array().is_some_and(|a|a.iter().any(has_image))
}

struct Check<'a> {
    actor: &'a str,
    retained: &'a [String],
    media: &'a dyn Media,
    ids: Vec<String>,
    nodes: usize,
    content: bool,
}

pub(super) fn validate(body: &mut Value, actor: &str, retained: &[String], media: &dyn Media) -> Result<Vec<String>> {
    if serde_json::to_vec(body).map_err(|_|super::Error::Storage)?.len() > 200*1024 {
        return Err(invalid("body","正文不能超过 200 KiB"));
    }
    let mut check = Check { actor,retained,media,ids:vec![],nodes:0,content:false };
    check.visit(body,"body")?;
    if body["type"] != "doc" { return Err(invalid("body.type","根节点必须是 doc")); }
    if !check.content { return Err(invalid("body","正文不能为空")); }
    Ok(check.ids)
}

fn fields(v: &Value, allowed: &[&str], path: &str, message: &str) -> Result<()> {
    let object = v.as_object().ok_or_else(||invalid(path,message))?;
    if let Some(k) = object.keys().find(|k|!allowed.contains(&k.as_str())) {
        return Err(invalid(&format!("{path}.{k}"),"不支持的字段"));
    }
    Ok(())
}

fn marks(v: &Value, path: &str) -> Result<()> {
    for (i,m) in v.as_array().ok_or_else(||invalid(path,"marks 必须是数组"))?.iter().enumerate() {
        let p = format!("{path}[{i}]");
        if !m.is_object() { return Err(invalid(&p,"格式标记必须是对象")); }
        let t = m["type"].as_str().ok_or_else(||invalid(&format!("{p}.type"),"缺少格式类型"))?;
        match t {
            "bold"|"italic" => fields(m,&["type"],&p,"")?,
            "link" => {
                fields(m,&["type","attrs"],&p,"")?;
                let a = &m["attrs"];
                let p = format!("{p}.attrs");
                fields(a,&["href","target","rel","class"],&p,"链接缺少属性")?;
                let href = a["href"].as_str().ok_or_else(||invalid(&format!("{p}.href"),"链接地址不能为空"))?.trim();
                let http = !href.chars().any(|c|c.is_whitespace() || c.is_control() || c=='\\')
                    && url::Url::parse(href).is_ok_and(|u|matches!(u.scheme(),"http"|"https"));
                if href.encode_utf16().count()>2048 || href.starts_with("//") || (!href.starts_with('/') && !http) {
                    return Err(invalid(&format!("{p}.href"),"链接只支持站内路径或 http/https 地址"));
                }
                if !a["target"].is_null() && !matches!(a["target"].as_str(),Some("_blank"|"_self")) {
                    return Err(invalid(&format!("{p}.target"),"链接打开方式无效"));
                }
                if !a["class"].is_null() { return Err(invalid(&format!("{p}.class"),"链接不支持自定义样式")); }
                if !a["rel"].is_null() && !a["rel"].is_string() { return Err(invalid(&format!("{p}.rel"),"链接属性必须是文本")); }
            }
            _ => return Err(invalid(&format!("{p}.type"),&format!("不支持的格式: {t}"))),
        }
    }
    Ok(())
}

fn block(v: &Value) -> bool {
    matches!(v["type"].as_str(),Some("paragraph"|"heading"|"bulletList"|"orderedList"|"blockquote"|"image"))
}

impl Check<'_> {
    fn visit(&mut self, v: &mut Value, path: &str) -> Result<()> {
        if !v.is_object() { return Err(invalid(path,"节点必须是对象")); }
        self.nodes += 1;
        if self.nodes > 1000 { return Err(invalid("body","正文节点不能超过 1000 个")); }
        let t = v["type"].as_str().ok_or_else(||invalid(&format!("{path}.type"),"缺少节点类型"))?.to_owned();
        let allowed: &[&str] = match t.as_str() {
            "text" => &["type","text","marks"],
            "heading"|"orderedList"|"image" => &["type","attrs","content"],
            "doc"|"paragraph"|"hardBreak"|"bulletList"|"listItem"|"blockquote" => &["type","content"],
            _ => return Err(invalid(&format!("{path}.type"),&format!("不支持的节点类型: {t}"))),
        };
        fields(v,allowed,path,"")?;
        let p = format!("{path}.attrs");
        let a = &v["attrs"];
        match t.as_str() {
            "doc" if path != "body" => return Err(invalid(path,"doc 只能作为根节点")),
            "text" => {
                let text = v["text"].as_str().ok_or_else(||invalid(&format!("{path}.text"),"文本节点缺少内容"))?;
                self.content |= !text.trim().is_empty();
                if let Some(m) = v.get("marks") { marks(m,&format!("{path}.marks"))?; }
            }
            "heading" => {
                fields(a,&["level"],&p,"标题缺少属性")?;
                if !matches!(a["level"].as_i64(),Some(2|3)) { return Err(invalid(&format!("{p}.level"),"只支持二级和三级标题")); }
            }
            "orderedList" => {
                fields(a,&["start","type"],&p,"有序列表缺少属性")?;
                if a["start"].as_i64().unwrap_or(0)<1 { return Err(invalid(&format!("{p}.start"),"有序列表起始序号必须是正整数")); }
                if !a["type"].is_null() && !matches!(a["type"].as_str(),Some("1"|"a"|"A"|"i"|"I")) {
                    return Err(invalid(&format!("{p}.type"),"有序列表编号类型无效"));
                }
            }
            "image" => {
                fields(a,&["src","alt","title","media_id"],&p,"图片缺少属性")?;
                if !a["src"].is_string() { return Err(invalid(&format!("{p}.src"),"图片缺少地址")); }
                let field = format!("{p}.media_id");
                let id = a["media_id"].as_str().ok_or_else(||invalid(&field,"图片缺少媒体 ID"))?.to_owned();
                if !a["alt"].is_null() && !a["alt"].is_string() { return Err(invalid(&format!("{p}.alt"),"图片说明必须是文本")); }
                if a["alt"].as_str().is_some_and(|s|s.encode_utf16().count()>200) { return Err(invalid(&format!("{p}.alt"),"图片说明不能超过 200 个字符")); }
                if !a["title"].is_null() { return Err(invalid(&format!("{p}.title"),"图片不支持 title 属性")); }
                v["attrs"]["src"] = self.media.resolve(self.actor,&id,self.retained.contains(&id),&field)?.into();
                if !self.ids.contains(&id) { self.ids.push(id); }
                self.content = true;
            }
            _ => {}
        }
        let p = format!("{path}.content");
        if t=="doc" && !v["content"].is_array() { return Err(invalid(&p,"正文缺少内容")); }
        let children = match v.get_mut("content") {
            Some(c) => c.as_array_mut().ok_or_else(||invalid(&p,"content 必须是数组"))?.as_mut_slice(),
            None => &mut [],
        };
        let valid = match t.as_str() {
            "doc"|"blockquote" => children.iter().all(block),
            "paragraph"|"heading" => children.iter().all(|c|matches!(c["type"].as_str(),Some("text"|"hardBreak"))),
            "bulletList"|"orderedList" => !children.is_empty() && children.iter().all(|c|c["type"]=="listItem"),
            "listItem" => children.first().is_some_and(|c|c["type"]=="paragraph") && children[1..].iter().all(block),
            _ => children.is_empty(),
        };
        if !valid { return Err(invalid(&p,"节点包含不支持的子节点")); }
        for (i,c) in children.iter_mut().enumerate() { self.visit(c,&format!("{p}[{i}]"))?; }
        Ok(())
    }
}
