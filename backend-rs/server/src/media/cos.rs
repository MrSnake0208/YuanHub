use super::*;
use hmac::{Hmac,KeyInit,Mac};
use reqwest::{Client,Method,Response,StatusCode,redirect::Policy};
use sha1::{Digest,Sha1};
use std::{collections::BTreeMap,fmt::Write,time::Duration};

pub(super) struct Cos {
    host: String, id: String, secret: String, client: Client,
    pub put_ttl: i64, pub get_ttl: i64, pub contributions: bool,
}
fn encode(s: &str) -> String {
    let mut result = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { result.push(b as char); }
        else { write!(&mut result,"%{b:02X}").unwrap(); }
    }
    result
}
fn canonical(items: &[(&str,&str)]) -> (String,String) {
    let sorted = items.iter().map(|(k,v)|(encode(k).to_ascii_lowercase(),encode(v))).collect::<BTreeMap<_,_>>();
    (sorted.keys().cloned().collect::<Vec<_>>().join(";"),
        sorted.iter().map(|(k,v)|format!("{k}={v}")).collect::<Vec<_>>().join("&"))
}
fn mac(key: &[u8],s: &str) -> String {
    let mut mac = Hmac::<Sha1>::new_from_slice(key).expect("HMAC accepts variable length keys");
    mac.update(s.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}
fn signature(secret: &[u8],window: &str,http: &str) -> String {
    let key = mac(secret,window);
    let digest = hex::encode(Sha1::digest(http.as_bytes()));
    mac(key.as_bytes(),&format!("sha1\n{window}\n{digest}\n"))
}
fn valid_host(s: &str) -> bool {
    s.ends_with(".myqcloud.com") && s.split('.').all(|part|!part.is_empty() && !part.starts_with('-')
        && !part.ends_with('-') && part.bytes().all(|c|c.is_ascii_alphanumeric() || c==b'-'))
}
fn failure<E>(_: E) -> Error { status(503,"COS 图片读取失败") }
impl Cos {
    pub fn load(p: &Properties) -> std::result::Result<Option<Self>,&'static str> {
        if !p.parse::<bool>("share.media.cos.enabled")? { return Ok(None); }
        let required = |k: &'static str| {
            let v = p.get(k).trim();
            if v.is_empty() { Err(k) } else { Ok(v.to_owned()) }
        };
        let region = required("share.media.cos.region")?;
        let bucket = required("share.media.cos.bucket")?;
        let id = required("share.media.cos.secret-id")?;
        let secret = required("share.media.cos.secret-key")?;
        let mut host = p.get("share.media.cos.endpoint").trim().to_ascii_lowercase();
        if host.is_empty() { host = format!("{bucket}.cos.{region}.myqcloud.com").to_ascii_lowercase(); }
        if !valid_host(&host) { return Err("invalid COS endpoint"); }
        let put_ttl = p.parse("share.media.cos.put-url-ttl-seconds")?;
        let get_ttl = p.parse("share.media.cos.get-url-ttl-seconds")?;
        if put_ttl<=0 || get_ttl<=0 { return Err("invalid COS lifetime"); }
        let contributions = p.parse("share.media.cos.contribution-direct-upload")?;
        let client = Client::builder().https_only(true).redirect(Policy::none()).timeout(Duration::from_secs(30))
            .build().map_err(|_|"cannot initialize COS client")?;
        Ok(Some(Self {host,id,secret,client,put_ttl,get_ttl,contributions}))
    }
    pub fn signed(&self, method: &Method, key: &str, headers: &[(&str,&str)], query: &[(&str,&str)], expires: i64) -> Result<String> {
        self.signed_at(method,key,headers,query,Utc::now().timestamp(),expires)
    }
    fn signed_at(&self, method: &Method, key: &str, headers: &[(&str,&str)], query: &[(&str,&str)], now: i64, expires: i64) -> Result<String> {
        if expires<=now || !key.split('/').all(|s|leaf(s) && encode(s)==s) { return Err(missing()); }
        let window = format!("{now};{expires}");
        let mut fields = headers.to_vec();
        fields.push(("host",&self.host));
        let (names,values) = canonical(&fields);
        let (params,q) = canonical(query);
        let verb = method.as_str().to_ascii_lowercase();
        let http = format!("{verb}\n/{key}\n{q}\n{values}\n");
        let sig = signature(self.secret.as_bytes(),&window,&http);
        let prefix = if q.is_empty() {q} else {format!("{q}&")};
        Ok(format!("https://{}/{key}?{prefix}q-sign-algorithm=sha1&q-ak={}&q-sign-time={window}&q-key-time={window}&q-header-list={names}&q-url-param-list={params}&q-signature={sig}",
            self.host,encode(&self.id)))
    }
    async fn request(&self,method: Method,key: &str,headers: &[(&str,&str)],body: Option<Vec<u8>>) -> Result<Response> {
        let ttl = if method==Method::PUT {self.put_ttl} else {self.get_ttl};
        let url = self.signed(&method,key,headers,&[],Utc::now().timestamp().saturating_add(ttl))?;
        let mut req = self.client.request(method,url);
        for &(k,v) in headers { req = req.header(k,v); }
        if let Some(bytes) = body { req = req.body(bytes); }
        req.send().await.map_err(failure)
    }
    pub async fn put(&self,a: &Asset,bytes: &[u8]) -> Result<()> {
        let headers = [("Content-Type",a.mime.as_str()),("Content-Length",&a.size.to_string())];
        let r = self.request(Method::PUT,&a.path,&headers,Some(bytes.to_vec())).await;
        if r.is_ok_and(|r|r.status().is_success()) { Ok(()) } else { Err(status(503,"COS 图片上传失败")) }
    }
    pub async fn head(&self,key: &str) -> Result<Option<u64>> {
        let r = self.request(Method::HEAD,key,&[],None).await?;
        if r.status()==StatusCode::NOT_FOUND && r.headers().get("x-cos-error-code").is_none_or(|v|v!="NoSuchBucket") {
            return Ok(None);
        }
        if r.status().is_success() && let Some(size) = r.headers().get("content-length")
            .and_then(|h|h.to_str().ok()).and_then(|s|s.parse().ok()) { return Ok(Some(size)); }
        Err(status(503,"COS 图片元数据读取失败"))
    }
    pub async fn read(&self,key: &str,limit: usize,prefix: bool) -> Result<Vec<u8>> {
        if limit==0 { return Err(missing()); }
        let range = format!("bytes=0-{}",limit-1);
        let headers = [("Range",range.as_str())];
        let mut r = self.request(Method::GET,key,if prefix {&headers} else {&[]},None).await?;
        if (prefix && r.status()==StatusCode::RANGE_NOT_SATISFIABLE) || missing_key(&mut r).await? { return Err(missing()); }
        if !r.status().is_success() { return Err(failure(())); }
        if !prefix && r.content_length().is_some_and(|n|n>limit as u64) { return Err(missing()); }
        let mut data = vec![];
        while let Some(chunk) = r.chunk().await.map_err(failure)? {
            let left = limit-data.len();
            if !prefix && chunk.len()>left { return Err(missing()); }
            data.extend_from_slice(&chunk[..chunk.len().min(left)]);
            if prefix && data.len()==limit { break; }
        }
        Ok(data)
    }
    pub async fn delete(&self,key: &str) -> Result<()> {
        let mut r = self.request(Method::DELETE,key,&[],None).await?;
        if r.status().is_success() || missing_key(&mut r).await? { return Ok(()); }
        Err(status(503,"COS 图片删除失败"))
    }
}
async fn missing_key(r: &mut Response) -> Result<bool> {
    if r.status()!=StatusCode::NOT_FOUND { return Ok(false); }
    if let Some(code) = r.headers().get("x-cos-error-code") { return Ok(code=="NoSuchKey"); }
    let mut buf = vec![];
    while let Some(chunk) = r.chunk().await.map_err(failure)? {
        if buf.len()+chunk.len()>8192 { return Err(failure(())); }
        buf.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&buf).contains("<Code>NoSuchKey</Code>"))
}

#[cfg(test)]
pub(crate) fn parity_cos(id: &str, secret: &str, case: &serde_json::Value) -> String {
    fn pairs(value: &serde_json::Value) -> Vec<(&str,&str)> {
        value.as_object().unwrap().iter().map(|(k,v)|(k.as_str(),v.as_str().unwrap())).collect()
    }
    let cos = Cos { host:"example.com".into(), id:id.into(), secret:secret.into(),
        client:Client::new(), put_ttl:0, get_ttl:0, contributions:false };
    let method = case["method"].as_str().unwrap().parse().unwrap();
    let url = cos.signed_at(&method,case["key"].as_str().unwrap(),&pairs(&case["headers"]),
        &pairs(&case["query"]),case["start"].as_i64().unwrap(),case["end"].as_i64().unwrap()).ok().unwrap();
    let start = url.find("q-sign-algorithm=").unwrap();
    url[start..].into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_headers_and_hmac_sha1() {
        assert_eq!(canonical(&[("Host","example.com"),("Content-Type","image/jpeg"),("Content-MD5","+/=")]),
            ("content-md5;content-type;host".into(),"content-md5=%2B%2F%3D&content-type=image%2Fjpeg&host=example.com".into()));
        assert_eq!(mac(&[0x0b;20],"Hi There"),"b617318655057264e28bc0b6fb378c8ef146be00");
        assert!(!valid_host("@invalid.myqcloud.com"));
        assert!(!valid_host("example.myqcloud.com:443"));
    }
}
