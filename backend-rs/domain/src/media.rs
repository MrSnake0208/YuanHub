use crate::changelog::{self,Media,invalid};
use chrono::{DateTime,Utc};
use std::collections::HashMap;

pub type Time = DateTime<Utc>;
pub type Result<T> = std::result::Result<T, Error>;
#[derive(Debug)]
pub enum Error {
    Status(i32,String), Storage, Disabled, Help(crate::help::Error),
}
pub fn status(code: i32,message: &str) -> Error { Error::Status(code,message.into()) }
pub fn missing() -> Error { status(404,"附件不存在") }
pub fn unavailable() -> Error { status(503,"COS 私有图片存储未启用") }

#[derive(Clone,Debug)]
pub struct Asset {
    pub id: String, pub owner: String, pub name: String, pub mime: String, pub size: i64,
    pub path: String, pub created: Time, pub deleted: Option<Time>, pub kind: Option<String>,
    pub private: bool, pub diagnostic: Option<String>, pub diagnostic_expires: Option<Time>,
    pub backend: Option<String>, pub status: String, pub contribution_key: Option<String>,
    pub contribution_kind: Option<String>, pub contribution_expires: Option<Time>,
    pub feedback: bool, pub ticket: Option<String>,
}
pub fn image(mime: &str) -> bool { matches!(mime,"image/jpeg"|"image/png"|"image/webp") }
pub fn generated(id: &str) -> bool {
    id.strip_prefix("med_").is_some_and(|v|v.len()==16 && v.bytes().all(|b|b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
}
impl Asset {
    pub fn kind(&self) -> &str {
        self.kind.as_deref().unwrap_or(if self.mime.starts_with("image/") {"IMAGE"} else {"FILE"})
    }
    pub fn feedback_path(&self) -> bool {
        self.feedback && self.feedback_storage_key()
    }
    fn feedback_storage_key(&self) -> bool {
        self.private && self.backend.is_none() && self.diagnostic.is_none()
            && self.contribution_key.is_none() && generated(&self.id)
            && self.path.rsplit_once('.').is_some_and(|(id,ext)|id==self.id &&
                matches!(ext,"jpg"|"png"|"webp"|"txt"|"log"|"json"|"pdf"|"zip"))
    }
    pub fn feedback_readable(&self,author: &str,ticket: &str) -> bool {
        self.deleted.is_none() && self.status=="ready" && self.owner==author
            && self.feedback_storage_key() && self.diagnostic_expires.is_none()
            && self.contribution_kind.is_none() && self.contribution_expires.is_none()
            && match self.ticket.as_deref() {
                Some(bound) => bound==ticket,
                None => !self.feedback, // Legacy attachments predate explicit upload binding.
            }
    }
    pub fn diagnostic_path(&self) -> bool {
        if !self.private || self.diagnostic.is_none() || self.feedback || self.ticket.is_some()
            || self.contribution_key.is_some() || !generated(&self.id) { return false; }
        let id = &self.id;
        match (self.backend.as_deref(),self.mime.as_str()) {
            (Some("cos"),"image/jpeg") => self.path==format!("diagnostics/images/{id}.jpg") && self.kind()=="IMAGE",
            (Some("cos"),"application/gzip") => self.path==format!("diagnostics/logs/{id}.log.gz") && self.kind()=="FILE",
            (None,"application/json") => self.path==format!("diagnostic-{id}.json"),
            (None,"image/jpeg") => self.path==format!("diagnostic-{id}.jpg") && self.kind()=="IMAGE",
            _ => false,
        }
    }
    pub fn public_image(&self) -> bool {
        !self.private && self.backend.is_none() && self.deleted.is_none() && self.status=="ready"
            && self.diagnostic.is_none() && !self.feedback && self.ticket.is_none() && self.contribution_key.is_none()
            && self.kind()=="IMAGE" && image(&self.mime)
            && self.path.strip_prefix("/media/").is_some_and(|s|!s.is_empty() && !s.contains(['/','\\','?','#','%']) && !s.starts_with('.'))
    }
    pub fn url(&self,base: &str) -> Option<String> {
        self.public_image().then(||format!("{}{}",base.trim_end_matches('/'),self.path))
    }
}

#[derive(Default)]
pub struct Images(pub HashMap<String,Asset>);
impl Media for Images {
    fn resolve(&self,actor: &str,id: &str,retained: bool,field: &str) -> changelog::Result<String> {
        let asset = self.0.get(id).ok_or_else(||invalid(field,"图片不存在"))?;
        if !asset.public_image() { return Err(invalid(field,"图片不可用")); }
        if !retained && asset.owner!=actor { return Err(invalid(field,"不能引用其他用户的图片")); }
        Ok(asset.path.clone())
    }
}

pub fn signature(bytes: &[u8], mime: &str) -> bool {
    let h = &bytes[..bytes.len().min(8192)];
    match mime {
        "image/jpeg" => h.starts_with(b"\xff\xd8\xff"),
        "image/png" => h.starts_with(b"\x89PNG\r\n\x1a\n"),
        "image/webp" => h.starts_with(b"RIFF") && h.get(8..12)==Some(b"WEBP"),
        "application/pdf" => h.starts_with(b"%PDF-"),
        "application/zip" => [b"PK\x03\x04",b"PK\x05\x06",b"PK\x07\x08"].iter().any(|p|h.starts_with(*p)),
        "text/plain"|"application/json" => !h.contains(&0),
        _ => false,
    }
}
pub struct Upload<'a> { pub name: &'a str, pub mime: &'a str, pub bytes: &'a [u8] }
impl Upload<'_> {
    pub fn validate(&self, max: usize, help: bool) -> Result<(&'static str,&'static str)> {
        if self.bytes.is_empty() { return Err(status(400,"上传文件为空")); }
        let ext = self.name.rsplit_once('.').map_or("",|(_,s)|s).to_ascii_lowercase();
        let declared = self.mime.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
        let (mime,ext) = match (ext.as_str(),declared.as_str()) {
            ("jpg"|"jpeg","image/jpeg") => ("image/jpeg","jpg"),
            ("png","image/png") => ("image/png","png"),
            ("webp","image/webp") => ("image/webp","webp"),
            ("txt"|"log",""|"text/plain"|"text/x-log"|"application/octet-stream") =>
                ("text/plain",if ext=="txt" {"txt"} else {"log"}),
            ("json","application/json") => ("application/json","json"),
            ("pdf","application/pdf") => ("application/pdf","pdf"),
            ("zip","application/zip"|"application/x-zip-compressed") => ("application/zip","zip"),
            _ => return Err(status(400,"仅支持 JPG、PNG、WebP、TXT、LOG、JSON、PDF 或 ZIP")),
        };
        if help && !image(mime) { return Err(status(400,"帮助中心仅支持上传 JPG、PNG 或 WebP 图片")); }
        if self.bytes.len()>max { return Err(status(413,&format!("文件大小超过限制({} MiB)",max/1024/1024))); }
        if !signature(self.bytes,mime) {
            let message = match mime {
                "application/zip" if self.bytes.starts_with(b"Rar!\x1a\x07") =>
                    "这个压缩包实际是 RAR 格式，请重新压缩成 ZIP 后再上传",
                "application/zip" if self.bytes.starts_with(b"7z\xbc\xaf\x27\x1c") =>
                    "这个压缩包实际是 7z 格式，请重新压缩成 ZIP 后再上传",
                "application/zip" => "这个文件不是真正的 ZIP 压缩包，请重新压缩成 ZIP 后再上传",
                _ => "文件实际内容和后缀名对不上，可能是改过后缀或文件已损坏，请检查后再上传",
            };
            return Err(status(400,message));
        }
        Ok((mime,ext))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn types_and_limits() {
        let f = Upload { name:"a.JPEG",mime:"IMAGE/JPEG; charset=binary",bytes:b"\xff\xd8\xff" };
        assert_eq!(f.validate(3,true).unwrap(),("image/jpeg","jpg"));
        assert!(matches!(f.validate(2,false),Err(Error::Status(413,_))));
        assert!(!signature(b"RIFF123WEBP","image/webp"));
        assert!(signature(b"RIFF1234WEBP","image/webp"));
        let log = Upload {name:"a.log",mime:"",bytes:b"a"};
        assert!(log.validate(1,true).is_err());
        assert!(log.validate(1,false).is_ok());
        assert!(!signature(b"a\0b","application/json"));
    }
}
