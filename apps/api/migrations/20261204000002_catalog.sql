-- Catalog bounded context. Owns products, seller offers and their price history.
-- Other domains read catalog data ONLY through catalog::contract (PriceBook).
CREATE SCHEMA IF NOT EXISTS catalog;

CREATE TABLE catalog.products (
    id          UUID PRIMARY KEY,
    sku         TEXT        NOT NULL UNIQUE CHECK (length(sku) BETWEEN 1 AND 64),
    title       TEXT        NOT NULL CHECK (length(title) BETWEEN 2 AND 255),
    category    TEXT        NOT NULL CHECK (length(category) BETWEEN 2 AND 64),
    attributes  JSONB       NOT NULL DEFAULT '{}'::jsonb,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- seller_id is a reference to the Seller domain by identity only (no cross-domain FK).
CREATE TABLE catalog.offers (
    id                 UUID PRIMARY KEY,
    product_id         UUID        NOT NULL REFERENCES catalog.products(id),
    seller_id          UUID        NOT NULL,
    price_tomans       BIGINT      NOT NULL CHECK (price_tomans > 0),
    stock_quantity     INT         NOT NULL CHECK (stock_quantity >= 0),
    version            BIGINT      NOT NULL DEFAULT 1,
    price_updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    stock_verified_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (product_id, seller_id)
);
-- Keyset pagination index (created_at, id).
CREATE INDEX offers_keyset_idx ON catalog.offers (created_at, id);

CREATE TABLE catalog.offer_price_history (
    id            BIGSERIAL PRIMARY KEY,
    offer_id      UUID        NOT NULL REFERENCES catalog.offers(id),
    price_tomans  BIGINT      NOT NULL CHECK (price_tomans > 0),
    recorded_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX offer_price_history_idx ON catalog.offer_price_history (offer_id, recorded_at DESC);
