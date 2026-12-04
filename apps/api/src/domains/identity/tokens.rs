//! Access-token issuing/verification (EdDSA / Ed25519 JWT) and opaque refresh-token primitives.
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use chrono::Utc;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation};
use rand::RngCore;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use uuid::Uuid;

use super::model::{Principal, Role};
use crate::error::AppError;

pub const REFRESH_TOKEN_PREFIX: &str = "rt_";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AccessClaims {
    pub iss: String,
    pub aud: String,
    pub sub: Uuid,
    pub iat: i64,
    pub nbf: i64,
    pub exp: i64,
    pub jti: Uuid,
    pub sid: Uuid,
    pub roles: Vec<Role>,
    pub sellers: Vec<Uuid>,
    pub amr: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum KeyError {
    #[error("signing key must be an Ed25519 PKCS#8 PEM ('-----BEGIN PRIVATE KEY-----')")]
    InvalidPem,
    #[error("signing key is not a valid Ed25519 key")]
    InvalidKey,
    #[error("verification key '{0}' is invalid; expected '<kid>:<base64url-x>'")]
    InvalidVerifyKey(String),
}

/// Ed25519 key material for one `kid`.
pub struct SigningKey {
    pub kid: String,
    pkcs8_der: Vec<u8>,
    public_key: Vec<u8>,
}

impl SigningKey {
    pub fn from_pkcs8_pem(kid: &str, pem: &str) -> Result<Self, KeyError> {
        let body: String = pem
            .lines()
            .map(str::trim)
            .filter(|l| !l.starts_with("-----") && !l.is_empty())
            .collect();
        if !pem.contains("BEGIN PRIVATE KEY") {
            return Err(KeyError::InvalidPem);
        }
        let der = STANDARD.decode(body).map_err(|_| KeyError::InvalidPem)?;
        Self::from_pkcs8_der(kid, der)
    }

    pub fn from_pkcs8_der(kid: &str, der: Vec<u8>) -> Result<Self, KeyError> {
        let pair = Ed25519KeyPair::from_pkcs8_maybe_unchecked(&der).map_err(|_| KeyError::InvalidKey)?;
        Ok(Self { kid: kid.to_string(), public_key: pair.public_key().as_ref().to_vec(), pkcs8_der: der })
    }

    /// Generates a fresh key (used by `commerce-api gen-signing-key` and tests).
    pub fn generate(kid: &str) -> Self {
        let rng = ring::rand::SystemRandom::new();
        let der = Ed25519KeyPair::generate_pkcs8(&rng).expect("system RNG available").as_ref().to_vec();
        Self::from_pkcs8_der(kid, der).expect("freshly generated key is valid")
    }

    pub fn to_pkcs8_pem(&self) -> String {
        format!("-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n", STANDARD.encode(&self.pkcs8_der))
    }

    pub fn public_x(&self) -> String {
        URL_SAFE_NO_PAD.encode(&self.public_key)
    }
}

/// Signs access tokens with the active key; verifies with the active key plus any previous keys
/// still inside their rotation window (published together in the JWKS).
pub struct TokenService {
    issuer: String,
    audience: String,
    access_ttl_secs: i64,
    active_kid: String,
    encoding: EncodingKey,
    decoding: HashMap<String, DecodingKey>,
    jwks: serde_json::Value,
}

impl TokenService {
    pub fn new(
        issuer: &str,
        audience: &str,
        access_ttl_secs: i64,
        active: &SigningKey,
        previous_public_keys: &[(String, String)],
    ) -> Result<Self, KeyError> {
        let mut decoding = HashMap::new();
        let mut keys = Vec::new();
        let mut add = |kid: &str, x: &str| -> Result<(), KeyError> {
            let key = DecodingKey::from_ed_components(x).map_err(|_| KeyError::InvalidVerifyKey(kid.to_string()))?;
            decoding.insert(kid.to_string(), key);
            keys.push(serde_json::json!({ "kty": "OKP", "crv": "Ed25519", "alg": "EdDSA", "use": "sig", "kid": kid, "x": x }));
            Ok(())
        };
        add(&active.kid, &active.public_x())?;
        for (kid, x) in previous_public_keys {
            add(kid, x)?;
        }
        Ok(Self {
            issuer: issuer.to_string(),
            audience: audience.to_string(),
            access_ttl_secs,
            active_kid: active.kid.clone(),
            encoding: EncodingKey::from_ed_der(&active.pkcs8_der),
            decoding,
            jwks: serde_json::json!({ "keys": keys }),
        })
    }

    pub fn access_ttl_secs(&self) -> i64 {
        self.access_ttl_secs
    }

    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    pub fn jwks(&self) -> &serde_json::Value {
        &self.jwks
    }

    pub fn issue(&self, user_id: Uuid, session_id: Uuid, roles: &[Role], sellers: &[Uuid], amr: &[String]) -> Result<String, AppError> {
        let now = Utc::now().timestamp();
        let claims = AccessClaims {
            iss: self.issuer.clone(),
            aud: self.audience.clone(),
            sub: user_id,
            iat: now,
            nbf: now,
            exp: now + self.access_ttl_secs,
            jti: Uuid::new_v4(),
            sid: session_id,
            roles: roles.to_vec(),
            sellers: sellers.to_vec(),
            amr: amr.to_vec(),
        };
        let mut header = Header::new(Algorithm::EdDSA);
        header.kid = Some(self.active_kid.clone());
        header.typ = Some("at+jwt".into()); // RFC 9068
        jsonwebtoken::encode(&header, &claims, &self.encoding).map_err(|e| {
            tracing::error!(error = %e, "failed to sign access token");
            AppError::Internal
        })
    }

    /// Verifies signature (pinned to EdDSA, kid-selected), issuer, audience, exp and nbf.
    pub fn verify(&self, token: &str) -> Result<Principal, AppError> {
        let invalid = || AppError::Unauthorized("توکن دسترسی نامعتبر یا منقضی است".into());
        let header = jsonwebtoken::decode_header(token).map_err(|_| invalid())?;
        if header.alg != Algorithm::EdDSA {
            return Err(invalid());
        }
        let key = header.kid.as_deref().and_then(|kid| self.decoding.get(kid)).ok_or_else(invalid)?;
        let mut validation = Validation::new(Algorithm::EdDSA);
        validation.set_issuer(&[&self.issuer]);
        validation.set_audience(&[&self.audience]);
        validation.set_required_spec_claims(&["exp", "nbf", "iss", "aud", "sub"]);
        validation.validate_nbf = true;
        validation.leeway = 30;
        let data = jsonwebtoken::decode::<AccessClaims>(token, key, &validation).map_err(|_| invalid())?;
        let c = data.claims;
        Ok(Principal { user_id: c.sub, roles: c.roles, seller_ids: c.sellers, amr: c.amr, session_id: c.sid })
    }
}

/// 256-bit random opaque refresh token. Only its SHA-256 is persisted.
pub fn new_refresh_token() -> (String, Vec<u8>) {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let token = format!("{REFRESH_TOKEN_PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes));
    let hash = hash_refresh_token(&token);
    (token, hash)
}

pub fn hash_refresh_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(key: &SigningKey, ttl: i64) -> TokenService {
        TokenService::new("https://auth.test", "commerce-api", ttl, key, &[]).unwrap()
    }

    #[test]
    fn issues_and_verifies_round_trip() {
        let key = SigningKey::generate("k1");
        let svc = service(&key, 600);
        let (user, sid, seller) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let token = svc.issue(user, sid, &[Role::Buyer, Role::Seller], &[seller], &["otp".into()]).unwrap();
        let p = svc.verify(&token).unwrap();
        assert_eq!(p.user_id, user);
        assert_eq!(p.session_id, sid);
        assert!(p.acts_for_seller(seller));
        assert!(!p.is_admin());
    }

    #[test]
    fn rejects_expired_tampered_foreign_and_wrong_audience_tokens() {
        let key = SigningKey::generate("k1");
        let svc = service(&key, -120); // already expired beyond leeway
        let t = svc.issue(Uuid::new_v4(), Uuid::new_v4(), &[Role::Buyer], &[], &[]).unwrap();
        assert!(svc.verify(&t).is_err(), "expired");

        let svc = service(&key, 600);
        let t = svc.issue(Uuid::new_v4(), Uuid::new_v4(), &[Role::Buyer], &[], &[]).unwrap();
        let mut parts: Vec<String> = t.split('.').map(String::from).collect();
        let mut claims: serde_json::Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(&parts[1]).unwrap()).unwrap();
        claims["roles"] = serde_json::json!(["admin"]);
        parts[1] = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap());
        assert!(svc.verify(&parts.join(".")).is_err(), "privilege escalation by tampering");

        let other = service(&SigningKey::generate("k1"), 600);
        assert!(other.verify(&t).is_err(), "signed by a different key with the same kid");

        let other_aud = TokenService::new("https://auth.test", "another-api", 600, &key, &[]).unwrap();
        assert!(other_aud.verify(&t).is_err(), "wrong audience");

        assert!(svc.verify("not-a-jwt").is_err());
    }

    #[test]
    fn rejects_alg_none_and_hmac_confusion() {
        let key = SigningKey::generate("k1");
        let svc = service(&key, 600);
        let h = URL_SAFE_NO_PAD.encode(br#"{"alg":"none","kid":"k1"}"#);
        let c = URL_SAFE_NO_PAD.encode(format!(r#"{{"sub":"{}","exp":9999999999}}"#, Uuid::new_v4()));
        assert!(svc.verify(&format!("{h}.{c}.")).is_err());
        let hs = jsonwebtoken::encode(
            &Header { alg: Algorithm::HS256, kid: Some("k1".into()), ..Default::default() },
            &serde_json::json!({"sub": Uuid::new_v4(), "exp": 9999999999i64}),
            &EncodingKey::from_secret(key.public_x().as_bytes()),
        )
        .unwrap();
        assert!(svc.verify(&hs).is_err());
    }

    #[test]
    fn key_rotation_keeps_previous_tokens_valid() {
        let old = SigningKey::generate("2026-11");
        let token = service(&old, 600).issue(Uuid::new_v4(), Uuid::new_v4(), &[Role::Buyer], &[], &[]).unwrap();
        let new = SigningKey::generate("2026-12");
        let rotated = TokenService::new("https://auth.test", "commerce-api", 600, &new, &[(old.kid.clone(), old.public_x())]).unwrap();
        assert!(rotated.verify(&token).is_ok());
        assert_eq!(rotated.jwks()["keys"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn pem_round_trip_and_refresh_token_shape() {
        let key = SigningKey::generate("k");
        let back = SigningKey::from_pkcs8_pem("k", &key.to_pkcs8_pem()).unwrap();
        assert_eq!(back.public_x(), key.public_x());
        assert!(SigningKey::from_pkcs8_pem("k", "garbage").is_err());

        let (t1, h1) = new_refresh_token();
        let (t2, _) = new_refresh_token();
        assert!(t1.starts_with(REFRESH_TOKEN_PREFIX) && t1 != t2);
        assert_eq!(hash_refresh_token(&t1), h1);
        assert_eq!(h1.len(), 32);
    }
}
