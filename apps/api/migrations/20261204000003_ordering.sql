-- Ordering bounded context. Lines snapshot the quoted price at lock time (immutable).
CREATE SCHEMA IF NOT EXISTS ordering;

CREATE TABLE ordering.orders (
    id                     UUID PRIMARY KEY,
    customer_phone         TEXT        NOT NULL CHECK (customer_phone ~ '^09[0-9]{9}$'),
    shipping_province      TEXT        NOT NULL,
    shipping_city          TEXT        NOT NULL,
    delivery_address       TEXT        NOT NULL,
    status                 TEXT        NOT NULL
                           CHECK (status IN ('PRICE_LOCKED','PAYMENT_PENDING','PAID','FULFILLMENT_PROCESSING',
                                             'SHIPPED','DELIVERED','DISPUTED','CANCELLED','PRICE_LOCK_EXPIRED')),
    subtotal_tomans        BIGINT      NOT NULL CHECK (subtotal_tomans > 0),
    total_tomans           BIGINT      NOT NULL CHECK (total_tomans > 0),
    price_locked_at        TIMESTAMPTZ NOT NULL,
    price_lock_expires_at  TIMESTAMPTZ NOT NULL CHECK (price_lock_expires_at > price_locked_at),
    idempotency_key        TEXT        NOT NULL UNIQUE,
    version                BIGINT      NOT NULL DEFAULT 1,
    created_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX orders_phone_created_idx ON ordering.orders (customer_phone, created_at DESC, id);
CREATE INDEX orders_lock_expiry_idx ON ordering.orders (price_lock_expires_at) WHERE status = 'PRICE_LOCKED';

-- offer_id/product_id/seller_id reference other domains by identity only.
CREATE TABLE ordering.order_lines (
    order_id            UUID   NOT NULL REFERENCES ordering.orders(id),
    line_no             INT    NOT NULL CHECK (line_no > 0),
    offer_id            UUID   NOT NULL,
    product_id          UUID   NOT NULL,
    seller_id           UUID   NOT NULL,
    title_snapshot      TEXT   NOT NULL,
    unit_price_tomans   BIGINT NOT NULL CHECK (unit_price_tomans > 0),
    quantity            INT    NOT NULL CHECK (quantity BETWEEN 1 AND 100),
    line_total_tomans   BIGINT NOT NULL CHECK (line_total_tomans = unit_price_tomans * quantity),
    PRIMARY KEY (order_id, line_no)
);
