//! Identity integration tests against real PostgreSQL.
//! Run: DATABASE_URL=postgres://... cargo test --features integration
#![cfg(feature = "integration")]

mod common;

use axum::http::StatusCode;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use common::{bearer, bearer_for, call, harness, login, principal};
use commerce_api::domains::catalog::model::{CreateProductCommand, UpsertOfferCommand};
use commerce_api::domains::identity::model::Role;
use commerce_api::domains::order::model::{OrderLineRequest, PlaceOrderCommand};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

async fn count(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar::<_, i64>(sql).fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn otp_login_registers_a_buyer_exactly_once(pool: PgPool) {
    let h = harness(&pool, None);
    let first = login(&h, "09121234567").await;
    assert_eq!(first["token_type"], "Bearer");
    assert_eq!(first["user"]["roles"], json!(["buyer"]));
    assert!(first["refresh_token"].as_str().unwrap().starts_with("rt_"));

    // Persian digits normalize to the same account; cooldown is per phone so wait it out by clearing it.
    sqlx::query("UPDATE identity.otp_challenges SET created_at = now() - interval '2 minutes'").execute(&pool).await.unwrap();
    let second = login(&h, "۰۹۱۲۱۲۳۴۵۶۷").await;
    assert_eq!(first["user"]["id"], second["user"]["id"]);

    let (s, me) = call(&h.services_app, "GET", "/api/v1/identity/me", Some(&bearer(&second)), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(me["phone"], "09121234567");
    assert_eq!(count(&pool, "SELECT count(*) FROM identity.users").await, 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM platform.outbox_events WHERE event_type = 'user_registered'").await, 1);
    // Codes are never stored in clear.
    assert_eq!(count(&pool, "SELECT count(*) FROM identity.otp_challenges WHERE length(code_hash) = 32").await, 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn wrong_codes_lock_the_challenge(pool: PgPool) {
    let h = harness(&pool, None);
    let phone = "09120000001";
    let (_, start) = call(&h.services_app, "POST", "/api/v1/identity/otp/start", None, Some(json!({ "phone": phone }))).await;
    let code = h.sms.last_code_for(phone).unwrap();
    let wrong = if code == "000000" { "111111" } else { "000000" };
    for _ in 0..5 {
        let (s, body) = call(
            &h.services_app,
            "POST",
            "/api/v1/identity/otp/verify",
            None,
            Some(json!({ "challenge_id": start["challenge_id"], "phone": phone, "code": wrong })),
        )
        .await;
        assert_eq!(s, StatusCode::UNAUTHORIZED, "{body}");
    }
    let (s, _) = call(
        &h.services_app,
        "POST",
        "/api/v1/identity/otp/verify",
        None,
        Some(json!({ "challenge_id": start["challenge_id"], "phone": phone, "code": code })),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "correct code after lockout is refused");
    assert_eq!(count(&pool, "SELECT count(*) FROM identity.users").await, 0);

    // The challenge is bound to its phone number.
    sqlx::query("UPDATE identity.otp_challenges SET created_at = now() - interval '2 minutes'").execute(&pool).await.unwrap();
    let (_, start) = call(&h.services_app, "POST", "/api/v1/identity/otp/start", None, Some(json!({ "phone": phone }))).await;
    let code = h.sms.last_code_for(phone).unwrap();
    let (s, _) = call(
        &h.services_app,
        "POST",
        "/api/v1/identity/otp/verify",
        None,
        Some(json!({ "challenge_id": start["challenge_id"], "phone": "09129999999", "code": code })),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn otp_issuance_is_rate_limited(pool: PgPool) {
    let h = harness(&pool, None);
    let body = Some(json!({ "phone": "09120000002" }));
    let (s, _) = call(&h.services_app, "POST", "/api/v1/identity/otp/start", None, body.clone()).await;
    assert_eq!(s, StatusCode::ACCEPTED);
    let (s, problem) = call(&h.services_app, "POST", "/api/v1/identity/otp/start", None, body.clone()).await;
    assert_eq!(s, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(problem["status"], 429);

    // Concurrent bursts cannot bypass the limit (per-phone advisory lock).
    sqlx::query("DELETE FROM identity.otp_challenges").execute(&pool).await.unwrap();
    let mut handles = Vec::new();
    for _ in 0..8 {
        let app = h.services_app.clone();
        let body = body.clone();
        handles.push(tokio::spawn(async move { call(&app, "POST", "/api/v1/identity/otp/start", None, body).await.0 }));
    }
    let mut accepted = 0;
    for handle in handles {
        if handle.await.unwrap() == StatusCode::ACCEPTED {
            accepted += 1;
        }
    }
    assert_eq!(accepted, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn refresh_rotates_and_reuse_revokes_the_family(pool: PgPool) {
    let h = harness(&pool, None);
    let t1 = login(&h, "09120000003").await;
    let rt1 = t1["refresh_token"].as_str().unwrap().to_string();

    let (s, t2) = call(&h.services_app, "POST", "/api/v1/identity/token/refresh", None, Some(json!({ "refresh_token": rt1 }))).await;
    assert_eq!(s, StatusCode::OK);
    let rt2 = t2["refresh_token"].as_str().unwrap().to_string();
    assert_ne!(rt1, rt2);

    // Parallel requests racing on the same token inside the grace window are tolerated.
    let (s, _) = call(&h.services_app, "POST", "/api/v1/identity/token/refresh", None, Some(json!({ "refresh_token": rt1 }))).await;
    assert_eq!(s, StatusCode::OK, "concurrent refresh within grace window");

    // Replaying the rotated token later = theft signal: refused, and the attacker's and victim's tokens all die.
    sqlx::query("UPDATE identity.refresh_tokens SET rotated_at = now() - interval '1 minute' WHERE rotated_at IS NOT NULL")
        .execute(&pool)
        .await
        .unwrap();
    let (s, _) = call(&h.services_app, "POST", "/api/v1/identity/token/refresh", None, Some(json!({ "refresh_token": rt1 }))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = call(&h.services_app, "POST", "/api/v1/identity/token/refresh", None, Some(json!({ "refresh_token": rt2 }))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    assert_eq!(count(&pool, "SELECT count(*) FROM platform.outbox_events WHERE event_type = 'refresh_token_reuse_detected'").await, 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM identity.refresh_tokens WHERE revoked_at IS NULL").await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn logout_ends_the_session_idempotently(pool: PgPool) {
    let h = harness(&pool, None);
    let t = login(&h, "09120000004").await;
    let rt = json!({ "refresh_token": t["refresh_token"] });
    for _ in 0..2 {
        let (s, _) = call(&h.services_app, "POST", "/api/v1/identity/logout", None, Some(rt.clone())).await;
        assert_eq!(s, StatusCode::NO_CONTENT);
    }
    let (s, _) = call(&h.services_app, "POST", "/api/v1/identity/token/refresh", None, Some(rt)).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn catalog_writes_require_the_right_role_and_seller(pool: PgPool) {
    let h = harness(&pool, None);
    let app = &h.services_app;
    let product = json!({ "sku": "LAP-14", "title": "لپ‌تاپ ۱۴ اینچ", "category": "laptop", "attributes": {} });
    let my_seller = Uuid::new_v4();
    let seller = bearer_for(&h.tokens, &principal(&[Role::Buyer, Role::Seller], &[my_seller]));
    let buyer = bearer_for(&h.tokens, &principal(&[Role::Buyer], &[]));
    let admin = bearer_for(&h.tokens, &principal(&[Role::Admin], &[]));

    assert_eq!(call(app, "POST", "/api/v1/catalog/products", None, Some(product.clone())).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(call(app, "POST", "/api/v1/catalog/products", Some("Bearer forged.token.value"), Some(product.clone())).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(call(app, "POST", "/api/v1/catalog/products", Some(&buyer), Some(product.clone())).await.0, StatusCode::FORBIDDEN);
    let (s, created) = call(app, "POST", "/api/v1/catalog/products", Some(&seller), Some(product)).await;
    assert_eq!(s, StatusCode::CREATED);
    let pid = created["id"].as_str().unwrap();

    let offer = json!({ "price_tomans": 25_000_000, "stock_quantity": 4 });
    let mine = format!("/api/v1/catalog/products/{pid}/offers/{my_seller}");
    let theirs = format!("/api/v1/catalog/products/{pid}/offers/{}", Uuid::new_v4());
    assert_eq!(call(app, "PUT", &mine, Some(&seller), Some(offer.clone())).await.0, StatusCode::OK);
    assert_eq!(call(app, "PUT", &theirs, Some(&seller), Some(offer.clone())).await.0, StatusCode::FORBIDDEN);
    assert_eq!(call(app, "PUT", &theirs, Some(&admin), Some(offer)).await.0, StatusCode::OK);

    // Reads stay public; a broken token on a public route does not break it.
    assert_eq!(call(app, "GET", "/api/v1/catalog/offers", None, None).await.0, StatusCode::OK);
    assert_eq!(call(app, "GET", "/api/v1/catalog/offers", Some("Bearer junk"), None).await.0, StatusCode::OK);
}

#[sqlx::test(migrations = "./migrations")]
async fn bootstrap_admin_grants_seller_access_that_takes_effect_on_refresh(pool: PgPool) {
    let h = harness(&pool, Some("09120000099"));
    let admin = login(&h, "09120000099").await;
    assert_eq!(admin["user"]["roles"], json!(["buyer", "admin"]));
    let user = login(&h, "09120000005").await;
    let uid = user["user"]["id"].as_str().unwrap();
    let seller_id = Uuid::new_v4();

    let (s, _) = call(&h.services_app, "POST", &format!("/api/v1/identity/users/{uid}/roles"), Some(&bearer(&user)), Some(json!({ "role": "admin" }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "non-admins cannot grant roles");
    let (s, _) = call(&h.services_app, "POST", &format!("/api/v1/identity/users/{uid}/roles"), Some(&bearer(&admin)), Some(json!({ "role": "seller" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "seller role needs a seller_id");
    let (s, profile) = call(
        &h.services_app,
        "POST",
        &format!("/api/v1/identity/users/{uid}/roles"),
        Some(&bearer(&admin)),
        Some(json!({ "role": "seller", "seller_id": seller_id })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(profile["roles"], json!(["buyer", "seller"]));

    // The existing access token still says buyer; the next refresh carries the new grant.
    let (s, refreshed) = call(&h.services_app, "POST", "/api/v1/identity/token/refresh", None, Some(json!({ "refresh_token": user["refresh_token"] }))).await;
    assert_eq!(s, StatusCode::OK);
    let product = json!({ "sku": "PH-1", "title": "گوشی میان‌رده", "category": "phone", "attributes": {} });
    let (s, p) = call(&h.services_app, "POST", "/api/v1/catalog/products", Some(&bearer(&refreshed)), Some(product)).await;
    assert_eq!(s, StatusCode::CREATED);
    let (s, _) = call(
        &h.services_app,
        "PUT",
        &format!("/api/v1/catalog/products/{}/offers/{seller_id}", p["id"].as_str().unwrap()),
        Some(&bearer(&refreshed)),
        Some(json!({ "price_tomans": 9_000_000, "stock_quantity": 2 })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    // Admin cannot lock themselves out; revocation removes seller memberships too.
    let admin_id = admin["user"]["id"].as_str().unwrap();
    let (s, _) = call(&h.services_app, "DELETE", &format!("/api/v1/identity/users/{admin_id}/roles/admin"), Some(&bearer(&admin)), None).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, profile) = call(&h.services_app, "DELETE", &format!("/api/v1/identity/users/{uid}/roles/seller"), Some(&bearer(&admin)), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(profile["seller_ids"], json!([]));
    assert_eq!(count(&pool, "SELECT count(*) FROM platform.outbox_events WHERE event_type IN ('role_granted','role_revoked')").await, 3);

    // Bootstrap happens once: with an admin present, the bootstrap phone gets nothing new on another account.
    assert_eq!(count(&pool, "SELECT count(*) FROM identity.user_roles WHERE role = 'admin'").await, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn idempotency_keys_are_scoped_per_customer(pool: PgPool) {
    let s = common::services(&pool);
    let product = s
        .catalog
        .create_product(&common::admin(), CreateProductCommand { sku: "K1".into(), title: "هدفون".into(), category: "audio".into(), attributes: json!({}) })
        .await
        .unwrap();
    let offer = s
        .catalog
        .upsert_offer(&common::admin(), product.id, Uuid::new_v4(), UpsertOfferCommand { price_tomans: 2_000_000, stock_quantity: 10 })
        .await
        .unwrap();
    let cmd = PlaceOrderCommand {
        lines: vec![OrderLineRequest { offer_id: offer.id, quantity: 1 }],
        customer_phone: "09121112233".into(),
        shipping_province: "اصفهان".into(),
        shipping_city: "اصفهان".into(),
        delivery_address: "خیابان چهارباغ، کوچه ۵، پلاک ۸".into(),
    };
    let (alice, bob) = (common::buyer(), common::buyer());
    let a = s.orders.place_order(&alice, "shared-key-0001", cmd.clone()).await.unwrap();
    let b = s.orders.place_order(&bob, "shared-key-0001", cmd).await.unwrap();
    assert!(!b.replayed, "another customer's key never replays a foreign response");
    assert_ne!(a.body["order"]["id"], b.body["order"]["id"]);
    assert_eq!(count(&pool, "SELECT count(*) FROM ordering.orders").await, 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn in_memory_phase2_routes_are_closed_to_anonymous_callers(pool: PgPool) {
    let h = harness(&pool, None);
    assert_eq!(call(&h.services_app, "GET", "/api/v1/projects", None, None).await.0, StatusCode::UNAUTHORIZED);
    let t = login(&h, "09120000006").await;
    assert_eq!(call(&h.services_app, "GET", "/api/v1/projects", Some(&bearer(&t)), None).await.0, StatusCode::OK);
    // Stateless engines stay public.
    let (s, jwks) = call(&h.services_app, "GET", "/.well-known/jwks.json", None, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(jwks["keys"][0]["alg"], "EdDSA");
}

#[sqlx::test(migrations = "./migrations")]
async fn passkey_registration_and_login_end_to_end(pool: PgPool) {
    use webauthn_authenticator_rs::softpasskey::SoftPasskey;
    use webauthn_authenticator_rs::WebauthnAuthenticator;
    use webauthn_rs::prelude::{CreationChallengeResponse, RequestChallengeResponse, Url};

    let h = harness(&pool, None);
    let t = login(&h, "09120000007").await;
    let auth = bearer(&t);
    let origin = Url::parse("http://localhost:3000").unwrap();
    let mut authenticator = WebauthnAuthenticator::new(SoftPasskey::new(true));

    // Registration. The server asks for a discoverable credential; the soft authenticator cannot store
    // resident keys, so the test client downgrades that hint (the server does not depend on it).
    let (s, reg) = call(&h.services_app, "POST", "/api/v1/identity/passkeys/registration/options", Some(&auth), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(reg["options"]["publicKey"]["authenticatorSelection"]["residentKey"], "required");
    assert_eq!(reg["options"]["publicKey"]["authenticatorSelection"]["userVerification"], "required");
    let mut options = reg["options"].clone();
    options["publicKey"]["authenticatorSelection"]["residentKey"] = json!("discouraged");
    options["publicKey"]["authenticatorSelection"]["requireResidentKey"] = json!(false);
    let ccr: CreationChallengeResponse = serde_json::from_value(options).unwrap();
    let credential = authenticator.do_registration(origin.clone(), ccr).unwrap();
    let raw_id = serde_json::to_value(&credential).unwrap()["rawId"].clone();
    let finish = json!({ "ceremony_id": reg["ceremony_id"], "name": "آیفون من", "credential": credential });
    let (s, created) = call(&h.services_app, "POST", "/api/v1/identity/passkeys/registration/verify", Some(&auth), Some(finish.clone())).await;
    assert_eq!(s, StatusCode::CREATED, "{created}");
    // Ceremonies are single-use.
    let (s, _) = call(&h.services_app, "POST", "/api/v1/identity/passkeys/registration/verify", Some(&auth), Some(finish)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // Usernameless login. A resident-key authenticator would pick the credential itself and return the
    // user handle; the test client supplies both (the user handle is not covered by the signature).
    let (s, login_opts) = call(&h.services_app, "POST", "/api/v1/identity/passkeys/authentication/options", None, None).await;
    assert_eq!(s, StatusCode::OK);
    let mut options = login_opts["options"].clone();
    options["publicKey"]["allowCredentials"] = json!([{ "type": "public-key", "id": raw_id }]);
    options.as_object_mut().unwrap().remove("mediation");
    let rcr: RequestChallengeResponse = serde_json::from_value(options).unwrap();
    let assertion = authenticator.do_authentication(origin, rcr).unwrap();
    let mut assertion = serde_json::to_value(&assertion).unwrap();
    let user_id: Uuid = t["user"]["id"].as_str().unwrap().parse().unwrap();
    assertion["response"]["userHandle"] = json!(URL_SAFE_NO_PAD.encode(user_id.as_bytes()));
    let finish = json!({ "ceremony_id": login_opts["ceremony_id"], "credential": assertion });
    let (s, session) = call(&h.services_app, "POST", "/api/v1/identity/passkeys/authentication/verify", None, Some(finish.clone())).await;
    assert_eq!(s, StatusCode::OK, "{session}");
    assert_eq!(session["user"]["id"], t["user"]["id"]);
    let (s, _) = call(&h.services_app, "POST", "/api/v1/identity/passkeys/authentication/verify", None, Some(finish)).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "assertion replay is refused");

    // The passkey session carries amr=hwk; passkeys can be listed and removed.
    let amr: Vec<String> = sqlx::query_scalar("SELECT amr FROM identity.refresh_tokens ORDER BY created_at DESC LIMIT 1").fetch_one(&pool).await.unwrap();
    assert_eq!(amr, vec!["hwk".to_string()]);
    let (_, list) = call(&h.services_app, "GET", "/api/v1/identity/passkeys", Some(&bearer(&session)), None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert!(list[0]["last_used_at"].is_string());
    let id = created["id"].as_str().unwrap();
    let (s, _) = call(&h.services_app, "DELETE", &format!("/api/v1/identity/passkeys/{id}"), Some(&bearer(&session)), None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
}
