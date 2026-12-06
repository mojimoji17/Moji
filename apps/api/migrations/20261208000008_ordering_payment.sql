-- Ordering side of payment: the payment window keeps price + stock while the buyer is at the gateway.
ALTER TABLE ordering.orders DROP CONSTRAINT IF EXISTS orders_status_check;
ALTER TABLE ordering.orders ADD CONSTRAINT orders_status_check
    CHECK (status IN ('PRICE_LOCKED','PAYMENT_PENDING','PAID','REFUND_PENDING','FULFILLMENT_PROCESSING',
                      'SHIPPED','DELIVERED','DISPUTED','CANCELLED','PRICE_LOCK_EXPIRED'));
ALTER TABLE ordering.orders ADD COLUMN payment_window_ends_at TIMESTAMPTZ;
ALTER TABLE ordering.orders ADD COLUMN paid_at TIMESTAMPTZ;
ALTER TABLE ordering.orders ADD COLUMN payment_ref UUID;
CREATE INDEX orders_payment_window_idx ON ordering.orders (payment_window_ends_at) WHERE status = 'PAYMENT_PENDING';
