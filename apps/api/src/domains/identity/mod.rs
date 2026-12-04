//! Identity bounded context: who the caller is and what they may do.
//!
//! * Login = phone OTP (bootstrap + recovery) or passkey (WebAuthn, phishing-resistant).
//! * Access token: short-lived EdDSA JWT verified locally by every module (no DB hit per request).
//! * Refresh token: opaque, hashed at rest, rotated on every use with family-wide reuse detection.
//! * Authorization: roles (buyer / seller / admin) + seller memberships, enforced in application services.
pub mod auth;
pub mod handler;
pub mod model;
pub mod otp;
pub mod policy;
pub mod repository;
pub mod service;
pub mod tokens;
