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
    async fn send(&self, email: &str, subject: &str, part: SinglePart) -> Result<()> {
        let message = Message::builder().from(self.from.parse().map_err(|_| FAILED)?)
            .to(email.parse::<Address>().map_err(|_| FAILED)?.into())
            .subject(subject).message_id(None)
            .multipart(MultiPart::mixed().singlepart(part))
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
    closure_code: i64,
    closure_requested: i64,
    closure_completed: i64,
}

pub(crate) enum ClosureNotice {
    Requested(String),
    Completed,
}

impl ClosureNotice {
    pub(crate) fn requested(deadline: DateTime<Utc>) -> Self {
        let beijing = deadline + chrono::TimeDelta::hours(8);
        Self::Requested(beijing.format("%-m 月 %-d 日 %H:%M（北京时间）").to_string())
    }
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

fn payload(from: &str, email: &str, subject: &str, template: i64, data: Value) -> Result<String> {
    if template <= 0 { return Err("missing SES template"); }
    Ok(json!({
        "FromEmailAddress": from, "Subject": subject, "Destination": [email],
        "Template": { "TemplateID": template, "TemplateData": data.to_string() },
        "Unsubscribe": "0", "TriggerType": 1,
    }).to_string())
}

impl Ses {
    fn new(config: &Properties) -> Result<Self> {
        let get = |name| config.get(&format!("share.email.ses.{name}"));
        let region = get("region");
        let (id, key) = (get("secret-id"), get("secret-key"));
        let register = config.parse::<i64>("share.email.ses.register-template-id")?;
        let reset = config.parse::<i64>("share.email.ses.reset-password-template-id")?;
        let optional = |key| if config.get(key).trim().is_empty() { Ok(0) } else { config.parse::<i64>(key) };
        let closure_code = optional("share.email.ses.closure-code-template-id")?;
        let closure_requested = optional("share.email.ses.closure-requested-template-id")?;
        let closure_completed = optional("share.email.ses.closure-completed-template-id")?;
        let templates = [register, reset, closure_code, closure_requested, closure_completed];
        if templates.iter().enumerate().any(|(i, id)| *id < 0 || (*id > 0 && templates[..i].contains(id))) {
            return Err("invalid SES template IDs");
        }
        let (address, name) = (get("from-address"), get("from-name"));
        if !matches!(region, "ap-guangzhou" | "ap-hongkong") || id.trim().is_empty() || key.trim().is_empty()
            || register <= 0 || reset <= 0 || address.parse::<Address>().is_err()
            || address.chars().any(|c| c.is_whitespace() || c.is_control())
            || name.chars().any(|c| c.is_control() || ":<>".contains(c))
        { return Err("invalid SES configuration"); }
        let from = if name.trim().is_empty() { address.into() } else { format!("{name} <{address}>") };
        let client = reqwest::Client::builder().https_only(true).retry(reqwest::retry::never())
            .redirect(reqwest::redirect::Policy::none()).connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(10)).build().map_err(|_| "cannot initialize SES")?;
        Ok(Self { client, from, region: region.into(), id: id.into(), key: key.into(), register, reset,
            closure_code, closure_requested, closure_completed })
    }

    fn request(&self, email: &str, purpose: Purpose, code: &str, now: DateTime<Utc>) -> Result<reqwest::RequestBuilder> {
        let (template, subject) = match purpose {
            Purpose::Closure => (self.closure_code, "YuanHub 注销验证码"),
            Purpose::Register => (self.register, "YuanHub 注册验证码"),
            Purpose::Reset => (self.reset, "YuanHub 找回密码验证码"),
        };
        let body = payload(&self.from, email, subject, template, json!({"code":code}))?;
        self.signed(body, now)
    }

    fn notice_payload(&self, email: &str, notice: &ClosureNotice) -> Result<String> {
        match notice {
            ClosureNotice::Requested(deadline) => payload(&self.from, email, "YuanHub 账号已申请注销",
                self.closure_requested, json!({"deadline":deadline})),
            ClosureNotice::Completed => payload(&self.from, email, "YuanHub 账号已注销", self.closure_completed, json!({})),
        }
    }

    fn signed(&self, body: String, now: DateTime<Utc>) -> Result<reqwest::RequestBuilder> {
        Ok(self.client.post(format!("https://{HOST}/"))
            .header("Authorization", authorization(&self.id, &self.key, now, &body, SES_JSON)?)
            .header("Content-Type", SES_JSON).header("X-TC-Action", "SendEmail")
            .header("X-TC-Version", "2020-10-02").header("X-TC-Region", &self.region)
            .header("X-TC-Timestamp", now.timestamp().to_string())
            .body(body))
    }

    async fn send(&self, email: &str, purpose: Purpose, code: &str) -> Result<()> {
        Self::deliver(self.request(email, purpose, code, Utc::now())?).await
    }

    async fn deliver(request: reqwest::RequestBuilder) -> Result<()> {
        let response = request.send().await.map_err(|_| FAILED)?;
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

    pub(crate) fn closure_code_available(&self) -> bool {
        !matches!(&self.0, Provider::Ses(ses) if ses.closure_code == 0)
    }

    pub(crate) async fn notice(&self, email: &str, notice: &ClosureNotice) -> Result<()> {
        match &self.0 {
            Provider::Disabled => Ok(()),
            Provider::Smtp(list, next) => {
                if list.is_empty() { return Err("missing SMTP configuration"); }
                let message = match notice {
                    ClosureNotice::Requested(deadline) => format!("已申请注销 YuanHub 账号。请在 {deadline} 前重新登录，在账号注销页面点击撤销。到期后账号将被删除。"),
                    ClosureNotice::Completed => "你的 YuanHub 账号已注销。使用原邮箱重新注册会创建全新账号。".into(),
                };
                list[next.fetch_add(1, Ordering::Relaxed) % list.len()]
                    .send(email, "YuanHub 账号注销", SinglePart::plain(message)).await
            }
            Provider::Ses(ses) => Ses::deliver(ses.signed(ses.notice_payload(email, notice)?, Utc::now())?).await,
        }
    }

    pub async fn send(&self, email: &str, purpose: Purpose, code: &str) -> Result<()> {
        match &self.0 {
            Provider::Disabled => Ok(()),
            Provider::Smtp(list, next) => {
                if list.is_empty() { return Err("missing SMTP configuration"); }
                let subject = if purpose == Purpose::Closure { "YuanHub 注销验证码" } else { "Share Backend 验证码" };
                list[next.fetch_add(1, Ordering::Relaxed) % list.len()].send(email, subject, SinglePart::html(html(code))).await
            }
            Provider::Ses(ses) => ses.send(email, purpose, code).await,
        }
    }
}

#[cfg(test)]
#[path = "../../parity/mail.rs"]
mod parity;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn ses_config(extra: &[(&str, &str)]) -> Properties {
        let env = [
            ("SHARE_EMAIL_PROVIDER", "tencent-ses"),
            ("SHARE_SES_FROM_ADDRESS", "noreply@example.com"),
            ("SHARE_SES_SECRET_ID", "test-only"),
            ("SHARE_SES_SECRET_KEY", "test-only"),
            ("SHARE_SES_REGISTER_TEMPLATE_ID", "101"),
            ("SHARE_SES_RESET_PASSWORD_TEMPLATE_ID", "202"),
        ].into_iter().chain(extra.iter().copied()).map(|(k,v)| (k.into(), v.into())).collect();
        Properties::build(&env, [("debug.email.no-send".into(), "false".into())].into(), |_| Ok(None)).unwrap()
    }

    fn code_body(ses: &Ses, target: &str, purpose: Purpose) -> Value {
        let req = ses.request(target, purpose, "Z9Y8X7", Utc::now()).unwrap().build().unwrap();
        serde_json::from_slice(req.body().unwrap().as_bytes().unwrap()).unwrap()
    }

    #[test]
    fn closure_templates_are_optional_and_use_separate_variables() {
        let target = "player@example.com";
        let deadline = "2026-12-26T07:20:00Z".parse().unwrap();
        let requested = ClosureNotice::requested(deadline);
        let sender = Sender::new(&ses_config(&[])).unwrap();
        assert!(!sender.closure_code_available());
        let Provider::Ses(ses) = sender.0 else { panic!() };
        assert_eq!(code_body(&ses, target, Purpose::Register)["Template"]["TemplateID"], 101);
        assert!(ses.request(target, Purpose::Closure, "Z9Y8X7", Utc::now()).is_err());
        assert!(ses.notice_payload(target, &requested).is_err());
        assert!(ses.notice_payload(target, &ClosureNotice::Completed).is_err());

        let sender = Sender::new(&ses_config(&[
            ("SHARE_SES_CLOSURE_CODE_TEMPLATE_ID", "303"),
            ("SHARE_SES_CLOSURE_REQUESTED_TEMPLATE_ID", "404"),
            ("SHARE_SES_CLOSURE_COMPLETED_TEMPLATE_ID", "505"),
        ])).unwrap();
        assert!(sender.closure_code_available());
        let Provider::Ses(ses) = sender.0 else { panic!() };
        let notice = |n| serde_json::from_str::<Value>(&ses.notice_payload(target, n).unwrap()).unwrap();
        for (body, id, vars) in [
            (code_body(&ses, target, Purpose::Closure), 303, json!({"code":"Z9Y8X7"})),
            (notice(&requested), 404, json!({"deadline":"12 月 26 日 15:20（北京时间）"})),
            (notice(&ClosureNotice::Completed), 505, json!({})),
        ] {
            assert_eq!(body["Template"], json!({"TemplateID":id,"TemplateData":vars.to_string()}));
            assert!(body.get("Simple").is_none());
        }
    }

    #[test]
    fn template_and_ses_envelope_are_independent_of_transport() {
        let content = html("A1B2C3");
        assert!(content.contains("A1B2C3"));
        assert!(!content.contains("${"));
        let target = ["player", "example.com"].join("@");
        let body = code_body(&Ses::new(&ses_config(&[])).unwrap(), &target, Purpose::Reset);
        assert_eq!(body["Destination"], json!([target]));
        assert_eq!(body["Template"]["TemplateID"], 202);
        assert_eq!(body["Template"]["TemplateData"], r#"{"code":"Z9Y8X7"}"#);
        assert_eq!(body["Subject"], "YuanHub 找回密码验证码");
    }
}
