-- Platform schema: cross-cutting architectural invariants (no business data).
-- Owned by: shared kernel. Domains write here ONLY inside their own transaction.
CREATE SCHEMA IF NOT EXISTS platform;

-- Transactional Outbox: every important state change emits an event in the SAME transaction.
CREATE TABLE platform.outbox_events (
    id              UUID PRIMARY KEY,
    aggregate_type  TEXT        NOT NULL,
    aggregate_id    UUID        NOT NULL,
    event_type      TEXT        NOT NULL,
    schema_version  INT         NOT NULL CHECK (schema_version > 0),
    subject         TEXT        NOT NULL,
    payload         JSONB       NOT NULL,
    status          TEXT        NOT NULL DEFAULT 'PENDING'
                    CHECK (status IN ('PENDING', 'PUBLISHED', 'DEAD_LETTER')),
    attempts        INT         NOT NULL DEFAULT 0,
    next_attempt_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_error      TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    published_at    TIMESTAMPTZ
);
-- Partial index keeps the relay's hot query tiny regardless of history size.
CREATE INDEX outbox_pending_idx ON platform.outbox_events (next_attempt_at, created_at)
    WHERE status = 'PENDING';
CREATE INDEX outbox_aggregate_idx ON platform.outbox_events (aggregate_type, aggregate_id);

-- Idempotency: (scope, key) is claimed inside the business transaction.
-- A concurrent duplicate blocks on the PK until the first commits, then replays its response.
CREATE TABLE platform.idempotency_keys (
    scope               TEXT        NOT NULL,
    idempotency_key     TEXT        NOT NULL CHECK (length(idempotency_key) BETWEEN 8 AND 255),
    request_fingerprint TEXT        NOT NULL,
    response_status     INT,
    response_body       JSONB,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at          TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (scope, idempotency_key)
);
CREATE INDEX idempotency_expires_idx ON platform.idempotency_keys (expires_at);

-- Inbox: consumers record processed message ids for exactly-once effects.
CREATE TABLE platform.inbox_processed_messages (
    consumer     TEXT        NOT NULL,
    message_id   UUID        NOT NULL,
    processed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (consumer, message_id)
);
