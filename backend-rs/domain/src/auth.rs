//! JwtToken and LoginSessions use epoch milliseconds even for registered JWT dates.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

pub const WINDOW_MS: i64 = 300_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    Invalid,
    Expired,
    Early,
    Credentials,
    Disabled,
    PasswordChanged,
    Missing,
    IpLimit(u64),
    MailLimit(u64),
    Storage,
}

pub type Result<T> = std::result::Result<T, Failure>;

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Auth,
    Refresh,
}

#[derive(Deserialize)]
struct Header {
    alg: String,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Claims {
    pub sub: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jti: Option<String>,
    pub iat: i64,
    pub exp: i64,
    pub nbf: i64,
    pub typ: Kind,
    #[serde(rename = "Authorities", skip_serializing_if = "Option::is_none")]
    pub authorities: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_iat: Option<i64>,
}

pub struct Jwt {
    key: Hmac<Sha256>,
}

impl Jwt {
    pub fn new(secret: &str) -> Result<Self> {
        if secret.trim().is_empty() {
            return Err(Failure::Invalid);
        }
        Ok(Self { key: Hmac::new_from_slice(secret.as_bytes()).map_err(|_| Failure::Invalid)? })
    }

    pub fn sign(&self, claims: &Claims) -> Result<String> {
        // Hutool JWT.sign(true) inserts typ before alg. Preserve payload insertion order too.
        let header = B64.encode(br#"{"typ":"JWT","alg":"HS256"}"#);
        let body = B64.encode(serde_json::to_vec(claims).map_err(|_| Failure::Storage)?);
        let input = format!("{header}.{body}");
        let mut mac = self.key.clone();
        mac.update(input.as_bytes());
        Ok(format!("{input}.{}", B64.encode(mac.finalize().into_bytes())))
    }

    pub fn verify(&self, token: &str, kind: Kind, now: i64) -> Result<Claims> {
        let (input, tag) = token.rsplit_once('.').ok_or(Failure::Invalid)?;
        let (header, payload) = input.split_once('.').ok_or(Failure::Invalid)?;
        let decode = |s: &str| B64.decode(s).map_err(|_| Failure::Invalid);
        let mut mac = self.key.clone();
        mac.update(input.as_bytes());
        mac.verify_slice(&decode(tag)?).map_err(|_| Failure::Invalid)?;
        let header: Header = serde_json::from_slice(&decode(header)?).map_err(|_| Failure::Invalid)?;
        if header.alg != "HS256" {
            return Err(Failure::Invalid);
        }
        let claims: Claims = serde_json::from_slice(&decode(payload)?).map_err(|_| Failure::Invalid)?;
        if claims.typ != kind || claims.sub.is_empty() {
            return Err(Failure::Invalid);
        }
        if now >= claims.exp {
            return Err(Failure::Expired);
        }
        if now < claims.nbf {
            return Err(Failure::Early);
        }
        Ok(claims)
    }
}

pub struct Session {
    pub start: i64,
    pub current: i64,
    pub previous: Option<i64>,
    pub acknowledged: bool,
    pub expires: i64,
}

impl Session {
    // Re-read the winning generation after the CAS, including after losing a race.
    pub fn successor(&self, issued: i64, now: i64, password_changed: i64) -> Result<i64> {
        let retired = self.acknowledged && now.saturating_sub(self.current) >= WINDOW_MS;
        if self.start < password_changed
            || (issued != self.current && (self.previous != Some(issued) || retired))
        {
            return Err(Failure::Invalid);
        }
        Ok(self.current)
    }

    pub fn needs_ack(&self, token: &Claims) -> bool {
        self.previous.is_some() && !self.acknowledged && token.refresh_iat == Some(self.current)
    }

    pub fn fresh(&self, token: &Claims, now: i64) -> bool {
        token.nbf <= now && now < token.exp && now < self.expires && token.refresh_iat == Some(self.current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Claims {
        Claims {
            sub: "fixture".into(), jti: Some("fixture".into()), iat: 0, exp: 1000, nbf: 0,
            typ: Kind::Refresh, authorities: None, refresh_iat: None,
        }
    }

    #[test]
    fn hutool_segments_and_auth_milliseconds() {
        let jwt = Jwt::new("test-only").unwrap();
        let mut claims = fixture();
        let token = jwt.sign(&claims).unwrap();
        assert_eq!(token.rsplit_once('.').unwrap().0,
            "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJmaXh0dXJlIiwianRpIjoiZml4dHVyZSIsImlhdCI6MCwiZXhwIjoxMDAwLCJuYmYiOjAsInR5cCI6InJlZnJlc2gifQ");
        assert!(jwt.verify(&token, Kind::Refresh, 0).is_ok());
        assert_eq!(jwt.verify(&token, Kind::Refresh, -1).err(), Some(Failure::Early));
        assert_eq!(jwt.verify(&token, Kind::Refresh, 1000).err(), Some(Failure::Expired));
        assert_eq!(jwt.verify(&token, Kind::Auth, 0).err(), Some(Failure::Invalid));
        assert!(Jwt::new("test-only ").unwrap().verify(&token, Kind::Refresh, 0).is_err());
        claims.typ = Kind::Auth;
        claims.authorities = Some("0,1".into());
        claims.refresh_iat = Some(123);
        assert_eq!(serde_json::to_string(&claims).unwrap(),
            r#"{"sub":"fixture","jti":"fixture","iat":0,"exp":1000,"nbf":0,"typ":"auth","Authorities":"0,1","refresh_iat":123}"#);
        assert!(jwt.verify(&jwt.sign(&claims).unwrap(), Kind::Auth, 999).is_ok());
    }

    #[test]
    fn reject_wrong_algorithm_even_with_matching_mac() {
        let jwt = Jwt::new("test-only").unwrap();
        let payload = B64.encode(serde_json::to_vec(&fixture()).unwrap());
        for header in [r#"{"alg":"none"}"#, r#"{"alg":"HS512"}"#, "{}"] {
            let input = format!("{}.{payload}", B64.encode(header));
            let mut mac = jwt.key.clone();
            mac.update(input.as_bytes());
            let token = format!("{input}.{}", B64.encode(mac.finalize().into_bytes()));
            assert_eq!(jwt.verify(&token, Kind::Refresh, 1000).err(), Some(Failure::Invalid));
        }
    }

    #[test]
    fn retry_is_retired_only_after_ack_and_window() {
        let mut session = Session {
            start: 0, previous: Some(10), current: 400_000, acknowledged: false, expires: 999_999,
        };
        assert_eq!(session.successor(10, 900_000, 0), Ok(400_000));
        session.acknowledged = true;
        assert_eq!(session.successor(10, 699_999, 0), Ok(400_000));
        assert!(session.successor(10, 700_000, 0).is_err());
        assert!(session.successor(9, 500_000, 0).is_err());
        assert!(session.successor(400_000, 500_000, 1).is_err());
    }
}
