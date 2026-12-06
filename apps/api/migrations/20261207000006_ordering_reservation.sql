-- Ordering keeps a reference (identity only, no cross-context FK) to the inventory hold backing the order.
ALTER TABLE ordering.orders ADD COLUMN reservation_id UUID;
ALTER TABLE ordering.orders ADD COLUMN closed_at TIMESTAMPTZ;
ALTER TABLE ordering.orders ADD COLUMN close_reason TEXT;
