use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Buyer,
    Seller,
    Admin,
}

impl Role {
    pub fn as_str(&self) -> &'static str {
        match self {
            Role::Buyer => "buyer",
            Role::Seller => "seller",
            Role::Admin => "admin",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "buyer" => Some(Role::Buyer),
            "seller" => Some(Role::Seller),
            "admin" => Some(Role::Admin),
            _ => None,
        }
    }
}

/// Authentication method references (RFC 8176).
pub const AMR_OTP: &str = "otp";
pub const AMR_PASSKEY: &str = "hwk";

/// The authenticated caller, reconstructed from a verified access token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Principal {
    pub user_id: Uuid,
    pub roles: Vec<Role>,
    pub seller_ids: Vec<Uuid>,
    pub amr: Vec<String>,
    pub session_id: Uuid,
}

impl Principal {
    pub fn has_role(&self, role: Role) -> bool {
        self.roles.contains(&role)
    }

    pub fn is_admin(&self) -> bool {
        self.has_role(Role::Admin)
    }

    pub fn acts_for_seller(&self, seller_id: Uuid) -> bool {
        self.has_role(Role::Seller) && self.seller_ids.contains(&seller_id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartOtpCommand {
    pub phone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OtpChallengeResponse {
    pub challenge_id: Uuid,
    pub expires_in_seconds: i64,
    pub resend_after_seconds: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyOtpCommand {
    pub challenge_id: Uuid,
    pub phone: String,
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshCommand {
    pub refresh_token: String,
}

/// OAuth 2.1-shaped token response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: i64,
    pub refresh_token: String,
    pub refresh_expires_in: i64,
    pub user: UserProfile,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UserProfile {
    pub id: Uuid,
    pub phone: String,
    pub display_name: Option<String>,
    pub roles: Vec<Role>,
    pub seller_ids: Vec<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasskeySummary {
    pub id: Uuid,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CeremonyOptions<T> {
    pub ceremony_id: Uuid,
    pub options: T,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinishPasskeyRegistration {
    pub ceremony_id: Uuid,
    pub name: Option<String>,
    pub credential: webauthn_rs::prelude::RegisterPublicKeyCredential,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinishPasskeyAuthentication {
    pub ceremony_id: Uuid,
    pub credential: webauthn_rs::prelude::PublicKeyCredential,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrantRoleCommand {
    pub role: Role,
    /// Required when granting `seller`: the seller account the user may act for.
    pub seller_id: Option<Uuid>,
}

// ---- Event payloads (subject: commerce.identity.<event>.v1) ----

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRegisteredV1 {
    pub user_id: Uuid,
    pub registered_at: DateTime<Utc>,
    pub method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleGrantedV1 {
    pub user_id: Uuid,
    pub role: Role,
    pub seller_id: Option<Uuid>,
    pub granted_by: Option<Uuid>,
    pub granted_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleRevokedV1 {
    pub user_id: Uuid,
    pub role: Role,
    pub revoked_by: Uuid,
    pub revoked_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasskeyRegisteredV1 {
    pub user_id: Uuid,
    pub passkey_id: Uuid,
    pub registered_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshTokenReuseDetectedV1 {
    pub user_id: Uuid,
    pub family_id: Uuid,
    pub detected_at: DateTime<Utc>,
}
