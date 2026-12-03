# ADR-0002: Phase 2 Architecture - Project Commerce, Inflation Hedging & Seller Ingestion Pipeline

## Status
Accepted

## Context
In the Iranian retail ecosystem, high-value consumer needs (e.g. dowry/جهیزیه, office setup/تجهیز دفتر, nursery/سیسمونی) are rarely single point-in-time transactions. Users navigate a multi-month inflationary environment where prices fluctuate and capital is deployed incrementally. Furthermore, ~89T Toman of retail activity resides in informal social commerce (Instagram, Telegram, offline bazaars) where catalog data is unstructured, informal, and volatile.

Traditional e-commerce platforms (e.g. Digikala) treat these as isolated basket checkouts, ignoring currency inflation risk and excluding social sellers due to strict catalog prerequisites.

## Decisions

1. **Project Commerce Domain**:
   - Introduce `Project`, `ProjectStage`, and `ProjectItem` as core DDD entities.
   - Every project tracks budget, completion percentage, and an `InflationRisk` rating (`LOW`, `MEDIUM`, `HIGH`) per item.
   - Built-in `InflationHedgingAdvisor` calculates expected monthly inflation degradation and proactively suggests prioritizing high-risk currency-sensitive acquisitions.

2. **Social Commerce Ingestion Pipeline**:
   - Provide a normalization pipeline accepting raw unstructured text, Telegram bot feeds, and CSVs.
   - Automatically standardize Persian digits, informal currency representations (ریال, تومان, میلیون), stock counts, and warranty statements.
   - Tie catalog data cleanliness and warranty clarity directly into the seller's `Trust Score`.

3. **Decentralized, Transparent Installments & Escrow**:
   - Reject opaque, monopolistic BNPL setups that hide compounding interest under disguised penalty fees.
   - Implement an open installment model using digital promissory notes (سفته الکترونیک) and Sayad checks (چک صیادی بنفش) with clear upfront platform service fees (2% - 10%).
   - Safeguard both parties via an Escrow Domain with milestone-based release upon buyer verification.

## Consequences
- **Positive**: Directly mirrors how Iranian households and businesses actually manage capital and purchasing.
- **Positive**: Lowers onboarding friction for the massive 89T Toman social commerce market.
- **Trade-off**: Requires background synchronization jobs to keep volatile social seller pricing aligned with live market rates.
