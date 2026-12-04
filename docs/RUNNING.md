# Running the backend (v3.6.0+)

```bash
cp .env.example .env
docker compose -f infra/docker/docker-compose.yml up -d postgres nats
export $(grep -v '^#' .env | xargs)
cargo run -p commerce-api            # applies migrations, connects JetStream, starts the outbox relay
curl localhost:8080/readyz           # {"ready":true,"postgres":true,"nats":true}
cargo test -p commerce-api --features integration   # unit + integration tests on real PostgreSQL & NATS
```

Persistent today: **Catalog** and **Ordering** (schema per bounded context, idempotent orders priced from the catalog,
transactional outbox relayed to NATS JetStream).

References: `docs/architecture/decisions/ADR-0003-persistence-and-event-backbone.md`,
`contracts/openapi/commerce_core_v1.yaml`, `contracts/events/`.
