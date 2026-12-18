use crate::config::Properties;
use chrono::{DateTime, Utc};
use hmac::{Hmac, KeyInit, Mac};
use lettre::{
    Address, AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{MultiPart, SinglePart}, transport::smtp::authentication::Credentials,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{sync::atomic::{AtomicUsize, Ordering}, time::Duration};
use yuanhub_application::user::Purpose;

type Result<T> = std::result::Result<T, &'static str>;
const FAILED: &str = "email delivery failed";
pub(crate) const SES_JSON: &str = "application/json";
const HOST: &str = "ses.tencentcloudapi.com";

pub struct Sender(Provider);

enum Provider {
    Disabled,
    Smtp(Vec<Smtp>, AtomicUsize),
    Ses(Box<Ses>),
}

struct Smtp {
    host: String,
    port: u16,
    from: String,
    user: String,
    pass: String,
    ssl: bool,
    starttls: bool,
}

fn html(code: &str) -> String {
    let template = include_str!("../../../backend/src/main/resources/static/templates/ftlh/mail-includeHtml.ftlh");
    let body = include_str!("../../../backend/src/main/resources/static/templates/ftlh/mail-vCode.ftlh");
    let content = body.replace("${obj}", code);
    // FreeMarker preserves the indentation preceding this include.
    template.replace(concat!(r#"<#include "${content}">"#, "\n"), &content)
}

impl Smtp {
    async fn send(&self, email: &str, code: &str) -> Result<()> {
        let message = Message::builder().from(self.from.parse().map_err(|_| FAILED)?)
            .to(email.parse::<Address>().map_err(|_| FAILED)?.into())
            .subject("Share Backend 验证码").message_id(None)
            .multipart(MultiPart::mixed().singlepart(SinglePart::html(html(code))))
            .map_err(|_| FAILED)?;
        type Client = AsyncSmtpTransport<Tokio1Executor>;
        let mut transport = if self.ssl {
            Client::relay(&self.host).map_err(|_| FAILED)?
        } else if self.starttls {
            Client::starttls_relay(&self.host).map_err(|_| FAILED)?
        } else {
            Client::builder_dangerous(&self.host)
        }.port(self.port);
        if !self.pass.is_empty() {
            transport = transport.credentials(Credentials::new(self.user.clone(), self.pass.clone()));
        }
        transport.build().send(message).await.map_err(|_| FAILED)?;
        Ok(())
    }
}

struct Ses {
    client: reqwest::Client,
    from: String,
    region: String,
    id: String,
    key: String,
    register: i64,
    reset: i64,
}

fn sha(bytes: &str) -> String { hex::encode(Sha256::digest(bytes.as_bytes())) }

fn mac(key: &[u8], data: &str) -> Result<Vec<u8>> {
    let mut hash = Hmac::<Sha256>::new_from_slice(key).map_err(|_| FAILED)?;
    hash.update(data.as_bytes());
    Ok(hash.finalize().into_bytes().to_vec())
}

pub(crate) fn authorization(id: &str, key: &str, now: DateTime<Utc>, payload: &str, content_type: &str) -> Result<String> {
    let date = now.format("%Y-%m-%d").to_string();
    let canonical = format!("POST\n/\n\ncontent-type:{content_type}\nhost:{HOST}\n\ncontent-type;host\n{}", sha(payload));
    let scope = format!("{date}/ses/tc3_request");
    let text = format!("TC3-HMAC-SHA256\n{}\n{scope}\n{}", now.timestamp(), sha(&canonical));
    let day = mac(format!("TC3{key}").as_bytes(), &date)?;
    let signing = mac(&mac(&day, "ses")?, "tc3_request")?;
    let signature = hex::encode(mac(&signing, &text)?);
    Ok(format!("TC3-HMAC-SHA256 Credential={id}/{scope}, SignedHeaders=content-type;host, Signature={signature}"))
}

fn payload(from: &str, email: &str, purpose: Purpose, code: &str, register: i64, reset: i64) -> String {
    let (template, subject) = match purpose {
        Purpose::Register => (register, "YuanHub 注册验证码"),
        Purpose::Reset => (reset, "YuanHub 找回密码验证码"),
    };
    json!({
        "FromEmailAddress": from, "Subject": subject, "Destination": [email],
        "Template": { "TemplateID": template, "TemplateData": json!({"code": code}).to_string() },
        "Unsubscribe": "0", "TriggerType": 1,
    }).to_string()
}

impl Ses {
    fn new(config: &Properties) -> Result<Self> {
        let get = |name| config.get(&format!("share.email.ses.{name}"));
        let region = get("region");
        let (id, key) = (get("secret-id"), get("secret-key"));
        let register = config.parse::<i64>("share.email.ses.register-template-id")?;
        let reset = config.parse::<i64>("share.email.ses.reset-password-template-id")?;
        let (address, name) = (get("from-address"), get("from-name"));
        if !matches!(region, "ap-guangzhou" | "ap-hongkong") || id.trim().is_empty() || key.trim().is_empty()
            || register <= 0 || reset <= 0 || register == reset || address.parse::<Address>().is_err()
            || address.chars().any(|c| c.is_whitespace() || c.is_control())
            || name.chars().any(|c| c.is_control() || ":<>".contains(c))
        { return Err("invalid SES configuration"); }
        let from = if name.trim().is_empty() { address.into() } else { format!("{name} <{address}>") };
        let client = reqwest::Client::builder().https_only(true).retry(reqwest::retry::never())
            .redirect(reqwest::redirect::Policy::none()).connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(10)).build().map_err(|_| "cannot initialize SES")?;
        Ok(Self { client, from, region: region.into(), id: id.into(), key: key.into(), register, reset })
    }

    fn request(&self, email: &str, purpose: Purpose, code: &str, now: DateTime<Utc>) -> Result<reqwest::RequestBuilder> {
        let body = payload(&self.from, email, purpose, code, self.register, self.reset);
        Ok(self.client.post(format!("https://{HOST}/"))
            .header("Authorization", authorization(&self.id, &self.key, now, &body, SES_JSON)?)
            .header("Content-Type", SES_JSON).header("X-TC-Action", "SendEmail")
            .header("X-TC-Version", "2020-10-02").header("X-TC-Region", &self.region)
            .header("X-TC-Timestamp", now.timestamp().to_string())
            .body(body))
    }

    async fn send(&self, email: &str, purpose: Purpose, code: &str) -> Result<()> {
        let response = self.request(email, purpose, code, Utc::now())?.send().await.map_err(|_| FAILED)?;
        if response.status() != 200 { return Err(FAILED); }
        let data: Value = response.json().await.map_err(|_| FAILED)?;
        let response = &data["Response"];
        if !response["Error"].is_null() || response["MessageId"].as_str().is_none_or(|v| v.trim().is_empty()) {
            return Err(FAILED);
        }
        Ok(())
    }
}

impl Sender {
    pub fn new(config: &Properties) -> Result<Self> {
        let name = config.get("share.email.provider").to_ascii_lowercase().replace(['-', '_'], "");
        let disabled = config.parse::<bool>("debug.email.no-send")?;
        Ok(Self(match name.as_str() {
            "smtp" | "tencentses" if disabled => Provider::Disabled,
            "tencentses" => Provider::Ses(Box::new(Ses::new(config)?)),
            "smtp" => {
                let mut list = Vec::new();
                for i in 0.. {
                    let prefix = format!("share.mails.{i}.");
                    let get = |name| config.get(&format!("{prefix}{name}"));
                    if !config.has_prefix(&prefix) { break; }
                    let value = |name, default: &str| if get(name).is_empty() { default.to_owned() } else { get(name).into() };
                    list.push(Smtp {
                        host: value("host", "smtp.qq.com"), port: value("port", "465").parse().map_err(|_| "SMTP port")?,
                        from: get("from").into(), user: get("user").into(), pass: get("pass").into(),
                        ssl: value("ssl", "false").parse().map_err(|_| "SMTP ssl")?,
                        starttls: value("starttls", "true").parse().map_err(|_| "SMTP starttls")?,
                    });
                }
                Provider::Smtp(list, AtomicUsize::new(0))
            }
            _ => return Err("invalid email provider"),
        }))
    }

    pub async fn send(&self, email: &str, purpose: Purpose, code: &str) -> Result<()> {
        match &self.0 {
            Provider::Disabled => Ok(()),
            Provider::Smtp(list, next) => {
                if list.is_empty() { return Err("missing SMTP configuration"); }
                list[next.fetch_add(1, Ordering::Relaxed) % list.len()].send(email, code).await
            }
            Provider::Ses(ses) => ses.send(email, purpose, code).await,
        }
    }
}

#[cfg(test)]
#[path = "../../parity/mail.rs"]
mod parity;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_and_ses_envelope_are_independent_of_transport() {
        let content = html("A1B2C3");
        assert!(content.contains("A1B2C3"));
        assert!(!content.contains("${"));
        let target = ["player", "example.com"].join("@");
        let body: Value = serde_json::from_str(&payload("sender", &target, Purpose::Reset, "Z9Y8X7", 101, 202)).unwrap();
        assert_eq!(body["Destination"], json!([target]));
        assert_eq!(body["Template"]["TemplateID"], 202);
        assert_eq!(body["Template"]["TemplateData"], r#"{"code":"Z9Y8X7"}"#);
        assert_eq!(body["Subject"], "YuanHub 找回密码验证码");
    }
}
