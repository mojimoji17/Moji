//! Card payment guarantees, on real PostgreSQL, against a local HTTP fake of the ZarinPal v4 API
//! (the real adapter is exercised end to end over HTTP).
//! Run: DATABASE_URL=postgres://... cargo test --features integration --test payment_tests
#![cfg(feature = "integration")]

mod common;

use axum::body::{to_bytes, Body};
use axum::extract::State;
use axum::http::{Request, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use common::{admin, bearer_for, buyer};
use commerce_api::app::{build_services_with, IdentityRuntime, PaymentRuntime, Services};
use commerce_api::domains::catalog::model::{CreateProductCommand, UpsertOfferCommand};
use commerce_api::domains::identity::model::Principal;
use commerce_api::domains::identity::otp::RecordingSmsSender;
use commerce_api::domains::order::model::{OrderLineRequest, OrderStatus, PlaceOrderCommand};
use commerce_api::domains::payment::checkout::model::AttemptStatus;
use commerce_api::domains::payment::checkout::service::PaymentSettings;
use commerce_api::domains::payment::gateway::zarinpal::{ZarinpalConfig, ZarinpalGateway};
use commerce_api::error::AppError;
use serde_json::{json, Value};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;
use uuid::Uuid;

// ---------- Fake ZarinPal (v4 JSON shapes) ----------

#[derive(Default)]
struct Fake {
    sessions: Mutex<HashMap<String, (i64, bool, bool)>>, // authority -> (amount, paid, verified)
    requests: Mutex<Vec<Value>>,
    verify_amounts: Mutex<Vec<i64>>,
    unavailable: AtomicBool,
    verify_delay_ms: AtomicU64,
    verify_calls: AtomicUsize,
    reverse_calls: AtomicUsize,
    seq: AtomicUsize,
}

impl Fake {
    fn pay(&self, authority: &str) {
        self.sessions.lock().unwrap().get_mut(authority).expect("session").1 = true;
    }
    fn verifies(&self) -> usize {
        self.verify_calls.load(Ordering::SeqCst)
    }
}

async fn fake_request(State(f): State<Arc<Fake>>, Json(b): Json<Value>) -> Json<Value> {
    let n = f.seq.fetch_add(1, Ordering::SeqCst);
    let authority = format!("A{:035}", n + 1);
    f.sessions.lock().unwrap().insert(authority.clone(), (b["amount"].as_i64().unwrap(), false, false));
    f.requests.lock().unwrap().push(b);
    Json(json!({"data": {"code": 100, "message": "Success", "authority": authority, "fee_type": "Merchant", "fee": 0}, "errors": []}))
}

async fn fake_verify(State(f): State<Arc<Fake>>, Json(b): Json<Value>) -> (StatusCode, Json<Value>) {
    f.verify_calls.fetch_add(1, Ordering::SeqCst);
    let delay = f.verify_delay_ms.load(Ordering::SeqCst);
    if delay > 0 {
        tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
    }
    if f.unavailable.load(Ordering::SeqCst) {
        return (StatusCode::BAD_GATEWAY, Json(json!(null)));
    }
    let amount = b["amount"].as_i64().unwrap();
    f.verify_amounts.lock().unwrap().push(amount);
    let authority = b["authority"].as_str().unwrap().to_string();
    let mut sessions = f.sessions.lock().unwrap();
    let Some(s) = sessions.get_mut(&authority) else {
        return (StatusCode::OK, Json(json!({"data": [], "errors": {"code": -54, "message": "Invalid authority", "validations": []}})));
    };
    if s.0 != amount {
        return (StatusCode::OK, Json(json!({"data": [], "errors": {"code": -50, "message": "Amount mismatch", "validations": []}})));
    }
    if !s.1 {
        return (StatusCode::OK, Json(json!({"data": [], "errors": {"code": -51, "message": "Session is not valid", "validations": []}})));
    }
    let code = if s.2 { 101 } else { 100 };
    s.2 = true;
    (StatusCode::OK, Json(json!({"data": {"code": code, "message": "Verified", "card_hash": "h", "card_pan": "6037991234561234",
                                          "ref_id": 987654321, "fee_type": "Merchant", "fee": 1500}, "errors": []})))
}

async fn fake_reverse(State(f): State<Arc<Fake>>) -> Json<Value> {
    f.reverse_calls.fetch_add(1, Ordering::SeqCst);
    Json(json!({"data": {"code": 100, "message": "Reversed"}, "errors": []}))
}

async fn start_fake() -> (Arc<Fake>, String) {
    let f = Arc::new(Fake::default());
    let app = Router::new()
        .route("/pg/v4/payment/request.json", post(fake_request))
        .route("/pg/v4/payment/verify.json", post(fake_verify))
        .route("/pg/v4/payment/reverse.json", post(fake_reverse))
        .with_state(f.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (f, format!("http://{addr}"))
}

// ---------- Fixtures ----------

async fn setup(pool: &PgPool) -> (Services, Arc<Fake>) {
    let (fake, base) = start_fake().await;
    let gateway = ZarinpalGateway::new(ZarinpalConfig { merchant_id: "11111111-2222-3333-4444-555555555555".into(), api_base: base, startpay_base: None }).unwrap();
    let runtime = PaymentRuntime { gateway: Some(Arc::new(gateway)), settings: PaymentSettings::default() };
    let s = build_services_with(pool, 30, IdentityRuntime::for_tests(Arc::new(RecordingSmsSender::default()), None), runtime);
    (s, fake)
}

async fn seed(s: &Services, price: i64, stock: i32) -> (Uuid, Uuid, Uuid) {
    let product = s
        .catalog
        .create_product(&admin(), CreateProductCommand {
            sku: format!("SKU-{}", &Uuid::new_v4().to_string()[..8]),
            title: "هدفون بی‌سیم".into(),
            category: "audio".into(),
            attributes: json!({}),
        })
        .await
        .unwrap();
    let seller = Uuid::new_v4();
    let offer = s.catalog.upsert_offer(&admin(), product.id, seller, UpsertOfferCommand { price_tomans: price, stock_quantity: stock }).await.unwrap();
    (offer.id, product.id, seller)
}

fn order_cmd(offer: Uuid, qty: i32) -> PlaceOrderCommand {
    PlaceOrderCommand {
        lines: vec![OrderLineRequest { offer_id: offer, quantity: qty }],
        customer_phone: "09125556677".into(),
        shipping_province: "تهران".into(),
        shipping_city: "تهران".into(),
        delivery_address: "خیابان ولیعصر، پلاک ۱۲۰، واحد ۷".into(),
    }
}

fn key() -> String {
    format!("pay-{}", Uuid::new_v4())
}

async fn place(s: &Services, who: &Principal, offer: Uuid, qty: i32) -> Uuid {
    let out = s.orders.place_order(who, &key(), order_cmd(offer, qty)).await.unwrap();
    out.body["order"]["id"].as_str().unwrap().parse().unwrap()
}

async fn initiate(s: &Services, who: &Principal, order: Uuid) -> Value {
    s.payments.initiate(who, &key(), order).await.unwrap().body
}

fn authority(init: &Value) -> String {
    init["redirect_url"].as_str().unwrap().rsplit('/').next().unwrap().to_string()
}

async fn order_status(s: &Services, who: &Principal, order: Uuid) -> OrderStatus {
    s.orders.get_order(who, order).await.unwrap().status
}

async fn level(pool: &PgPool, offer: Uuid) -> (i32, i32) {
    sqlx::query_as("SELECT on_hand, reserved FROM inventory.stock_levels WHERE offer_id = $1").bind(offer).fetch_one(pool).await.unwrap()
}

async fn events(pool: &PgPool, subject: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM platform.outbox_events WHERE subject = $1").bind(subject).fetch_one(pool).await.unwrap()
}

// ---------- Tests ----------

#[sqlx::test(migrations = "./migrations")]
async fn paid_order_is_captured_once_and_stock_is_committed(pool: PgPool) {
    let (s, fake) = setup(&pool).await;
    let who = buyer();
    let (offer, _, _) = seed(&s, 2_450_000, 3).await;
    let order = place(&s, &who, offer, 2).await;

    let k = key();
    let first = s.payments.initiate(&who, &k, order).await.unwrap();
    let replay = s.payments.initiate(&who, &k, order).await.unwrap();
    assert_eq!(first.status, 201);
    assert!(replay.replayed);
    assert_eq!(first.body, replay.body, "same key, same gateway session");
    assert_eq!(fake.requests.lock().unwrap().len(), 1, "replay must not open a second gateway session");
    let req = fake.requests.lock().unwrap()[0].clone();
    assert_eq!(req["amount"], 49_000_000, "4,900,000 tomans sent as rials");
    assert_eq!(req["currency"], "IRR");
    assert_eq!(req["metadata"]["auto_verify"], false, "capture must stay under our control");
    assert_eq!(order_status(&s, &who, order).await, OrderStatus::PaymentPending);

    let auth = authority(&first.body);
    fake.pay(&auth);
    let result = s.payments.complete("zarinpal", &auth).await.unwrap();
    assert_eq!(result.status, AttemptStatus::Captured);
    assert_eq!(result.ref_id.as_deref(), Some("987654321"));
    assert_eq!(result.card_pan_masked.as_deref(), Some("603799******1234"));
    assert_eq!(*fake.verify_amounts.lock().unwrap(), vec![49_000_000], "verified with the amount from our records");

    let again = s.payments.complete("zarinpal", &auth).await.unwrap();
    assert_eq!(again, result);
    assert_eq!(fake.verifies(), 1, "a settled attempt is answered from our records");

    assert_eq!(order_status(&s, &who, order).await, OrderStatus::Paid);
    assert_eq!(level(&pool, offer).await, (1, 0), "2 of 3 sold, nothing left on hold");
    assert_eq!(events(&pool, "commerce.payment.payment_initiated.v1").await, 1);
    assert_eq!(events(&pool, "commerce.payment.payment_captured.v1").await, 1);
    assert_eq!(events(&pool, "commerce.ordering.order_paid.v1").await, 1);
    assert_eq!(events(&pool, "commerce.inventory.reservation_committed.v1").await, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn unpaid_return_fails_keeps_stock_and_buyer_can_retry(pool: PgPool) {
    let (s, fake) = setup(&pool).await;
    let who = buyer();
    let (offer, _, _) = seed(&s, 1_000_000, 1).await;
    let order = place(&s, &who, offer, 1).await;

    let a1 = authority(&initiate(&s, &who, order).await);
    // Buyer cancelled at the bank; the callback says NOK, but we never trust it: verify decides.
    let r1 = s.payments.complete("zarinpal", &a1).await.unwrap();
    assert_eq!(r1.status, AttemptStatus::Failed);
    assert_eq!(order_status(&s, &who, order).await, OrderStatus::PriceLocked, "window closed, price lock still valid");
    assert_eq!(level(&pool, offer).await, (1, 1), "stock stays held for the buyer");

    let a2 = authority(&initiate(&s, &who, order).await);
    fake.pay(&a2);
    assert_eq!(s.payments.complete("zarinpal", &a2).await.unwrap().status, AttemptStatus::Captured);
    assert_eq!(order_status(&s, &who, order).await, OrderStatus::Paid);
    assert_eq!(level(&pool, offer).await, (0, 0));
}

#[sqlx::test(migrations = "./migrations")]
async fn concurrent_returns_settle_exactly_once(pool: PgPool) {
    let (s, fake) = setup(&pool).await;
    let who = buyer();
    let (offer, _, _) = seed(&s, 3_000_000, 1).await;
    let order = place(&s, &who, offer, 1).await;
    let auth = authority(&initiate(&s, &who, order).await);
    fake.pay(&auth);

    let mut handles = Vec::new();
    for _ in 0..12 {
        let p = s.payments.clone();
        let a = auth.clone();
        handles.push(tokio::spawn(async move { p.complete("zarinpal", &a).await }));
    }
    for h in handles {
        assert_eq!(h.await.unwrap().unwrap().status, AttemptStatus::Captured);
    }
    assert_eq!(events(&pool, "commerce.ordering.order_paid.v1").await, 1);
    assert_eq!(events(&pool, "commerce.payment.payment_captured.v1").await, 1);
    assert_eq!(events(&pool, "commerce.inventory.reservation_committed.v1").await, 1);
    assert_eq!(level(&pool, offer).await, (0, 0));
}

#[sqlx::test(migrations = "./migrations")]
async fn order_that_cannot_be_delivered_is_never_charged(pool: PgPool) {
    let (s, fake) = setup(&pool).await;
    let who = buyer();
    let (offer, product, seller) = seed(&s, 5_000_000, 1).await;
    let order = place(&s, &who, offer, 1).await;
    let auth = authority(&initiate(&s, &who, order).await);
    fake.pay(&auth);

    // The seller sold the unit offline while the buyer was at the bank.
    s.catalog.upsert_offer(&admin(), product, seller, UpsertOfferCommand { price_tomans: 5_000_000, stock_quantity: 0 }).await.unwrap();

    let r = s.payments.complete("zarinpal", &auth).await.unwrap();
    assert_eq!(r.status, AttemptStatus::NotVerified);
    assert_eq!(fake.verifies(), 0, "never verified, so the bank returns the money by itself");
    assert_eq!(order_status(&s, &who, order).await, OrderStatus::Cancelled);
    assert_eq!(level(&pool, offer).await, (0, 0), "hold released");
}

#[sqlx::test(migrations = "./migrations")]
async fn gateway_outage_defers_verification_and_reconciler_captures(pool: PgPool) {
    let (s, fake) = setup(&pool).await;
    let who = buyer();
    let (offer, _, _) = seed(&s, 800_000, 2).await;
    let order = place(&s, &who, offer, 1).await;
    let auth = authority(&initiate(&s, &who, order).await);
    fake.pay(&auth);

    fake.unavailable.store(true, Ordering::SeqCst);
    let r = s.payments.complete("zarinpal", &auth).await.unwrap();
    assert_eq!(r.status, AttemptStatus::Verifying, "no answer is not a failure");
    assert_eq!(order_status(&s, &who, order).await, OrderStatus::PaymentPending, "price and stock kept while uncertain");

    fake.unavailable.store(false, Ordering::SeqCst);
    sqlx::query("UPDATE payments.attempts SET next_check_at = now()").execute(&pool).await.unwrap();
    assert_eq!(s.payments.reconcile_due(10).await.unwrap(), 1);
    assert_eq!(s.payments.complete("zarinpal", &auth).await.unwrap().status, AttemptStatus::Captured);
    assert_eq!(order_status(&s, &who, order).await, OrderStatus::Paid);
}

#[sqlx::test(migrations = "./migrations")]
async fn buyer_who_never_returns_is_settled_by_the_reconciler(pool: PgPool) {
    let (s, fake) = setup(&pool).await;
    let who = buyer();
    let (offer, _, _) = seed(&s, 650_000, 1).await;
    let order = place(&s, &who, offer, 1).await;
    let auth = authority(&initiate(&s, &who, order).await);
    fake.pay(&auth); // paid, then closed the browser

    assert_eq!(s.payments.reconcile_due(10).await.unwrap(), 0, "nothing due while the window is open");
    sqlx::query("UPDATE payments.attempts SET next_check_at = now()").execute(&pool).await.unwrap();
    assert_eq!(s.payments.reconcile_due(10).await.unwrap(), 1);
    assert_eq!(order_status(&s, &who, order).await, OrderStatus::Paid);
    assert_eq!(level(&pool, offer).await, (0, 0));
}

#[sqlx::test(migrations = "./migrations")]
async fn uncertain_verification_past_deadline_expires_without_capture(pool: PgPool) {
    let (s, fake) = setup(&pool).await;
    let who = buyer();
    let (offer, _, _) = seed(&s, 650_000, 1).await;
    let order = place(&s, &who, offer, 1).await;
    let auth = authority(&initiate(&s, &who, order).await);
    fake.unavailable.store(true, Ordering::SeqCst);
    sqlx::query("UPDATE payments.attempts SET settle_deadline = now(), window_ends_at = now() - interval '1 minute'").execute(&pool).await.unwrap();
    let r = s.payments.complete("zarinpal", &auth).await.unwrap();
    assert_eq!(r.status, AttemptStatus::Expired);
    assert_eq!(order_status(&s, &who, order).await, OrderStatus::PriceLocked, "back to the price-lock sweeper");
}

#[sqlx::test(migrations = "./migrations")]
async fn cancel_is_blocked_while_paying_and_strangers_cannot_pay(pool: PgPool) {
    let (s, _fake) = setup(&pool).await;
    let who = buyer();
    let (offer, _, _) = seed(&s, 900_000, 2).await;
    let order = place(&s, &who, offer, 1).await;

    assert!(matches!(s.payments.initiate(&buyer(), &key(), order).await, Err(AppError::NotFound(_))));
    initiate(&s, &who, order).await;
    assert!(matches!(s.orders.cancel_order(&who, order).await, Err(AppError::Conflict(_))));
}

#[sqlx::test(migrations = "./migrations")]
async fn verified_payment_the_order_cannot_take_is_refunded(pool: PgPool) {
    let (s, fake) = setup(&pool).await;
    let who = buyer();
    let (offer, product, seller) = seed(&s, 4_000_000, 1).await;
    let order = place(&s, &who, offer, 1).await;
    let auth = authority(&initiate(&s, &who, order).await);
    fake.pay(&auth);

    // Race: the seller zeroes stock while verification is in flight (after our pre-check).
    fake.verify_delay_ms.store(400, Ordering::SeqCst);
    let p = s.payments.clone();
    let a = auth.clone();
    let pending = tokio::spawn(async move { p.complete("zarinpal", &a).await });
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    s.catalog.upsert_offer(&admin(), product, seller, UpsertOfferCommand { price_tomans: 4_000_000, stock_quantity: 0 }).await.unwrap();

    let r = pending.await.unwrap().unwrap();
    assert_eq!(r.status, AttemptStatus::RefundRequired);
    assert_eq!(order_status(&s, &who, order).await, OrderStatus::RefundPending);
    assert_eq!(fake.reverse_calls.load(Ordering::SeqCst), 1, "reversal attempted at once");
    let reversed: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar("SELECT reversed_at FROM payments.attempts").fetch_one(&pool).await.unwrap();
    assert!(reversed.is_some());
    assert_eq!(level(&pool, offer).await, (0, 0));
    assert_eq!(events(&pool, "commerce.payment.payment_refund_required.v1").await, 1);
    assert_eq!(events(&pool, "commerce.payment.payment_reversed.v1").await, 1);
    assert_eq!(events(&pool, "commerce.ordering.order_refund_pending.v1").await, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn attempts_per_order_are_capped(pool: PgPool) {
    let (s, _fake) = setup(&pool).await;
    let who = buyer();
    let (offer, _, _) = seed(&s, 100_000, 1).await;
    let order = place(&s, &who, offer, 1).await;
    for _ in 0..5 {
        initiate(&s, &who, order).await;
    }
    assert!(matches!(s.payments.initiate(&who, &key(), order).await, Err(AppError::Conflict(_))));
}

async fn http(app: &Router, method: &str, uri: &str, bearer: Option<&str>, idem: Option<&str>, body: Option<Value>) -> (StatusCode, Value, bool) {
    let mut req = Request::builder().method(method).uri(uri).header("content-type", "application/json");
    if let Some(b) = bearer {
        req = req.header("authorization", b);
    }
    if let Some(k) = idem {
        req = req.header("idempotency-key", k);
    }
    let res = app.clone().oneshot(req.body(body.map(|b| Body::from(b.to_string())).unwrap_or_else(Body::empty)).unwrap()).await.unwrap();
    let status = res.status();
    let replayed = res.headers().get("idempotent-replayed").is_some();
    let bytes = to_bytes(res.into_body(), 1 << 20).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null), replayed)
}

#[sqlx::test(migrations = "./migrations")]
async fn http_flow_initiate_then_public_return(pool: PgPool) {
    let (s, fake) = setup(&pool).await;
    let who = buyer();
    let bearer = bearer_for(&s.tokens, &who);
    let (offer, _, _) = seed(&s, 1_200_000, 1).await;
    let app = common::app(&pool, s);

    let (st, placed, _) = http(&app, "POST", "/api/v1/orders", Some(&bearer), Some(&key()), Some(serde_json::to_value(order_cmd(offer, 1)).unwrap())).await;
    assert_eq!(st, StatusCode::CREATED, "{placed}");
    let order = placed["order"]["id"].as_str().unwrap().to_string();

    let (st, _, _) = http(&app, "POST", &format!("/api/v1/orders/{order}/payments"), None, Some(&key()), None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _, _) = http(&app, "POST", &format!("/api/v1/orders/{order}/payments"), Some(&bearer), None, None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "Idempotency-Key required");

    let k = key();
    let (st, init, _) = http(&app, "POST", &format!("/api/v1/orders/{order}/payments"), Some(&bearer), Some(&k), None).await;
    assert_eq!(st, StatusCode::CREATED, "{init}");
    let (_, _, replayed) = http(&app, "POST", &format!("/api/v1/orders/{order}/payments"), Some(&bearer), Some(&k), None).await;
    assert!(replayed);
    assert!(init["redirect_url"].as_str().unwrap().contains("/pg/StartPay/"));

    let auth = authority(&init);
    fake.pay(&auth);
    // Public: the buyer may come back from the bank with an expired session.
    let (st, res, _) = http(&app, "POST", "/api/v1/payments/zarinpal/return", None, None, Some(json!({"authority": auth, "status": "OK"}))).await;
    assert_eq!(st, StatusCode::OK, "{res}");
    assert_eq!(res["status"], "CAPTURED");
    assert_eq!(res["amount_tomans"], 1_200_000);

    let (st, _, _) = http(&app, "POST", "/api/v1/payments/zarinpal/return", None, None, Some(json!({"authority": "A999", "status": "OK"}))).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _, _) = http(&app, "POST", "/api/v1/payments/zarinpal/return", None, None, Some(json!({"authority": "../x", "status": "OK"}))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}
