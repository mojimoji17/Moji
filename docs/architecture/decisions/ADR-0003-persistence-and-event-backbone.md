# ADR-0003: Persistence & Event Backbone (PostgreSQL schema-per-context, Transactional Outbox → NATS JetStream)

- Status: Accepted
- Date: 2026-12-04
- Release: v3.6.0

## Context
Phases 1–2 ran on in-memory services. Orders were created with a hard-coded total and the outbox worker published nothing.
The platform's competitive edge (price freshness, behavioural trust) depends on durable, auditable state and reliable events.

## Decision
1. **PostgreSQL, one schema per bounded context** (`platform`, `catalog`, `ordering`). No cross-schema foreign keys; other
   domains are referenced by id only. Versioned SQLx migrations live in `apps/api/migrations` and run at startup.
2. **Domain-specific repositories** (no generic repository). Runtime-checked SQLx queries with prepared-statement cache.
3. **Contracts between domains**: Ordering prices orders through `catalog::contract::PriceBook`; it never reads catalog tables.
   Clients never send prices.
4. **Idempotency in the database**: `(scope, key)` is claimed inside the business transaction; concurrent duplicates block on
   the primary key and then replay the stored response. Reused key with a different body ⇒ 422.
5. **Transactional Outbox**: every important state change inserts a versioned event in the same transaction.
   A relay (`FOR UPDATE SKIP LOCKED`, safe with many replicas) publishes to JetStream stream `COMMERCE_EVENTS` with
   `Nats-Msg-Id = event id` (broker de-dup), exponential backoff, and `DEAD_LETTER` after N attempts.
6. **Event schemas** are JSON Schema files in `contracts/events`, subject `commerce.<context>.<event>.v<n>`.
7. **Fail fast**: `DATABASE_URL` and `NATS_URL` are mandatory; no silent in-memory fallback. `/healthz` = liveness,
   `/readyz` = PostgreSQL + NATS. Graceful shutdown on SIGTERM.

## Consequences
- Orders are now real, priced from the catalog and immutable once price-locked.
- A concurrency test exposed pool starvation when calling another domain while holding a transaction; the rule is now:
  **never call another domain's contract while holding a transaction** (quotes are fetched before the transaction).
- Stock is checked at quote time but not yet *reserved*; reservation belongs to the Inventory context (next slice).
- Catalog write endpoints are not yet authenticated; Identity (OIDC + roles) is a prerequisite before public deployment.
- Projects, seller ingestion, payments/escrow remain in-memory until migrated slice by slice (Strangler pattern).

## Verification
- `cargo test -p commerce-api --features integration` against real PostgreSQL 17 and NATS 2.10: idempotent replay,
  key/body mismatch, 10 concurrent duplicates ⇒ 1 order, full rollback on failure, price versioning, keyset pagination,
  HTTP contract, and relay delivery to JetStream.
