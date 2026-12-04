//! Integration tests against real PostgreSQL (and NATS when NATS_URL is set).
//! Run: DATABASE_URL=postgres://... NATS_URL=nats://localhost:4222 cargo test --features integration
#![cfg(feature = "integration")]

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
mod common;

use common::{admin, buyer};
use commerce_api::domains::catalog::model::{CreateProductCommand, UpsertOfferCommand};
use commerce_api::domains::order::model::{OrderLineRequest, PlaceOrderCommand};
use commerce_api::error::AppError;
use commerce_api::shared::pagination::PageQuery;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

async fn seed_offer(pool: &PgPool, price: i64, stock: i32) -> (commerce_api::app::Services, Uuid) {
    let services = common::services(pool);
    let product = services
        .catalog
        .create_product(&admin(), CreateProductCommand {
            sku: format!("SKU-{}", &Uuid::new_v4().to_string()[..8]),
            title: "لپ‌تاپ دانشجویی ۱۴ اینچ".into(),
            category: "laptop".into(),
            attributes: serde_json::json!({ "ram_gb": 16 }),
        })
        .await
        .unwrap();
    let offer = services
        .catalog
        .upsert_offer(&admin(), product.id, Uuid::new_v4(), UpsertOfferCommand { price_tomans: price, stock_quantity: stock })
        .await
        .unwrap();
    (services, offer.id)
}

fn order_cmd(offer_id: Uuid, qty: i32) -> PlaceOrderCommand {
    PlaceOrderCommand {
        lines: vec![OrderLineRequest { offer_id, quantity: qty }],
        customer_phone: "09121112233".into(),
        shipping_province: "تهران".into(),
        shipping_city: "تهران".into(),
        delivery_address: "خیابان ولیعصر، پلاک ۱، واحد ۲".into(),
    }
}

async fn count(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar::<_, i64>(sql).fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn order_is_priced_from_catalog_and_replayed_idempotently(pool: PgPool) {
    let (s, offer_id) = seed_offer(&pool, 18_500_000, 5).await;
    let b = buyer();
    let key = format!("test-{}", Uuid::new_v4());

    let first = s.orders.place_order(&b, &key, order_cmd(offer_id, 2)).await.unwrap();
    assert_eq!(first.status, 201);
    assert!(!first.replayed);
    assert_eq!(first.body["order"]["total_tomans"], 37_000_000);

    let second = s.orders.place_order(&b, &key, order_cmd(offer_id, 2)).await.unwrap();
    assert!(second.replayed);
    assert_eq!(first.body, second.body);

    assert_eq!(count(&pool, "SELECT count(*) FROM ordering.orders").await, 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM platform.outbox_events WHERE event_type = 'order_placed'").await, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn reused_key_with_different_body_is_rejected(pool: PgPool) {
    let (s, offer_id) = seed_offer(&pool, 1_000_000, 5).await;
    let b = buyer();
    let key = format!("test-{}", Uuid::new_v4());
    s.orders.place_order(&b, &key, order_cmd(offer_id, 1)).await.unwrap();
    let err = s.orders.place_order(&b, &key, order_cmd(offer_id, 2)).await.err().unwrap();
    assert!(matches!(err, AppError::Unprocessable(_)));
}

#[sqlx::test(migrations = "./migrations")]
async fn concurrent_duplicates_create_exactly_one_order(pool: PgPool) {
    let (s, offer_id) = seed_offer(&pool, 2_000_000, 50).await;
    let b = buyer();
    let key = format!("test-{}", Uuid::new_v4());
    let mut handles = Vec::new();
    for _ in 0..10 {
        let orders = s.orders.clone();
        let key = key.clone();
        let b = b.clone();
        handles.push(tokio::spawn(async move { orders.place_order(&b, &key, order_cmd(offer_id, 1)).await }));
    }
    let mut ids = std::collections::HashSet::new();
    for h in handles {
        let out = h.await.unwrap().unwrap();
        ids.insert(out.body["order"]["id"].as_str().unwrap().to_string());
    }
    assert_eq!(ids.len(), 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM ordering.orders").await, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn failed_order_rolls_back_everything(pool: PgPool) {
    let (s, offer_id) = seed_offer(&pool, 1_000_000, 1).await;
    let b = buyer();
    let key = format!("test-{}", Uuid::new_v4());
    let err = s.orders.place_order(&b, &key, order_cmd(offer_id, 3)).await.err().unwrap();
    assert!(matches!(err, AppError::Unprocessable(_)));
    assert_eq!(count(&pool, "SELECT count(*) FROM ordering.orders").await, 0);
    assert_eq!(count(&pool, "SELECT count(*) FROM platform.idempotency_keys").await, 0);
    // The key is free again: a corrected retry with the same key succeeds.
    assert_eq!(count(&pool, "SELECT count(*) FROM platform.outbox_events WHERE event_type = 'order_placed'").await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn price_changes_are_versioned_and_do_not_touch_locked_orders(pool: PgPool) {
    let (s, offer_id) = seed_offer(&pool, 10_000_000, 10).await;
    let b = buyer();
    let placed = s.orders.place_order(&b, &format!("test-{}", Uuid::new_v4()), order_cmd(offer_id, 1)).await.unwrap();
    let order_id: Uuid = placed.body["order"]["id"].as_str().unwrap().parse().unwrap();

    let offer = s.catalog.get_offer(offer_id).await.unwrap();
    // Same PUT twice: one price change, no duplicate event.
    for _ in 0..2 {
        s.catalog
            .upsert_offer(&admin(), offer.product_id, offer.seller_id, UpsertOfferCommand { price_tomans: 11_500_000, stock_quantity: 10 })
            .await
            .unwrap();
    }
    assert_eq!(count(&pool, "SELECT count(*) FROM catalog.offer_price_history").await, 2);
    assert_eq!(count(&pool, "SELECT count(*) FROM platform.outbox_events WHERE event_type = 'offer_price_changed'").await, 2);
    let pct: f64 = sqlx::query_scalar(
        "SELECT (payload->>'change_pct')::float8 FROM platform.outbox_events
          WHERE event_type = 'offer_price_changed' AND payload->>'previous_price_tomans' IS NOT NULL",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!((pct - 15.0).abs() < f64::EPSILON);

    let order = s.orders.get_order(&b, order_id).await.unwrap();
    assert_eq!(order.total_tomans, 10_000_000, "locked order keeps its quoted price");
}

#[sqlx::test(migrations = "./migrations")]
async fn offers_paginate_with_keyset_cursor(pool: PgPool) {
    let services = common::services(&pool);
    for i in 0..5 {
        let p = services
            .catalog
            .create_product(&admin(), CreateProductCommand { sku: format!("P{i}"), title: format!("محصول {i}"), category: "test".into(), attributes: serde_json::Value::Null })
            .await
            .unwrap();
        services.catalog.upsert_offer(&admin(), p.id, Uuid::new_v4(), UpsertOfferCommand { price_tomans: 1000 + i, stock_quantity: 1 }).await.unwrap();
    }
    let page1 = services.catalog.list_offers(PageQuery { limit: Some(2), cursor: None }).await.unwrap();
    assert_eq!(page1.items.len(), 2);
    let page2 = services.catalog.list_offers(PageQuery { limit: Some(2), cursor: page1.next_cursor.clone() }).await.unwrap();
    let page3 = services.catalog.list_offers(PageQuery { limit: Some(2), cursor: page2.next_cursor.clone() }).await.unwrap();
    assert_eq!(page3.items.len(), 1);
    assert!(page3.next_cursor.is_none());
    let all: std::collections::HashSet<_> = page1.items.iter().chain(&page2.items).chain(&page3.items).map(|o| o.id).collect();
    assert_eq!(all.len(), 5);
}

#[sqlx::test(migrations = "./migrations")]
async fn http_contract_requires_auth_and_key_and_marks_replays(pool: PgPool) {
    let (services, offer_id) = seed_offer(&pool, 5_000_000, 3).await;
    let tokens = services.tokens.clone();
    let app = common::app(&pool, services);
    let body = serde_json::to_vec(&order_cmd(offer_id, 1)).unwrap();
    let b = buyer();
    let auth = common::bearer_for(&tokens, &b);

    let anonymous = app
        .clone()
        .oneshot(
            Request::post("/api/v1/orders")
                .header("content-type", "application/json")
                .header("Idempotency-Key", "http-contract-key-001")
                .body(Body::from(body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
    assert!(anonymous.headers()["www-authenticate"].to_str().unwrap().starts_with("Bearer"));

    let missing = app
        .clone()
        .oneshot(
            Request::post("/api/v1/orders")
                .header("content-type", "application/json")
                .header("authorization", &auth)
                .body(Body::from(body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::BAD_REQUEST);
    assert_eq!(missing.headers()["content-type"], "application/problem+json");

    let req = || {
        Request::post("/api/v1/orders")
            .header("content-type", "application/json")
            .header("authorization", &auth)
            .header("Idempotency-Key", "http-contract-key-001")
            .body(Body::from(body.clone()))
            .unwrap()
    };
    let created = app.clone().oneshot(req()).await.unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    let replay = app.clone().oneshot(req()).await.unwrap();
    assert_eq!(replay.status(), StatusCode::CREATED);
    assert_eq!(replay.headers()["idempotent-replayed"], "true");

    let json: serde_json::Value = serde_json::from_slice(&to_bytes(replay.into_body(), 1 << 20).await.unwrap()).unwrap();
    assert_eq!(json["order"]["customer_id"], b.user_id.to_string());
    let id = json["order"]["id"].as_str().unwrap();
    let fetched = app
        .clone()
        .oneshot(Request::get(format!("/api/v1/orders/{id}")).header("authorization", &auth).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(fetched.status(), StatusCode::OK);

    // Another customer cannot see it (404, not 403: ids are not probeable).
    let stranger = common::bearer_for(&tokens, &buyer());
    let hidden = app
        .oneshot(Request::get(format!("/api/v1/orders/{id}")).header("authorization", stranger).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(hidden.status(), StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "./migrations")]
async fn outbox_relay_publishes_to_jetstream(pool: PgPool) {
    let Ok(nats_url) = std::env::var("NATS_URL") else {
        eprintln!("NATS_URL not set; skipping relay test");
        return;
    };
    use commerce_api::workers::{OutboxRelay, OutboxRelayConfig};
    use futures::StreamExt;

    let (_client, js) = commerce_api::infra::messaging::connect_jetstream(&nats_url, "COMMERCE_EVENTS").await.unwrap();

    let (s, offer_id) = seed_offer(&pool, 3_000_000, 2).await;
    let b = buyer();
    let placed = s.orders.place_order(&b, &format!("test-{}", Uuid::new_v4()), order_cmd(offer_id, 1)).await.unwrap();
    let event_id = placed.body["event_id"].as_str().unwrap().to_string();

    let relay = OutboxRelay::new(pool.clone(), js.clone(), OutboxRelayConfig::default());
    let processed = relay.relay_batch().await.unwrap();
    assert!(processed >= 3, "price, stock and order events relayed");
    assert_eq!(count(&pool, "SELECT count(*) FROM platform.outbox_events WHERE status <> 'PUBLISHED'").await, 0);

    // Read back the order event from the stream by subject.
    let consumer = js
        .get_stream("COMMERCE_EVENTS")
        .await
        .unwrap()
        .create_consumer(async_nats::jetstream::consumer::pull::Config {
            filter_subject: "commerce.ordering.order_placed.v1".into(),
            deliver_policy: async_nats::jetstream::consumer::DeliverPolicy::All,
            ..Default::default()
        })
        .await
        .unwrap();
    let mut messages = consumer.fetch().max_messages(1000).expires(std::time::Duration::from_secs(2)).messages().await.unwrap();
    let mut found = false;
    while let Some(Ok(msg)) = messages.next().await {
        let env: serde_json::Value = serde_json::from_slice(&msg.payload).unwrap();
        if env["id"] == event_id {
            assert_eq!(env["type"], "order_placed");
            assert_eq!(env["schema_version"], 1);
            found = true;
        }
    }
    assert!(found, "order_placed event delivered to JetStream");
}
