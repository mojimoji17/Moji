-- =========================================================================
-- 6. PROJECT COMMERCE BOUNDED CONTEXT (Phase 2)
-- =========================================================================

CREATE TABLE IF NOT EXISTS projects (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    customer_id UUID,
    title VARCHAR(255) NOT NULL,
    description TEXT,
    category VARCHAR(64) NOT NULL,
    total_target_budget_tomans BIGINT NOT NULL,
    spent_budget_tomans BIGINT NOT NULL DEFAULT 0,
    status VARCHAR(32) NOT NULL DEFAULT 'PLANNING',
    completion_percentage NUMERIC(5, 2) NOT NULL DEFAULT 0.0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_projects_customer ON projects(customer_id);
CREATE INDEX IF NOT EXISTS idx_projects_status ON projects(status);

CREATE TABLE IF NOT EXISTS project_stages (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    project_id UUID NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    stage_order INT NOT NULL,
    title VARCHAR(255) NOT NULL,
    target_completion_days INT NOT NULL DEFAULT 30,
    allocated_budget_tomans BIGINT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_project_stages_order ON project_stages(project_id, stage_order);

CREATE TABLE IF NOT EXISTS project_items (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    stage_id UUID NOT NULL REFERENCES project_stages(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    description TEXT,
    estimated_cost_tomans BIGINT NOT NULL,
    priority VARCHAR(32) NOT NULL DEFAULT 'ESSENTIAL',
    is_purchased BOOLEAN NOT NULL DEFAULT FALSE,
    inflation_risk VARCHAR(32) NOT NULL DEFAULT 'MEDIUM',
    purchase_priority_reason TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_project_items_stage ON project_items(stage_id);

-- =========================================================================
-- 7. SELLER INGESTION & NORMALIZATION PIPELINE
-- =========================================================================

CREATE TABLE IF NOT EXISTS seller_ingestion_batches (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    seller_id UUID NOT NULL REFERENCES sellers(id) ON DELETE CASCADE,
    source_type VARCHAR(64) NOT NULL,
    raw_payload_text TEXT NOT NULL,
    total_lines INT NOT NULL DEFAULT 0,
    success_lines INT NOT NULL DEFAULT 0,
    processed_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS normalized_catalog_items (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    batch_id UUID NOT NULL REFERENCES seller_ingestion_batches(id) ON DELETE CASCADE,
    raw_line TEXT NOT NULL,
    standardized_title VARCHAR(255) NOT NULL,
    category VARCHAR(64) NOT NULL,
    price_tomans BIGINT NOT NULL,
    stock_quantity INT NOT NULL DEFAULT 0,
    warranty_provider VARCHAR(255),
    confidence_score NUMERIC(4, 2) NOT NULL DEFAULT 0.0,
    validation_warnings JSONB NOT NULL DEFAULT '[]'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_normalized_items_batch ON normalized_catalog_items(batch_id);

-- =========================================================================
-- 8. ESCROW & INDEPENDENT INSTALLMENT PAYMENTS
-- =========================================================================

CREATE TABLE IF NOT EXISTS escrow_accounts (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    order_id UUID NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
    buyer_phone VARCHAR(32) NOT NULL,
    seller_id UUID NOT NULL REFERENCES sellers(id) ON DELETE CASCADE,
    locked_amount_tomans BIGINT NOT NULL,
    status VARCHAR(32) NOT NULL DEFAULT 'FUNDS_HELD_IN_ESCROW',
    inspection_deadline_hours INT NOT NULL DEFAULT 48,
    inspection_expires_at TIMESTAMPTZ NOT NULL,
    idempotency_key VARCHAR(255) NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_escrow_order ON escrow_accounts(order_id);
CREATE INDEX IF NOT EXISTS idx_escrow_status ON escrow_accounts(status);
