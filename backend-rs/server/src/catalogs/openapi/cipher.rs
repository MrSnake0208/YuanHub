use super::{Error, Result, digest};
use aes_gcm::{
    AeadCore, Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, OsRng, Payload},
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
};

pub(super) struct Cipher(Aes256Gcm);
fn decode(s: &str) -> Option<Vec<u8>> {
    STANDARD
        .decode(s)
        .or_else(|_| STANDARD_NO_PAD.decode(s))
        .ok()
}
fn aad(id: &str, u: &str) -> String {
    format!("yuanhub-openapi-v1\0{id}\0{u}")
}
impl Cipher {
    pub fn new(s: &str) -> Option<Self> {
        Some(Self(Aes256Gcm::new_from_slice(&decode(s)?).ok()?))
    }
    pub fn seal(&self, s: &str, id: &str, u: &str) -> Result<String> {
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        self.seal_with_nonce(s, id, u, nonce.into())
    }
    fn seal_with_nonce(&self, s: &str, id: &str, u: &str, nonce: [u8; 12]) -> Result<String> {
        let data = self
            .0
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: s.as_bytes(),
                    aad: aad(id, u).as_bytes(),
                },
            )
            .map_err(|_| Error::Storage)?;
        Ok(STANDARD.encode([nonce.as_slice(), &data].concat()))
    }
    pub fn read(&self, token: &str, encrypted: Option<&str>, id: &str, u: &str) -> Option<String> {
        if !token.starts_with("sha256:") {
            return Some(token.into());
        }
        let bytes = decode(encrypted?)?;
        if bytes.len() < 28 {
            return None;
        }
        let (iv, data) = bytes.split_at(12);
        let s = String::from_utf8(
            self.0
                .decrypt(
                    Nonce::from_slice(iv),
                    Payload {
                        msg: data,
                        aad: aad(id, u).as_bytes(),
                    },
                )
                .ok()?,
        )
        .ok()?;
        (digest(&s) == token).then_some(s)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stored_secret_binds_both_ids_and_digest() {
        // Test-only key and synthetic plaintext.
        let cipher = Cipher::new(&STANDARD.encode([0u8; 32])).unwrap();
        let data = cipher
            .seal_with_nonce("test", "id", "owner", [7u8; 12])
            .ok()
            .unwrap();
        assert_eq!(decode(&data).unwrap().len(), 32);
        assert_eq!(
            aad("id", "owner").as_bytes(),
            b"yuanhub-openapi-v1\0id\0owner"
        );
        let hash = digest("test");
        assert_eq!(
            hash,
            "sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"
        );
        let mut corrupted = decode(&data).unwrap();
        assert_eq!(&corrupted[..12], &[7u8; 12]);
        corrupted[31] ^= 1;
        assert!(
            cipher
                .read(&hash, Some(&STANDARD.encode(corrupted)), "id", "owner")
                .is_none()
        );
        for (id, u, h, valid) in [
            ("id", "owner", &hash, true),
            ("other", "owner", &hash, false),
            ("id", "other", &hash, false),
            ("id", "owner", &digest("wrong"), false),
        ] {
            assert_eq!(cipher.read(h, Some(&data), id, u).is_some(), valid);
        }
        assert!(Cipher::new(&STANDARD.encode([0u8; 31])).is_none());
    }
}

#[cfg(test)]
#[path = "../../../../parity/signatures.rs"]
mod parity;
