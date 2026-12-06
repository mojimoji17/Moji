# Running the platform (v3.8.0+)

```bash
cp .env.example .env
docker compose -f infra/docker/docker-compose.yml up -d postgres nats
export $(grep -v '^#' .env | sed 's/ *#.*//' | xargs)
cargo run -p commerce-api            # applies migrations, connects JetStream, starts outbox relay + identity cleanup
curl localhost:8080/readyz           # {"ready":true,"postgres":true,"nats":true}
cd apps/web && npm install && npm run dev   # http://localhost:3000 (BFF on /api/auth/* and /api/backend/*)
cargo test -p commerce-api --features integration   # unit + integration tests on real PostgreSQL & NATS
```

Sign in at `http://localhost:3000/login`. With `SMS_PROVIDER=log` the one-time code is printed in the API log.
Set `BOOTSTRAP_ADMIN_PHONE` to make your own number admin on first sign-in, then grant sellers with
`POST /api/v1/identity/users/{id}/roles` `{"role":"seller","seller_id":"…"}`.

Persistent today: **Identity**, **Catalog**, **Inventory** and **Ordering** (schema per bounded context, idempotent
customer-scoped orders priced from the catalog, stock reserved with the order and released on cancel or price-lock
expiry, transactional outbox relayed to NATS JetStream).

Background workers in the API process: outbox relay, identity cleanup, and the expiry sweeper
(`EXPIRY_SWEEP_INTERVAL_SECONDS`, default 15; `RESERVATION_BACKSTOP_GRACE_SECONDS`, default 120).

## Production checklist (Identity)

- `APP_ENV=production`, HTTPS origins only, explicit `CORS_ALLOWED_ORIGINS`.
- `JWT_SIGNING_KEY_FILE` and `OTP_PEPPER_FILE` from the secret manager (never in env files or images).
- A real SMS adapter (Kavenegar / SMS.ir / Magfa) implementing `SmsSender`; the `log` adapter is refused in production.
- `WEBAUTHN_RP_ID` = the registrable domain users see (e.g. `moji.ir`); changing it later invalidates every passkey.
- Key rotation: generate a new key, deploy it with the old public key in `JWT_PREVIOUS_PUBLIC_KEYS` for ≥ access-token TTL.

References: `docs/architecture/decisions/ADR-0003-persistence-and-event-backbone.md`,
`docs/architecture/decisions/ADR-0004-identity-and-access.md`,
`docs/architecture/decisions/ADR-0005-inventory-reservation.md`, `contracts/openapi/`, `contracts/events/`.
