# ADR-0004: Identity and access — phone OTP + passkeys, first-party tokens, BFF sessions

- Status: Accepted
- Date: 2026-12-04
- Release: v3.7.0

## Context

Catalog writes were public and orders trusted a phone number in the request body. Nothing could be deployed.
Iranian buyers identify by mobile number; foreign identity providers (Google, Apple, Auth0) are unreliable or
unavailable under sanctions and filtering, and SMS one-time codes are the norm buyers already trust.

## Decision

1. **Identity is a bounded context in the modular monolith** (`identity` schema, own repository, events through the
   outbox). Other domains see only a verified `Principal` (user id, roles, seller ids, auth methods).
2. **Phone is the account key.** Sign-in by SMS one-time code; the first successful verification creates a `buyer`.
   Codes: 6 digits, 120 s, single-use, stored as HMAC-SHA256 with a server pepper, compared in constant time,
   challenge locked after 5 wrong attempts, per-phone cooldown and hourly cap (429 + `Retry-After`).
   Persian/Arabic digits and `+98`/`0098` forms are normalised.
3. **Passkeys (WebAuthn) as the phishing-resistant upgrade.** Discoverable credentials (resident key required),
   username-less sign-in and browser autofill (conditional UI). Ceremony state is persisted single-use with a 5-minute
   expiry, so any API replica can finish a ceremony.
4. **First-party tokens, OAuth 2.1-shaped.** Access: EdDSA (Ed25519) JWT, 10 min, `iss`/`aud`/`exp` validated, `alg`
   pinned (rejects `none` and HMAC confusion), public keys at `/.well-known/jwks.json` with overlap during rotation.
   Refresh: opaque random token, only its SHA-256 stored, rotated on every use; presenting a rotated token again
   revokes the whole family and emits `identity.refresh_token_reuse_detected.v1` — except within a 10 s grace window
   that absorbs parallel requests from one browser.
5. **Roles: buyer / seller / admin, with seller scoping.** A seller acts only for seller ids it is a member of. Admin
   is bootstrapped once from `BOOTSTRAP_ADMIN_PHONE`; later grants are admin-only API calls and emit events.
   Role changes reach a user on their next refresh (≤ access-token TTL).
6. **Authorization lives in application services, not handlers** (policy helpers in `identity::policy`). Orders carry
   `customer_id`; reading another customer's order returns 404 (no existence oracle). Idempotency keys are scoped
   per customer, closing a v3.6 leak where one user's key could replay another user's order response.
7. **Browsers never hold tokens (BFF).** Next.js route handlers keep tokens in `__Host-` httpOnly, Secure,
   SameSite=Lax cookies, attach the bearer server-side, refresh transparently (single-flight per process), and reject
   cookie-authenticated mutations whose `Origin` is not the site itself (CSRF). Token endpoints are not reachable
   through the generic proxy.
8. **Production fails fast**: no `log` SMS adapter, no ephemeral keys or pepper, HTTPS WebAuthn origin, explicit CORS.

## Alternatives rejected

- **External IdP (Keycloak, Ory, Zitadel) now**: one more stateful system to run and secure before there is a second
  client to share identity with. Token shapes and JWKS are standard, so moving the issuer out later is a swap, not a
  rewrite (Strangler).
- **Full OIDC authorization server now**: no third-party clients exist yet; the BFF is the only client. Adding
  authorization-code + PKCE endpoints becomes worthwhile with the seller mobile app or partner integrations.
- **Tokens in localStorage / readable cookies**: one XSS away from account takeover.
- **Password accounts**: weaker than OTP + passkeys for this audience and a support burden.

## Consequences

- An SMS provider adapter is required before production (only the dev `log` adapter exists).
- Revocation is effective at refresh; an already-issued access token lives ≤ 10 minutes.
- The single-flight refresh is per Node process; across replicas the API grace window covers the race.

## Verification

`apps/api/tests/identity_tests.rs` (real PostgreSQL + NATS): OTP sign-up once, lockout, rate limits, rotation and reuse
revocation, grace window, logout, catalog role/seller enforcement, admin bootstrap and grants, per-customer
idempotency, closed phase-2 routes, and a full passkey registration + sign-in ceremony with a software authenticator.
