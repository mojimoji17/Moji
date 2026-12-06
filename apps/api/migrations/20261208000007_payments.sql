-- Payments bounded context: one row per gateway session (authority). Owns only the `payments` schema;
-- references orders by identity only. ADR-0006.
CREATE SCHEMA IF NOT EXISTS payments;

CREATE TABLE payments.attempts (
    id                UUID PRIMARY KEY,
    order_id          UUID        NOT NULL,
    customer_id       UUID,
    provider          TEXT        NOT NULL,
    authority         TEXT        NOT NULL,
    amount_rials      BIGINT      NOT NULL CHECK (amount_rials > 0),
    status            TEXT        NOT NULL CHECK (status IN (
                          'PENDING',          -- buyer sent to the gateway
                          'VERIFYING',        -- verify outcome unknown (gateway unreachable); reconciler retries
                          'CAPTURED',         -- verified and settled against the order
                          'REFUND_REQUIRED',  -- verified, but the order could not take it (reversal attempted)
                          'NOT_VERIFIED',     -- deliberately not verified: the bank returns unverified funds
                          'FAILED',           -- gateway says not paid
                          'EXPIRED')),        -- no definitive answer before the settlement deadline
    redirect_url      TEXT        NOT NULL,
    ref_id            TEXT,
    card_pan_masked   TEXT,
    fee_rials         BIGINT,
    provider_code     INT,
    outcome_reason    TEXT,
    window_ends_at    TIMESTAMPTZ NOT NULL,
    settle_deadline   TIMESTAMPTZ NOT NULL CHECK (settle_deadline >= window_ends_at),
    next_check_at     TIMESTAMPTZ NOT NULL,
    check_count       INT         NOT NULL DEFAULT 0,
    reversed_at       TIMESTAMPTZ,
    reversal_error    TEXT,
    created_at        TIMESTAMPTZ NOT NULL,
    updated_at        TIMESTAMPTZ NOT NULL,
    completed_at      TIMESTAMPTZ,
    version           BIGINT      NOT NULL DEFAULT 1,
    UNIQUE (provider, authority),
    CHECK ((status IN ('PENDING','VERIFYING')) = (completed_at IS NULL)),
    CHECK (status NOT IN ('CAPTURED','REFUND_REQUIRED') OR ref_id IS NOT NULL)
);
CREATE INDEX attempts_order_idx ON payments.attempts (order_id, created_at);
CREATE INDEX attempts_due_idx ON payments.attempts (next_check_at) WHERE status IN ('PENDING','VERIFYING');
-- Database-level guarantee: an order is paid by at most one captured attempt.
CREATE UNIQUE INDEX attempts_one_capture_per_order ON payments.attempts (order_id) WHERE status = 'CAPTURED';
