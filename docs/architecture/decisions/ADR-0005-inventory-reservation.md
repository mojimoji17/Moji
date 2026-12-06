# ADR-0005: Inventory reservation — stock held with the order, released on cancel or expiry

- Status: Accepted
- Date: 2026-12-07
- Release: v3.8.0

## Context

Orders were priced and price-locked for 30 minutes, but stock was only *checked*, never *held*. Two buyers could
both pass the check for the last unit; the second would only discover the problem at payment or delivery. In the
Iranian market this is the single most damaging trust failure ("موجود بود، پول دادم، گفتند تمام شده"). Sellers
also sell the same units on Instagram/Telegram and in their shops, so declared stock changes under us at any time.

## Decision

1. **Inventory is its own bounded context** (`inventory` schema). Strangler step: on-hand stock moves from
   `catalog.offers.stock_quantity` into `inventory.stock_levels` (backfilled in the migration, then the catalog column
   is dropped). Catalog keeps price and freshness; it declares stock and reads availability only through
   `inventory::contract`.
2. **A hold commits in the same transaction as the fact that needs it.** The contract's write ports take the caller's
   `PgConnection` and touch only `inventory.*`. Order + hold + idempotency record + outbox events commit or vanish
   together; cancel/expiry + release likewise. Consequences: no compensation code, no orphaned holds, no double
   holds on retries (duplicates are already serialized by the idempotency claim), and no extra pool connection held
   while waiting on another domain.
3. **Oversell is impossible by construction.** A hold is a conditional update
   `reserved = reserved + q WHERE on_hand - reserved >= q`; the row lock serializes competing buyers. Multi-line holds
   lock rows in offer-id order (one global lock order), so opposite-order baskets cannot deadlock. All lines or none.
4. **Lifecycle:** `HELD → COMMITTED` (payment capture; idempotent; refuses if on-hand no longer covers it),
   `HELD → RELEASED` (customer/admin cancel), `HELD → EXPIRED` (price lock elapsed). Each transition emits an
   `inventory.*` event through the outbox. The hold expires with the price lock: a buyer never holds stock at a price
   we no longer honour, and never holds a price without stock.
5. **Expiry is swept, twice.** Ordering expires its own elapsed orders and releases each hold in the same
   transaction (`ordering.order_price_lock_expired`). Inventory then sweeps any hold still HELD 120 s after its
   deadline (backstop for future hold owners). Both sweeps take one row per transaction with `FOR UPDATE SKIP LOCKED`,
   so any number of replicas can run them.
6. **The seller's truth is accepted, not refused.** A seller may declare fewer units than buyers already hold (sold
   offline). We record it, block new holds, emit `inventory.stock_shortfall_detected` (shortfall = reserved − on-hand)
   for Trust scoring and operations, and capture will refuse to take stock that does not exist. Rejecting the update
   would only make our data staler.
7. **Buyer surface:** offers expose `stock_quantity`, `reserved_quantity`, `available_quantity`;
   `POST /api/v1/orders/{id}/cancel` (owner/admin, idempotent) frees stock immediately.

## Alternatives rejected

- **Reserve in a separate transaction + compensate on failure.** Needs TTL holds keyed by retry identity and
  release-on-failure logic; a crash between steps strands stock until TTL. More code, weaker guarantees.
- **Saga with async reservation (order PENDING until an event confirms).** Correct for distributed services, but
  makes checkout eventually consistent and slower for no benefit inside one database. This is the documented
  extraction path if Inventory is ever split out on operational evidence: the contract becomes a TTL-hold API and
  Ordering becomes a saga participant; callers keep the same trait.
- **Reject seller stock updates below reserved.** Hides reality and pushes sellers to stop updating.

## Verification

`apps/api/tests/inventory_tests.rs` on PostgreSQL 17: 25 concurrent buyers for 1 unit ⇒ exactly 1 order;
20 opposite-order two-line baskets on 10 units ⇒ 10 orders, no deadlock; idempotent retries hold once; a refused
multi-line order leaves no hold or event; cancel frees stock atomically and is idempotent; elapsed locks expire the
order and free stock; the backstop frees orphaned holds; commit converts once and refuses a shortfall; a seller
declaring stock below holds produces the shortfall event. The migration was also checked against existing data.
