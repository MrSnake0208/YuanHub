use super::*;
use base64::{Engine,engine::general_purpose::STANDARD};
use regex::Regex;
use reqwest::Method;
use std::sync::LazyLock;
use tokio::io::AsyncReadExt;
use zune_core::{bytestream::ZCursor,colorspace::ColorSpace,options::DecoderOptions};

pub struct Jpeg;
impl DiagnosticImage for Jpeg {
    fn jpeg(&self, bytes: &[u8], (width,height): (usize,usize), reencode: bool) -> Result<Vec<u8>> {
        let bad = ||status(422,"Invalid JPEG pixels");
        if !signature(bytes,"image/jpeg"){return Err(status(422,"Invalid JPEG"));}
        if bytes.len()>if reencode {524288} else {10*1024*1024}
            || !(1..=4096).contains(&width) || !(1..=4096).contains(&height) || width*height>4_194_304 {
            return Err(status(422,"Invalid JPEG dimensions or ROI"));
        }
        // Read bounded dimensions before comparing against the requested ROI. No pixel
        // allocation until both dimensions match the validated area above.
        let options = DecoderOptions::default().set_max_width(4096).set_max_height(4096)
            .set_strict_mode(true).jpeg_set_out_colorspace(ColorSpace::RGB);
        let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes),options);
        decoder.decode_headers().map_err(|_|bad())?;
        let info = decoder.info().ok_or_else(bad)?;
        if (info.width as usize,info.height as usize)!=(width,height) { return Err(status(422,"Invalid JPEG dimensions or ROI")); }
        let pixels = decoder.decode().map_err(|_|bad())?;
        if pixels.len()!=width*height*3 { return Err(bad()); }
        if !reencode { return Ok(bytes.to_vec()); }
        let mut output = vec![];
        jpeg_encoder::Encoder::new(&mut output,75).encode(&pixels,width as u16,height as u16,jpeg_encoder::ColorType::Rgb)
            .map_err(|_|status(503,"JPEG encoder unavailable"))?;
        Ok(output)
    }
}
fn limit(log: bool) -> i64 { if log {4*1024*1024} else {524288} }
pub(super) fn contribution(a: &Asset) -> bool {
    let ext = match a.mime.as_str() { "image/jpeg"=>"jpg","image/png"=>"png","image/webp"=>"webp",_=>return false };
    a.backend.as_deref()==Some("cos") && a.private && a.contribution_key.is_some() && a.diagnostic.is_none()
        && !a.feedback && a.ticket.is_none() && a.deleted.is_none() && a.kind()=="IMAGE"
        && uuid::Uuid::parse_str(&a.id).is_ok() && a.path==format!("contributions/images/{}.{ext}",a.id)
}
impl Storage {
    pub(crate) fn put_ttl(&self)->Option<i64>{self.config.cos.as_ref().map(|cos|cos.put_ttl)}
    pub(crate) async fn contribution_bytes(&self,a:&Asset)->Result<Vec<u8>>{
        if !a.private || a.feedback || a.ticket.is_some() || a.diagnostic.is_some() || a.backend.is_some()
            || !generated(&a.id) || !a.path.rsplit_once('.').is_some_and(|(id,ext)|id==a.id && matches!(ext,"jpg"|"png"|"webp"))
            || !image(&a.mime) || a.status!="ready" || a.deleted.is_some(){return Err(missing());}
        self.private_bytes(a).await
    }
    fn cos(&self) -> Result<&cos::Cos> { self.config.cos.as_ref().ok_or_else(unavailable) }

    // The caller owns the diagnostic event transaction and validates account, quota and receipt.
    pub async fn pending(&self,tx: &mut ClientSession,owner: &str,event: &str,size: i64,log: bool,expires: Time) -> Result<Asset> {
        self.cos()?;
        if !(1..=limit(log)).contains(&size) || event.is_empty() { return Err(missing()); }
        let mut a = new_asset(owner,"",if log {"application/gzip"} else {"image/jpeg"},size,"jpg",false);
        a.private = true;
        a.backend = Some("cos".into());
        a.diagnostic = Some(event.into());
        a.diagnostic_expires = Some(expires);
        a.status = "pending".into();
        a.name = if log {format!("{event}.log.gz")} else {format!("{}.jpg",a.id)};
        a.path = if log {format!("diagnostics/logs/{}.log.gz",a.id)} else {format!("diagnostics/images/{}.jpg",a.id)};
        self.collection(MEDIA).insert_one(rows::row(&a)).session(tx).await.map_err(storage)?;
        Ok(a)
    }
    pub fn sign_upload(&self,a: &Asset,md5: Option<&str>,expires: Time) -> Result<String> {
        let cos = self.cos()?;
        if a.status!="pending" || a.deleted.is_some() || a.backend.as_deref()!=Some("cos")
            || expires.timestamp()>Utc::now().timestamp().saturating_add(cos.put_ttl) { return Err(missing()); }
        let size = a.size.to_string();
        let mut headers = vec![("Content-Type",a.mime.as_str()),("Content-Length",size.as_str())];
        if a.diagnostic_path() && (1..=limit(a.mime=="application/gzip")).contains(&a.size)
            && a.diagnostic_expires.is_some_and(|t|t>=expires) {
            let digest = md5.filter(|s|s.len()==24 && STANDARD.decode(s).is_ok_and(|v|v.len()==16 && STANDARD.encode(v)==*s))
                .ok_or_else(missing)?;
            headers.push(("Content-MD5",digest));
        } else if cos.contributions && contribution(a) && (1..=8*1024*1024).contains(&a.size)
            && a.contribution_expires.is_some_and(|t|t>=expires) {
            headers.push(("x-cos-forbid-overwrite","true"));
        } else { return Err(missing()); }
        cos.signed(&Method::PUT,&a.path,&headers,&[],expires.timestamp())
    }
    // Called only after the submission service proves ownership or management access and retention.
    pub fn sign_contribution(&self,a: &Asset,owner: &str,until: Time) -> Result<(String,i64)> {
        if a.owner!=owner || !contribution(a) || a.status!="ready" { return Err(missing()); }
        let cos = self.cos()?;
        let expiry = a.contribution_expires.unwrap_or(until).min(until).timestamp()
            .min(Utc::now().timestamp().saturating_add(cos.get_ttl));
        let query = [("response-content-type",a.mime.as_str()),("response-content-disposition","inline"),
            ("response-cache-control","no-store")];
        Ok((cos.signed(&Method::GET,&a.path,&[],&query,expiry)?,expiry))
    }
    pub async fn contribution_prefix(&self,a: &Asset,owner: &str) -> Result<Vec<u8>> {
        if !contribution(a) || a.owner!=owner || a.status!="pending" { return Err(missing()); }
        self.cos()?.read(&a.path,16.min(a.size as usize),true).await
    }
    pub async fn confirm_diagnostic(&self,a: &Asset) -> Result<&'static str> {
        if !a.diagnostic_path() || a.backend.is_none() || a.status!="pending" || a.deleted.is_some()
            || a.diagnostic_expires.is_none_or(|t|t<=Utc::now()) { return Err(missing()); }
        let cos = self.cos()?;
        let Some(size) = cos.head(&a.path).await? else { return Ok("missing"); };
        if (1..=limit(a.mime=="application/gzip")).contains(&a.size) && size==a.size as u64 { return Ok("ready"); }
        cos.delete(&a.path).await?;
        Ok("invalid")
    }
    pub(crate) async fn store_diagnostic(&self,tx: &mut ClientSession,owner: &str,event: &str,expires: Time,
        max:usize,upload: Upload<'_>) -> Result<Asset> {
        let (mime,ext) = upload.validate(max,false)?;
        // Legacy JPEGs were decoded and re-encoded before quota and budget reservation.
        if !matches!(mime,"image/jpeg"|"application/json"){return Err(missing());}
        let bytes=upload.bytes;
        let mut a = new_asset(owner,upload.name,mime,bytes.len() as i64,ext,false);
        a.private = true;
        a.diagnostic = Some(event.into());
        a.diagnostic_expires = Some(expires);
        if image(mime) && let Some(cos) = &self.config.cos {
            a.backend = Some("cos".into());
            a.path = format!("diagnostics/images/{}.jpg",a.id);
            cos.put(&a,bytes).await?;
        } else {
            a.path = format!("diagnostic-{}.{ext}",a.id);
            self.local(&a,bytes).await?;
        }
        if self.collection(MEDIA).insert_one(rows::row(&a)).session(tx).await.is_err() {
            let _ = self.delete_diagnostic_file(&a).await;
            return Err(Error::Storage);
        }
        Ok(a)
    }
    pub async fn delete_diagnostic_file(&self,a: &Asset) -> Result<()> {
        if !a.diagnostic_path() { return Err(missing()); }
        if a.backend.is_some() { return self.cos()?.delete(&a.path).await; }
        self.remove_private(&a.path).await
    }
    pub(super) async fn remove_private(&self,name: &str) -> Result<()> {
        self.remove_local(&self.config.private,name).await
    }
    pub(super) async fn remove_local(&self,root: &Path,name: &str) -> Result<()> {
        if !leaf(name) || fs::canonicalize(root).await.map_err(io)?!=*root { return Err(missing()); }
        let path = root.join(name);
        match fs::symlink_metadata(&path).await {
            Ok(m) if m.is_file() => fs::remove_file(path).await.map_err(io),
            Err(e) if e.kind()==std::io::ErrorKind::NotFound => Ok(()),
            _ => Err(missing()),
        }
    }
    // Caller has already checked the event and account. No diagnostic GET URL is issued.
    pub async fn diagnostic_bytes(&self,a: &Asset,owner: &str,event: &str,roi: Option<(usize,usize)>) -> Result<Vec<u8>> {
        let bytes = self.report_diagnostic(a,owner,event).await?;
        if image(&a.mime) { Jpeg.jpeg(&bytes,roi.ok_or_else(missing)?,false) } else { Ok(bytes) }
    }
    pub(crate) async fn report_diagnostic(&self,a: &Asset,owner: &str,event: &str) -> Result<Vec<u8>> {
        if !a.diagnostic_path() || a.owner!=owner || a.diagnostic.as_deref()!=Some(event)
            || a.status!="ready" || a.deleted.is_some() || a.diagnostic_expires.is_none_or(|t|t<=Utc::now()) { return Err(missing()); }
        let max = match a.mime.as_str() {"image/jpeg"=>10*1024*1024,"application/gzip"=>4*1024*1024,_=>10*1024*1024};
        if !(1..=max).contains(&a.size) { return Err(missing()); }
        let bytes = if a.backend.is_some() { self.cos()?.read(&a.path,a.size as usize,false).await? }
            else { self.private_bytes(a).await? };
        if bytes.len() as i64!=a.size { return Err(missing()); }
        Ok(bytes)
    }
    pub(super) async fn private_bytes(&self,a: &Asset) -> Result<Vec<u8>> {
        if !leaf(&a.path) || !(1..=10*1024*1024).contains(&a.size) { return Err(missing()); }
        let file = regular(&self.config.private,&a.path)?;
        let mut bytes = vec![];
        fs::File::from_std(file).take(a.size as u64+1).read_to_end(&mut bytes).await.map_err(io)?;
        if bytes.len() as i64!=a.size { return Err(missing()); }
        Ok(bytes)
    }
    pub async fn delete_diagnostic_orphans(&self,before: Time) -> Result<()> {
        static NAME: LazyLock<Option<Regex>> = LazyLock::new(||Regex::new(r"^diagnostic-(med_[0-9a-f]{16})(?:\.(?:jpg|json)|-.*\.upload)$").ok());
        let pattern = NAME.as_ref().ok_or(Error::Storage)?;
        let root = &self.config.private;
        if !root.is_dir() { return Ok(()); }
        if fs::canonicalize(root).await.map_err(io)?!=*root { return Err(missing()); }
        let mut files = fs::read_dir(root).await.map_err(io)?;
        while let Some(file) = files.next_entry().await.map_err(io)? {
            let Some(name) = file.file_name().to_str().map(String::from) else { continue };
            let Some(c) = pattern.captures(&name) else { continue };
            let meta = fs::symlink_metadata(file.path()).await.map_err(io)?;
            if meta.is_file() && Time::from(meta.modified().map_err(io)?)<before &&
                self.collection(MEDIA).find_one(doc!{"_id":&c[1]}).projection(doc!{"_id":1}).await.map_err(storage)?.is_none() {
                fs::remove_file(file.path()).await.map_err(io)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_oversize_roi_before_decode_and_keep_private_keys_separate() {
        let err = Jpeg.jpeg(b"\xff\xd8\xff",(4096,4096),false).unwrap_err();
        assert!(matches!(err,Error::Status(422,msg) if msg.contains("dimensions")));
        let mut a = new_asset("actor","photo.jpg","image/jpeg",3,"jpg",true);
        assert!(a.feedback_path());
        assert!(!a.diagnostic_path());
        assert_eq!(a.url("https://example.com"),None);
        a.feedback = false;
        a.diagnostic = Some("event".into());
        a.backend = Some("cos".into());
        a.path = format!("diagnostics/images/{}.jpg",a.id);
        assert!(a.diagnostic_path());
        assert!(!a.feedback_path());
        assert!(!contribution(&a));
        a.path = "../photo.jpg".into();
        assert!(!a.diagnostic_path());
    }
}
