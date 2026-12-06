-- Inventory bounded context. Owns on-hand stock, active holds (reservations) and their lifecycle.
-- Strangler step: stock moves out of catalog.offers into inventory.stock_levels (single source of truth).
-- Other domains reach this data ONLY through domains::inventory::contract.
CREATE SCHEMA IF NOT EXISTS inventory;

-- on_hand  = what the seller declares is physically available.
-- reserved = sum of quantities in HELD reservations (maintained transactionally with the holds).
-- reserved may exceed on_hand when a seller lowers stock below active holds (sold offline / via social channels);
-- that is recorded as a shortfall event instead of being rejected, because refusing the seller's truth
-- would only make our data staler. New holds always require on_hand - reserved >= quantity.
CREATE TABLE inventory.stock_levels (
    offer_id    UUID        PRIMARY KEY,
    on_hand     INT         NOT NULL CHECK (on_hand >= 0),
    reserved    INT         NOT NULL DEFAULT 0 CHECK (reserved >= 0),
    version     BIGINT      NOT NULL DEFAULT 1,
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO inventory.stock_levels (offer_id, on_hand, updated_at)
SELECT id, stock_quantity, updated_at FROM catalog.offers;

ALTER TABLE catalog.offers DROP COLUMN stock_quantity;

-- holder_ref identifies the owner of the hold by reference only (e.g. 'ordering.order:<uuid>').
CREATE TABLE inventory.reservations (
    id            UUID        PRIMARY KEY,
    holder_ref    TEXT        NOT NULL UNIQUE CHECK (length(holder_ref) BETWEEN 3 AND 128),
    status        TEXT        NOT NULL CHECK (status IN ('HELD','COMMITTED','RELEASED','EXPIRED')),
    expires_at    TIMESTAMPTZ NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    closed_at     TIMESTAMPTZ,
    close_reason  TEXT,
    CHECK ((status = 'HELD') = (closed_at IS NULL))
);
CREATE INDEX reservations_due_idx ON inventory.reservations (expires_at) WHERE status = 'HELD';

CREATE TABLE inventory.reservation_lines (
    reservation_id  UUID NOT NULL REFERENCES inventory.reservations(id),
    offer_id        UUID NOT NULL REFERENCES inventory.stock_levels(offer_id),
    quantity        INT  NOT NULL CHECK (quantity > 0),
    PRIMARY KEY (reservation_id, offer_id)
);
