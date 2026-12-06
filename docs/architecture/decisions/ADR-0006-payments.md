# ADR-0006: Card payments — verify-before-capture, settled exactly once

- Status: Accepted
- Date: 2026-12-08
- Release: v3.9.0

## Context

Orders hold stock for the price lock (ADR-0005), but payment was simulated. Iranian card payments go through a
Shaparak-licensed PSP with a redirect flow: we open a session, the buyer pays on the bank page, the browser comes
back to our callback, and we must *verify* the transaction server-side. Real failure modes we design for:

- The buyer pays and closes the browser (no callback at all).
- The callback is forged, replayed, refreshed or arrives several times at once.
- The PSP does not answer verify (timeouts are common), or answers after our own deadlines.
- Stock disappears while the buyer is at the bank (the seller sold it on Instagram, ADR-0005 shortfall).
- Amount tampering (paying less than the order).

## Decision

1. **Payments is its own bounded context** (`payments` schema). It never touches `ordering.*` or `inventory.*`;
   it talks to Ordering through `order::contract::OrderPayments`, whose write ports take the caller's connection so a
   settlement commits with the payment record that justifies it.
2. **Provider-neutral port** (`PaymentGateway::{request, verify, reverse}`); ZarinPal v4 is the first adapter
   (rustls HTTPS, explicit `IRR`, amount = tomans × 10). IDPay / bank IPGs plug in without touching the core.
3. **The callback is a hint.** Outcome = server-side verify with the amount *from our records*; a `-50` amount
   mismatch is logged as possible tampering. The return endpoint is public (session may have expired) because it
   can only *reveal* an outcome, never create one.
4. **Verify-before-capture.** Sessions are opened with `auto_verify: false`. Before verifying we ask Ordering whether
   the order can still take the money; if not, we do not verify (`NOT_VERIFIED`), the order is system-cancelled and
   the stock released. Unverified funds are returned to the buyer by the bank automatically, so the common
   "stock gone" case needs no refund operation at all.
5. **Exactly-once settlement.** One transaction: attempt row locked `FOR UPDATE` → order PAID → reservation
   COMMITTED → attempt CAPTURED → outbox events. A partial unique index allows at most one `CAPTURED` attempt per
   order. Twelve concurrent callbacks produce one `order_paid` (tested).
6. **Residual race → explicit refund state.** If stock vanishes *between* our pre-check and settlement, the money
   is already captured: the attempt becomes `REFUND_REQUIRED`, the order `REFUND_PENDING`, the stock is released and
   a reversal is attempted at once. If the PSP refuses the reversal (IP allow-list, time limit), the state stays
   recorded and `payment_refund_required` is emitted for operations. We never claim a refund we did not make.
7. **No HTTP inside a DB transaction.** Gateway calls happen between transactions; every state change re-checks
   under the row lock.
8. **Payment window.** Initiating moves the order to `PAYMENT_PENDING` and extends price + stock to
   `window_ends_at` (20 min, bounded so re-initiating cannot hold stock forever) plus a 10-minute settlement grace.
   The buyer cannot cancel while they may be paying. At most 5 attempts per order.
9. **Reconciler.** Every non-terminal attempt has `next_check_at`. A leased (`FOR UPDATE SKIP LOCKED`) worker
   settles buyers who never returned and retries uncertain verifications with exponential backoff (15 s → 5 min)
   until the settlement deadline, then gives up without capturing (`EXPIRED`). Safe on any number of replicas.
10. **Idempotency.** Initiation is idempotent per customer + `Idempotency-Key` (same gateway session on replay).

## Alternatives rejected

- *Trusting `Status=OK` in the callback*: forgeable; the textbook payment fraud.
- *Auto-verify at the PSP, refund on failure*: turns every stock race into a manual refund with fees and delay.
- *Verify inside the settlement transaction*: holds row locks and a pooled connection across a slow external call.
- *Distributed saga with compensations*: the modular monolith gives us one database; one transaction is simpler and
  stronger.

## Consequences

- Real money needs: a ZarinPal merchant code (secret), an https callback, and server IP registration at ZarinPal
  for reversals. The sandbox is used by default outside production and forbidden in production.
- Refund execution for a failed reversal is an operations task (event + `payments.attempts.reversal_error`).
- The simulated escrow/installment endpoints (Phase 2) remain separate and are not real money.
