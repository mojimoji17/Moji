-- Identity bounded context: people, roles, seller authorizations, OTP challenges, passkeys and sessions.
-- Other domains reference identity.users(id) by value only (no cross-schema foreign keys).
CREATE SCHEMA IF NOT EXISTS identity;

CREATE TABLE identity.users (
    id                 UUID PRIMARY KEY,
    phone              TEXT        NOT NULL UNIQUE CHECK (phone ~ '^09[0-9]{9}$'),
    display_name       TEXT        CHECK (display_name IS NULL OR length(display_name) BETWEEN 2 AND 80),
    status             TEXT        NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE','SUSPENDED')),
    phone_verified_at  TIMESTAMPTZ NOT NULL,
    version            BIGINT      NOT NULL DEFAULT 1,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE identity.user_roles (
    user_id     UUID        NOT NULL REFERENCES identity.users(id),
    role        TEXT        NOT NULL CHECK (role IN ('buyer','seller','admin')),
    granted_by  UUID,
    granted_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, role)
);
CREATE INDEX user_roles_admin_idx ON identity.user_roles (role) WHERE role = 'admin';

-- Which seller accounts a user may act for. seller_id references the Seller domain by identity only.
CREATE TABLE identity.seller_memberships (
    user_id     UUID        NOT NULL REFERENCES identity.users(id),
    seller_id   UUID        NOT NULL,
    granted_by  UUID,
    granted_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, seller_id)
);

-- One-time codes. Only an HMAC of the code is stored; attempts are capped per challenge.
CREATE TABLE identity.otp_challenges (
    id            UUID PRIMARY KEY,
    phone         TEXT        NOT NULL CHECK (phone ~ '^09[0-9]{9}$'),
    code_hash     BYTEA       NOT NULL,
    attempts      INT         NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    max_attempts  INT         NOT NULL CHECK (max_attempts > 0),
    expires_at    TIMESTAMPTZ NOT NULL,
    consumed_at   TIMESTAMPTZ,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX otp_challenges_phone_idx ON identity.otp_challenges (phone, created_at DESC);

CREATE TABLE identity.passkeys (
    id             UUID PRIMARY KEY,
    user_id        UUID        NOT NULL REFERENCES identity.users(id),
    credential_id  BYTEA       NOT NULL UNIQUE,
    passkey        JSONB       NOT NULL,
    name           TEXT        NOT NULL CHECK (length(name) BETWEEN 1 AND 64),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_used_at   TIMESTAMPTZ
);
CREATE INDEX passkeys_user_idx ON identity.passkeys (user_id);

-- Server-side WebAuthn ceremony state; single use (deleted on consumption), short-lived.
CREATE TABLE identity.webauthn_ceremonies (
    id          UUID PRIMARY KEY,
    user_id     UUID,
    kind        TEXT        NOT NULL CHECK (kind IN ('REGISTRATION','AUTHENTICATION')),
    state       JSONB       NOT NULL,
    expires_at  TIMESTAMPTZ NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX webauthn_ceremonies_expiry_idx ON identity.webauthn_ceremonies (expires_at);

-- Opaque refresh tokens, stored as SHA-256. Rotation: each use replaces the token within its family;
-- presenting an already-rotated token revokes the whole family (theft detection).
CREATE TABLE identity.refresh_tokens (
    id              UUID PRIMARY KEY,
    family_id       UUID        NOT NULL,
    user_id         UUID        NOT NULL REFERENCES identity.users(id),
    token_hash      BYTEA       NOT NULL UNIQUE,
    amr             TEXT[]      NOT NULL,
    expires_at      TIMESTAMPTZ NOT NULL,
    replaced_by     UUID,
    rotated_at      TIMESTAMPTZ,
    revoked_at      TIMESTAMPTZ,
    revoke_reason   TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX refresh_tokens_family_idx ON identity.refresh_tokens (family_id);
CREATE INDEX refresh_tokens_user_idx ON identity.refresh_tokens (user_id) WHERE revoked_at IS NULL;

-- Ordering: orders now belong to an authenticated customer, and idempotency keys are scoped per customer
-- so one customer can never replay (and read) another customer's response.
ALTER TABLE ordering.orders ADD COLUMN customer_id UUID;
ALTER TABLE ordering.orders DROP CONSTRAINT orders_idempotency_key_key;
CREATE UNIQUE INDEX orders_customer_idempotency_idx ON ordering.orders (customer_id, idempotency_key);
CREATE INDEX orders_customer_created_idx ON ordering.orders (customer_id, created_at DESC, id);
