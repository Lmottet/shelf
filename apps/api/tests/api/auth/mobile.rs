//! Mobile ID-token sign-in, and what either flow says when Google is down.

use super::*;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn mobile_sign_in_returns_a_bearer_token_for_an_admin(pool: PgPool) {
    let (app, _google) = setup(pool).await;
    let id_token = IdToken::new("s", ADMIN_EMAIL).aud(MOBILE_AUD).sign();
    let res = mobile(&app, serde_json::json!({ "id_token": id_token })).await;
    assert_eq!(res.status(), 200);
    assert!(
        cookie_pair(&res, "shelf_session").is_none(),
        "no cookie for mobile"
    );
    let body = json_body(res).await;
    let token = body["token"].as_str().expect("token").to_string();
    let expires_at = OffsetDateTime::parse(body["expires_at"].as_str().unwrap(), &Rfc3339).unwrap();
    let off = expires_at - (app.clock.now() + time::Duration::days(180));
    assert!(off.abs() < time::Duration::minutes(1), "{expires_at}");

    let kind: String = sqlx::query_scalar("SELECT kind FROM sessions")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(kind, "mobile");

    let me = send(
        app.router.clone(),
        Request::get("/me")
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(me.status(), 200);
    assert_eq!(json_body(me).await["email"], ADMIN_EMAIL);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn mobile_sign_in_checks_the_nonce_only_when_one_is_sent(pool: PgPool) {
    let (app, _google) = setup(pool).await;
    let token = IdToken::new("s", ADMIN_EMAIL)
        .aud(MOBILE_AUD)
        .nonce("n-1")
        .sign();
    let wrong = mobile(
        &app,
        serde_json::json!({ "id_token": token, "nonce": "n-2" }),
    )
    .await;
    assert_eq!(wrong.status(), 401);
    let right = mobile(
        &app,
        serde_json::json!({ "id_token": token, "nonce": "n-1" }),
    )
    .await;
    assert_eq!(right.status(), 200);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_mobile_failures_are_byte_identical_slow_and_create_nothing(pool: PgPool) {
    let (app, _google) = setup(pool).await;
    let good = || IdToken::new("s", ADMIN_EMAIL).aud(MOBILE_AUD);
    let bodies = vec![
        serde_json::json!({ "id_token": good().aud("someone-else").sign() }),
        // the web client's own audience is not on the mobile allow-list
        serde_json::json!({ "id_token": good().aud(CLIENT_ID).sign() }),
        serde_json::json!({ "id_token": good().sign_badly() }),
        serde_json::json!({ "id_token": good().expired().sign() }),
        serde_json::json!({ "id_token": good().unverified().sign() }),
        serde_json::json!({ "id_token": IdToken::new("t", "stranger@example.com").aud(MOBILE_AUD).sign() }),
        serde_json::json!({ "id_token": good().sign(), "nonce": "unexpected" }),
        serde_json::json!({ "id_token": "not-a-jwt" }),
        serde_json::json!({ "nope": 1 }),
    ];
    let mut seen = Vec::new();
    for body in bodies {
        let started = Instant::now();
        let res = mobile(&app, body.clone()).await;
        assert!(
            started.elapsed() >= Duration::from_millis(250),
            "no failure floor for {body}"
        );
        let (status, headers, bytes) = describe_failure(res).await;
        // The Problem body carries a per-request id; everything else must match.
        let mut problem: Value = serde_json::from_slice(&bytes).unwrap();
        problem.as_object_mut().unwrap().remove("request_id");
        seen.push((status, headers, problem.to_string().into_bytes()));
    }
    assert_eq!(seen[0].0, 401);
    for other in &seen[1..] {
        assert_eq!(&seen[0], other);
    }
    assert_eq!(count(&app, "users").await, 0);
    assert_eq!(count(&app, "sessions").await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_google_outage_is_not_reported_as_a_refusal(pool: PgPool) {
    let (app, _google) = setup(pool).await;
    let attempt = start(&app, None).await;
    app.mock.reset().await;
    Mock::given(wiremock::matchers::any())
        .respond_with(ResponseTemplate::new(503))
        .mount(&app.mock)
        .await;

    // Web: the token exchange fails.
    let res = callback(&app, Some(&attempt.cookie), "code", &attempt.state).await;
    assert_eq!(
        location(&res),
        "http://localhost:5173/login?error=unavailable"
    );
    assert!(cookie_pair(&res, "shelf_session").is_none());

    // Mobile: the signing keys cannot be fetched. Invited or not, same answer.
    for email in [ADMIN_EMAIL, "stranger@example.com"] {
        let token = IdToken::new("sub", email).aud("test-mobile-aud").sign();
        let res = mobile(&app, json!({ "id_token": token })).await;
        assert_eq!(res.status(), 502, "{email}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn known_signing_keys_outlive_a_google_outage(pool: PgPool) {
    let (app, _google) = setup(pool).await;
    let mut token = IdToken::new("sub", ADMIN_EMAIL).aud("test-mobile-aud");
    token.exp_in = 3 * 3600;
    let body = json!({ "id_token": token.sign() });
    assert_eq!(mobile(&app, body.clone()).await.status(), 200);

    app.clock.advance(time::Duration::hours(2)); // the cached keys are due a refresh
    app.mock.reset().await; // and Google answers nothing useful
    assert_eq!(mobile(&app, body).await.status(), 200);
}

/// Google's answer, with `filler` past the 1 MiB cap beside what it should hold.
fn oversized(mut body: Value) -> ResponseTemplate {
    body["filler"] = json!("x".repeat(1024 * 1024));
    ResponseTemplate::new(200).set_body_json(body)
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn oversized_signing_keys_are_a_google_outage(pool: PgPool) {
    let (app, _google) = setup(pool).await;
    app.mock.reset().await;
    Mock::given(wiremock::matchers::any())
        .respond_with(oversized(json!({ "keys": [] })))
        .mount(&app.mock)
        .await;

    let token = IdToken::new("sub", ADMIN_EMAIL)
        .aud("test-mobile-aud")
        .sign();
    let res = mobile(&app, json!({ "id_token": token })).await;
    assert_eq!(res.status(), 502);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn known_signing_keys_outlive_an_oversized_answer(pool: PgPool) {
    let (app, _google) = setup(pool).await;
    let mut token = IdToken::new("sub", ADMIN_EMAIL).aud("test-mobile-aud");
    token.exp_in = 3 * 3600;
    let body = json!({ "id_token": token.sign() });
    assert_eq!(mobile(&app, body.clone()).await.status(), 200);

    app.clock.advance(time::Duration::hours(2)); // the cached keys are due a refresh
    app.mock.reset().await;
    Mock::given(wiremock::matchers::any())
        .respond_with(oversized(json!({ "keys": [] })))
        .mount(&app.mock)
        .await;
    assert_eq!(mobile(&app, body).await.status(), 200);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_oversized_token_answer_is_a_google_outage(pool: PgPool) {
    let (app, _google) = setup(pool).await;
    let attempt = start(&app, None).await;
    app.mock.reset().await;
    Mock::given(wiremock::matchers::any())
        .respond_with(oversized(json!({ "id_token": "unused" })))
        .mount(&app.mock)
        .await;

    let res = callback(&app, Some(&attempt.cookie), "code", &attempt.state).await;
    assert_eq!(
        location(&res),
        "http://localhost:5173/login?error=unavailable"
    );
    assert!(cookie_pair(&res, "shelf_session").is_none());
}

/// A token endpoint that hangs up halfway through its answer, which wiremock
/// cannot do.
async fn hanging_up_token_endpoint() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/token", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut request = [0; 4096];
        let _ = stream.read(&mut request).await.unwrap();
        stream
            .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 100\r\n\r\n{")
            .await
            .unwrap();
    });
    url
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_token_answer_cut_short_is_a_google_outage(pool: PgPool) {
    let token_url = hanging_up_token_endpoint().await;
    let app = TestApp::with_env(pool, &[("GOOGLE_TOKEN_URL", &token_url)]).await;
    let attempt = start(&app, None).await;

    let res = callback(&app, Some(&attempt.cookie), "code", &attempt.state).await;
    assert_eq!(
        location(&res),
        "http://localhost:5173/login?error=unavailable"
    );
}
