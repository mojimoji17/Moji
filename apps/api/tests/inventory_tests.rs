//! Inventory reservation guarantees, on real PostgreSQL.
//! Run: DATABASE_URL=postgres://... cargo test --features integration --test inventory_tests
#![cfg(feature = "integration")]

mod common;

use axum::http::StatusCode;
use common::{admin, buyer, principal};
use commerce_api::app::Services;
use commerce_api::domains::catalog::model::{CreateProductCommand, UpsertOfferCommand};
use commerce_api::domains::identity::model::Role;
use commerce_api::domains::inventory::contract::{HoldError, HoldLine, StockReservations};
use commerce_api::domains::order::model::{OrderLineRequest, PlaceOrderCommand};
use commerce_api::error::AppError;
use sqlx::PgPool;
use uuid::Uuid;

async fn seed(s: &Services, price: i64, stock: i32) -> (Uuid, Uuid, Uuid) {
    let product = s
        .catalog
        .create_product(&admin(), CreateProductCommand {
            sku: format!("SKU-{}", &Uuid::new_v4().to_string()[..8]),
            title: "گوشی میان‌رده".into(),
            category: "mobile".into(),
            attributes: serde_json::json!({}),
        })
        .await
        .unwrap();
    let seller = Uuid::new_v4();
    let offer = s.catalog.upsert_offer(&admin(), product.id, seller, UpsertOfferCommand { price_tomans: price, stock_quantity: stock }).await.unwrap();
    (offer.id, product.id, seller)
}

fn cmd(lines: Vec<(Uuid, i32)>) -> PlaceOrderCommand {
    PlaceOrderCommand {
        lines: lines.into_iter().map(|(offer_id, quantity)| OrderLineRequest { offer_id, quantity }).collect(),
        customer_phone: "09121112233".into(),
        shipping_province: "اصفهان".into(),
        shipping_city: "اصفهان".into(),
        delivery_address: "خیابان چهارباغ، پلاک ۱۰، واحد ۴".into(),
    }
}

fn key() -> String {
    format!("inv-{}", Uuid::new_v4())
}

async fn level(pool: &PgPool, offer: Uuid) -> (i32, i32) {
    sqlx::query_as("SELECT on_hand, reserved FROM inventory.stock_levels WHERE offer_id = $1").bind(offer).fetch_one(pool).await.unwrap()
}

async fn count(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar::<_, i64>(sql).fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn last_unit_is_sold_exactly_once_under_contention(pool: PgPool) {
    let s = common::services(&pool);
    let (offer, _, _) = seed(&s, 9_900_000, 1).await;
    let mut handles = Vec::new();
    for _ in 0..25 {
        let orders = s.orders.clone();
        handles.push(tokio::spawn(async move { orders.place_order(&buyer(), &key(), cmd(vec![(offer, 1)])).await }));
    }
    let (mut won, mut refused) = (0, 0);
    for h in handles {
        match h.await.unwrap() {
            Ok(o) => {
                assert_eq!(o.status, 201);
                won += 1
            }
            Err(AppError::Unprocessable(msg)) => {
                assert!(msg.contains("موجودی"), "{msg}");
                refused += 1
            }
            Err(e) => panic!("unexpected error: {e:?}"),
        }
    }
    assert_eq!((won, refused), (1, 24));
    assert_eq!(level(&pool, offer).await, (1, 1));
    assert_eq!(count(&pool, "SELECT count(*) FROM ordering.orders").await, 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM inventory.reservations WHERE status = 'HELD'").await, 1);
    let offer_view = s.catalog.get_offer(offer).await.unwrap();
    assert_eq!((offer_view.stock_quantity, offer_view.reserved_quantity, offer_view.available_quantity), (1, 1, 0));
}

#[sqlx::test(migrations = "./migrations")]
async fn multi_line_orders_in_opposite_orders_never_deadlock_or_oversell(pool: PgPool) {
    let s = common::services(&pool);
    let (a, _, _) = seed(&s, 1_000_000, 10).await;
    let (b, _, _) = seed(&s, 2_000_000, 10).await;
    let mut handles = Vec::new();
    for i in 0..20 {
        let orders = s.orders.clone();
        let lines = if i % 2 == 0 { vec![(a, 1), (b, 1)] } else { vec![(b, 1), (a, 1)] };
        handles.push(tokio::spawn(async move { orders.place_order(&buyer(), &key(), cmd(lines)).await }));
    }
    let mut won = 0;
    for h in handles {
        if h.await.unwrap().is_ok() {
            won += 1;
        }
    }
    assert_eq!(won, 10);
    assert_eq!(level(&pool, a).await, (10, 10));
    assert_eq!(level(&pool, b).await, (10, 10));
}

#[sqlx::test(migrations = "./migrations")]
async fn idempotent_retries_hold_stock_once(pool: PgPool) {
    let s = common::services(&pool);
    let (offer, _, _) = seed(&s, 1_000_000, 5).await;
    let b = buyer();
    let k = key();
    let mut handles = Vec::new();
    for _ in 0..8 {
        let orders = s.orders.clone();
        let (b, k) = (b.clone(), k.clone());
        handles.push(tokio::spawn(async move { orders.place_order(&b, &k, cmd(vec![(offer, 2)])).await }));
    }
    for h in handles {
        // Concurrent duplicates either replay or are told the original is still in flight; none holds twice.
        let _ = h.await.unwrap();
    }
    let replay = s.orders.place_order(&b, &k, cmd(vec![(offer, 2)])).await.unwrap();
    assert!(replay.replayed);
    assert_eq!(level(&pool, offer).await, (5, 2));
    assert_eq!(count(&pool, "SELECT count(*) FROM inventory.reservations").await, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn refused_order_leaves_no_hold_behind(pool: PgPool) {
    let s = common::services(&pool);
    let (ok, _, _) = seed(&s, 1_000_000, 5).await;
    let (scarce, _, _) = seed(&s, 1_000_000, 1).await;
    // First line could be held, second cannot: the whole order (and the first hold) must roll back.
    let err = s.orders.place_order(&buyer(), &key(), cmd(vec![(ok, 2), (scarce, 2)])).await.err().unwrap();
    assert!(matches!(err, AppError::Unprocessable(_)));
    assert_eq!(level(&pool, ok).await, (5, 0));
    assert_eq!(level(&pool, scarce).await, (1, 0));
    assert_eq!(count(&pool, "SELECT count(*) FROM inventory.reservations").await, 0);
    assert_eq!(count(&pool, "SELECT count(*) FROM platform.outbox_events WHERE aggregate_type = 'inventory'").await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn cancel_returns_stock_atomically_and_is_idempotent(pool: PgPool) {
    let h = common::harness(&pool, None);
    let s = common::services(&pool);
    let (offer, _, _) = seed(&s, 3_000_000, 2).await;
    let owner = buyer();
    let placed = s.orders.place_order(&owner, &key(), cmd(vec![(offer, 2)])).await.unwrap();
    let id: Uuid = placed.body["order"]["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(level(&pool, offer).await, (2, 2));

    // Someone else cannot cancel it (and cannot learn it exists).
    let stranger = common::bearer_for(&h.tokens, &buyer());
    let (st, _) = common::call(&h.services_app, "POST", &format!("/api/v1/orders/{id}/cancel"), Some(&stranger), None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let mine = common::bearer_for(&h.tokens, &owner);
    for _ in 0..2 {
        let (st, body) = common::call(&h.services_app, "POST", &format!("/api/v1/orders/{id}/cancel"), Some(&mine), None).await;
        assert_eq!(st, StatusCode::OK, "{body}");
        assert_eq!(body["status"], "CANCELLED");
    }
    assert_eq!(level(&pool, offer).await, (2, 0));
    assert_eq!(count(&pool, "SELECT count(*) FROM platform.outbox_events WHERE event_type = 'order_cancelled'").await, 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM platform.outbox_events WHERE event_type = 'reservation_released'").await, 1);
    // Freed stock is immediately purchasable again.
    s.orders.place_order(&buyer(), &key(), cmd(vec![(offer, 2)])).await.unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn elapsed_price_lock_expires_order_and_frees_stock(pool: PgPool) {
    let s = common::services(&pool);
    let (offer, _, _) = seed(&s, 5_000_000, 1).await;
    let placed = s.orders.place_order(&buyer(), &key(), cmd(vec![(offer, 1)])).await.unwrap();
    let id: Uuid = placed.body["order"]["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(s.orders.expire_due(10).await.unwrap(), 0, "lock still valid");

    sqlx::query("UPDATE ordering.orders SET price_locked_at = now() - interval '31 minutes', price_lock_expires_at = now() - interval '1 minute' WHERE id = $1")
        .bind(id).execute(&pool).await.unwrap();
    assert_eq!(s.orders.expire_due(10).await.unwrap(), 1);
    assert_eq!(s.orders.expire_due(10).await.unwrap(), 0, "sweeper is idempotent");
    let status: String = sqlx::query_scalar("SELECT status FROM ordering.orders WHERE id = $1").bind(id).fetch_one(&pool).await.unwrap();
    assert_eq!(status, "PRICE_LOCK_EXPIRED");
    assert_eq!(level(&pool, offer).await, (1, 0));
    let r: String = sqlx::query_scalar("SELECT status FROM inventory.reservations").fetch_one(&pool).await.unwrap();
    assert_eq!(r, "EXPIRED");
    // An expired order can no longer be cancelled.
    let order_owner_err = s.orders.cancel_order(&admin(), id).await.err().unwrap();
    assert!(matches!(order_owner_err, AppError::Conflict(_)));
}

#[sqlx::test(migrations = "./migrations")]
async fn backstop_sweeper_frees_holds_nobody_closed(pool: PgPool) {
    let s = common::services(&pool);
    let (offer, _, _) = seed(&s, 1_000_000, 3).await;
    let mut tx = pool.begin().await.unwrap();
    let past = chrono::Utc::now() - chrono::Duration::minutes(10);
    s.inventory.hold(&mut tx, "test:orphan", &[HoldLine { offer_id: offer, quantity: 3 }], past).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(level(&pool, offer).await, (3, 3));
    assert_eq!(s.inventory.expire_overdue(chrono::Duration::minutes(2), 10).await.unwrap(), 1);
    assert_eq!(level(&pool, offer).await, (3, 0));
}

#[sqlx::test(migrations = "./migrations")]
async fn commit_converts_hold_into_sale_once(pool: PgPool) {
    let s = common::services(&pool);
    let (offer, _, _) = seed(&s, 1_000_000, 4).await;
    let future = chrono::Utc::now() + chrono::Duration::minutes(30);
    let mut tx = pool.begin().await.unwrap();
    let rid = s.inventory.hold(&mut tx, "test:paid", &[HoldLine { offer_id: offer, quantity: 3 }], future).await.unwrap();
    tx.commit().await.unwrap();
    for _ in 0..2 {
        let mut tx = pool.begin().await.unwrap();
        s.inventory.commit(&mut tx, rid).await.unwrap();
        tx.commit().await.unwrap();
    }
    assert_eq!(level(&pool, offer).await, (1, 0));
    assert_eq!(count(&pool, "SELECT count(*) FROM platform.outbox_events WHERE event_type = 'reservation_committed'").await, 1);
    // A committed hold cannot be released afterwards.
    let mut tx = pool.begin().await.unwrap();
    assert!(!s.inventory.release(&mut tx, rid, commerce_api::domains::inventory::contract::ReleaseReason::Cancelled).await.unwrap());
}

#[sqlx::test(migrations = "./migrations")]
async fn seller_lowering_stock_below_holds_is_recorded_as_shortfall(pool: PgPool) {
    let s = common::services(&pool);
    let (offer, product, seller) = seed(&s, 1_000_000, 3).await;
    s.orders.place_order(&buyer(), &key(), cmd(vec![(offer, 3)])).await.unwrap();
    // The seller sold two units on Instagram and updates the truth.
    let seller_principal = principal(&[Role::Seller], &[seller]);
    let view = s.catalog.upsert_offer(&seller_principal, product, seller, UpsertOfferCommand { price_tomans: 1_000_000, stock_quantity: 1 }).await.unwrap();
    assert_eq!((view.stock_quantity, view.reserved_quantity, view.available_quantity), (1, 3, 0));
    let shortfall: i64 = sqlx::query_scalar(
        "SELECT (payload->>'shortfall')::bigint FROM platform.outbox_events WHERE event_type = 'stock_shortfall_detected'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(shortfall, 2);
    // Nobody else can buy, and capture would refuse to take stock that no longer exists.
    let err = s.orders.place_order(&buyer(), &key(), cmd(vec![(offer, 1)])).await.err().unwrap();
    assert!(matches!(err, AppError::Unprocessable(_)));
    let rid: Uuid = sqlx::query_scalar("SELECT id FROM inventory.reservations").fetch_one(&pool).await.unwrap();
    let mut tx = pool.begin().await.unwrap();
    assert!(matches!(s.inventory.commit(&mut tx, rid).await, Err(HoldError::Shortfall { on_hand: 1, requested: 3, .. })));
}
