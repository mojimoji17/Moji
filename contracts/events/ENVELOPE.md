# Event envelope (NATS JetStream)

Every domain event is published by the outbox relay to stream `COMMERCE_EVENTS` (subjects `commerce.>`).

| Field | Meaning |
|---|---|
| `id` | Outbox event id (UUID). Also sent as `Nats-Msg-Id` for broker de-duplication (120 s window). |
| `type` | Event name, e.g. `order_placed`. |
| `subject` | `commerce.<context>.<event>.v<version>` |
| `schema_version` | Payload schema version. Breaking change ⇒ new version + new subject; old version kept until consumers migrate. |
| `aggregate_id` | Id of the aggregate that changed. |
| `time` | When the state change was committed. |
| `data` | Payload, validated by `contracts/events/<context>.<event>.v<version>.json`. |

Delivery is **at-least-once**. Consumers must be idempotent: record `id` in `platform.inbox_processed_messages` inside the same transaction as their side effect.
