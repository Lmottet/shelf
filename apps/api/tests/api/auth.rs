//! Sign-in, Sessions, CSRF/CORS and the access policies, all over the
//! real HTTP surface against a fake Google.

use std::time::{Duration, Instant};

use crate::support::*;
use axum::{body::Body, http::Request};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use wiremock::{Mock, ResponseTemplate};

const ADMIN_EMAIL: &str = "admin@example.com";

async fn setup(pool: PgPool) -> (TestApp, FakeGoogle) {
    let app = TestApp::new(pool).await;
    let google = FakeGoogle::mount(&app.mock).await;
    (app, google)
}

async fn count(app: &TestApp, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(&app.db)
        .await
        .unwrap()
}

fn assert_signed_in(res: &axum::response::Response) {
    assert_eq!(res.status(), 303);
    assert_eq!(location(res), "http://localhost:5173/");
    assert!(
        cookie_pair(res, "shelf_session").is_some(),
        "no session cookie"
    );
}

fn assert_refused(res: &axum::response::Response) {
    assert_eq!(res.status(), 303);
    assert_eq!(location(res), "http://localhost:5173/login?error=1");
    assert!(
        cookie_pair(res, "shelf_session").is_none(),
        "session issued"
    );
}

// ---- web sign-in ---------------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn admin_from_admin_emails_signs_in_without_an_invitation(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let res = web_login(
        &app,
        &google,
        IdToken::new("sub-admin", "Admin@Example.com"),
    )
    .await;
    assert_signed_in(&res);

    let cookie = cookie_pair(&res, "shelf_session").unwrap();
    let me = get_with(&app, "/me", ("cookie", &cookie)).await;
    assert_eq!(me.status(), 200);
    let me = json_body(me).await;
    assert_eq!(me["role"], "admin");
    assert_eq!(me["email"], ADMIN_EMAIL);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn session_cookie_is_httponly_lax_and_scoped(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let res = web_login(&app, &google, IdToken::new("sub-admin", ADMIN_EMAIL)).await;
    let cookie = set_cookies(&res)
        .into_iter()
        .find(|c| c.starts_with("shelf_session="))
        .unwrap();
    for attr in ["HttpOnly", "SameSite=Lax", "Path=/", "Max-Age="] {
        assert!(cookie.contains(attr), "{attr} missing in {cookie}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_stranger_is_refused_and_nothing_is_created(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let res = web_login(&app, &google, IdToken::new("sub-x", "stranger@example.com")).await;
    assert_refused(&res);
    assert_eq!(count(&app, "users").await, 0);
    assert_eq!(count(&app, "sessions").await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn bad_id_tokens_are_refused(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let attempt_with = |t: IdToken| t;
    let cases: Vec<(&str, IdToken, bool)> = vec![
        (
            "wrong aud",
            attempt_with(IdToken::new("s", ADMIN_EMAIL).aud("someone-else")),
            false,
        ),
        (
            "wrong iss",
            attempt_with(IdToken::new("s", ADMIN_EMAIL).iss("https://evil.example")),
            false,
        ),
        (
            "expired",
            attempt_with(IdToken::new("s", ADMIN_EMAIL).expired()),
            false,
        ),
        (
            "unverified email",
            attempt_with(IdToken::new("s", ADMIN_EMAIL).unverified()),
            false,
        ),
        (
            "wrong nonce",
            attempt_with(IdToken::new("s", ADMIN_EMAIL).nonce("not-the-nonce")),
            false,
        ),
        (
            "bad signature",
            attempt_with(IdToken::new("s", ADMIN_EMAIL)),
            true,
        ),
    ];
    for (name, token, mangle) in cases {
        let attempt = start(&app, None).await;
        let mut token = token;
        if token.nonce.is_none() {
            token.nonce = Some(attempt.nonce.clone());
        }
        let signed = if mangle {
            token.sign_badly()
        } else {
            token.sign()
        };
        let code = google.authorize(&attempt.challenge, signed);
        let res = callback(&app, Some(&attempt.cookie), &code, &attempt.state).await;
        assert_refused(&res);
        assert_eq!(count(&app, "users").await, 0, "{name} created a user");
    }
    // Sanity: the same flow with a good token works, so the above failed for the stated reason.
    assert_signed_in(&web_login(&app, &google, IdToken::new("s", ADMIN_EMAIL)).await);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn state_mismatch_missing_cookie_and_replay_are_refused(pool: PgPool) {
    let (app, google) = setup(pool).await;

    // state mismatch
    let a = start(&app, None).await;
    let code = google.authorize(
        &a.challenge,
        IdToken::new("s", ADMIN_EMAIL).nonce(&a.nonce).sign(),
    );
    assert_refused(&callback(&app, Some(&a.cookie), &code, "forged-state").await);

    // the attempt was consumed by that failure: even the right state is dead now
    assert_refused(&callback(&app, Some(&a.cookie), &code, &a.state).await);

    // no attempt cookie at all
    let b = start(&app, None).await;
    let code = google.authorize(
        &b.challenge,
        IdToken::new("s", ADMIN_EMAIL).nonce(&b.nonce).sign(),
    );
    assert_refused(&callback(&app, None, &code, &b.state).await);

    // single use: a successful callback cannot be replayed
    let c = start(&app, None).await;
    let res = complete(&app, &google, &c, IdToken::new("s", ADMIN_EMAIL)).await;
    assert_signed_in(&res);
    let code = google.authorize(
        &c.challenge,
        IdToken::new("s", ADMIN_EMAIL).nonce(&c.nonce).sign(),
    );
    assert_refused(&callback(&app, Some(&c.cookie), &code, &c.state).await);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn pkce_mismatch_is_refused(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let first = start(&app, None).await;
    let second = start(&app, None).await;
    // A code issued against the first attempt's challenge, presented with the
    // second attempt's cookie and state: Google rejects the code_verifier.
    let code = google.authorize(
        &first.challenge,
        IdToken::new("s", ADMIN_EMAIL).nonce(&second.nonce).sign(),
    );
    assert_refused(&callback(&app, Some(&second.cookie), &code, &second.state).await);
    assert_eq!(count(&app, "users").await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn login_attempts_expire_after_ten_minutes(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let a = start(&app, None).await;
    app.clock.advance(time::Duration::minutes(11));
    let res = complete(&app, &google, &a, IdToken::new("s", ADMIN_EMAIL)).await;
    assert_refused(&res);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn start_redirects_to_google_with_pkce_and_only_allowlisted_return_paths(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let a = start(&app, None).await;
    let q: std::collections::HashMap<_, _> = a.location.query_pairs().into_owned().collect();
    assert_eq!(a.location.host_str(), Some("accounts.google.com"));
    assert_eq!(q["response_type"], "code");
    assert_eq!(q["client_id"], CLIENT_ID);
    assert_eq!(
        q["redirect_uri"],
        "http://localhost:8080/auth/google/callback"
    );
    assert_eq!(q["scope"], "openid email profile");
    assert_eq!(q["code_challenge_method"], "S256");
    let set = a.cookie.clone();
    assert!(set.starts_with("shelf_login="));

    // allow-listed path is honoured, anything else (open redirect) falls back to "/"
    let ok = start(&app, Some("/library")).await;
    let res = complete(&app, &google, &ok, IdToken::new("s", ADMIN_EMAIL)).await;
    assert_eq!(location(&res), "http://localhost:5173/library");
    for evil in [
        "https://evil.example/",
        "//evil.example",
        "/not-allowed",
        "javascript:alert(1)",
    ] {
        let bad = start(&app, Some(evil)).await;
        let res = complete(&app, &google, &bad, IdToken::new("s", ADMIN_EMAIL)).await;
        assert_eq!(location(&res), "http://localhost:5173/", "{evil}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn later_sign_ins_match_the_google_sub_not_the_email(pool: PgPool) {
    let (app, google) = setup(pool).await;
    assert_signed_in(&web_login(&app, &google, IdToken::new("sub-admin", ADMIN_EMAIL)).await);
    // Same Google identity, changed email (not an Admin email any more).
    let res = web_login(
        &app,
        &google,
        IdToken::new("sub-admin", "renamed@example.com"),
    )
    .await;
    assert_signed_in(&res);
    assert_eq!(count(&app, "users").await, 1);
    let cookie = cookie_pair(&res, "shelf_session").unwrap();
    let me = json_body(get_with(&app, "/me", ("cookie", &cookie)).await).await;
    assert_eq!(me["role"], "admin", "role is not re-evaluated");
    // Every login gets a fresh Session.
    assert_eq!(count(&app, "sessions").await, 2);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_email_already_bound_to_another_identity_is_refused(pool: PgPool) {
    let (app, google) = setup(pool).await;
    assert_signed_in(&web_login(&app, &google, IdToken::new("sub-1", ADMIN_EMAIL)).await);
    assert_refused(&web_login(&app, &google, IdToken::new("sub-2", ADMIN_EMAIL)).await);
    assert_eq!(count(&app, "users").await, 1);
}

// ---- failures look identical ----------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_callback_failures_are_byte_identical_and_slow(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let mut seen = Vec::new();
    for token in [
        IdToken::new("s", "stranger@example.com"),
        IdToken::new("s", ADMIN_EMAIL).unverified(),
        IdToken::new("s", ADMIN_EMAIL).aud("other"),
        IdToken::new("s", ADMIN_EMAIL).expired(),
    ] {
        let attempt = start(&app, None).await;
        let started = Instant::now();
        let res = complete(&app, &google, &attempt, token).await;
        assert!(
            started.elapsed() >= Duration::from_millis(250),
            "no failure floor"
        );
        seen.push(describe(res).await);
    }
    // forged state too
    let attempt = start(&app, None).await;
    let res = callback(&app, Some(&attempt.cookie), "x", "forged").await;
    seen.push(describe(res).await);
    for other in &seen[1..] {
        assert_eq!(&seen[0], other);
    }
}

/// Everything a client can observe about a failure, minus per-request noise.
async fn describe(res: axum::response::Response) -> (u16, Vec<(String, String)>, Vec<u8>) {
    let status = res.status().as_u16();
    let mut headers: Vec<(String, String)> = res
        .headers()
        .iter()
        .filter(|(k, _)| !matches!(k.as_str(), "date" | "x-request-id"))
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap().to_string()))
        .collect();
    headers.sort();
    (status, headers, body_bytes(res).await)
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_successful_sign_in_is_not_delayed(pool: PgPool) {
    // Loose on purpose: the fastest of a few tries, so a loaded CI box cannot fail it.
    let (app, google) = setup(pool).await;
    let mut fastest = Duration::MAX;
    for _ in 0..3 {
        let attempt = start(&app, None).await;
        let token = IdToken::new("s", ADMIN_EMAIL).nonce(&attempt.nonce).sign();
        let code = google.authorize(&attempt.challenge, token);
        let started = Instant::now();
        let res = callback(&app, Some(&attempt.cookie), &code, &attempt.state).await;
        fastest = fastest.min(started.elapsed());
        assert_signed_in(&res);
    }
    assert!(
        fastest < Duration::from_millis(250),
        "success was padded: {fastest:?}"
    );
}

// ---- sessions -------------------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_the_hash_of_the_session_token_is_stored(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let cookie = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let token = cookie.strip_prefix("shelf_session=").unwrap();
    let stored: Vec<u8> = sqlx::query_scalar("SELECT token_hash FROM sessions")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(stored, Sha256::digest(token.as_bytes()).to_vec());
    assert_ne!(stored, token.as_bytes());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn sessions_expire_after_30_days_idle_and_slide_while_used(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let cookie = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let me = |c: String| {
        let app = &app;
        async move { get_with(app, "/me", ("cookie", &c)).await.status() }
    };
    app.clock.advance(time::Duration::days(29));
    assert_eq!(me(cookie.clone()).await, 200);
    app.clock.advance(time::Duration::days(29)); // 58 days in, but used 29 days ago
    assert_eq!(me(cookie.clone()).await, 200);
    app.clock.advance(time::Duration::days(31)); // idle for 31 days
    assert_eq!(me(cookie.clone()).await, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn sessions_expire_180_days_after_login_however_active(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let cookie = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    for _ in 0..8 {
        app.clock.advance(time::Duration::days(20));
        assert_eq!(
            get_with(&app, "/me", ("cookie", &cookie)).await.status(),
            200
        );
    }
    app.clock.advance(time::Duration::days(20)); // day 180
    app.clock.advance(time::Duration::hours(1));
    assert_eq!(
        get_with(&app, "/me", ("cookie", &cookie)).await.status(),
        401
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn logout_revokes_the_session_and_clears_the_cookie(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let cookie = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let res = post_with(
        &app,
        "/auth/logout",
        &[("cookie", &cookie), ("origin", WEB_ORIGIN)],
    )
    .await;
    assert_eq!(res.status(), 204);
    let cleared = set_cookies(&res)
        .into_iter()
        .find(|c| c.starts_with("shelf_session="))
        .unwrap();
    assert!(cleared.contains("Max-Age=0"), "{cleared}");
    assert_eq!(
        get_with(&app, "/me", ("cookie", &cookie)).await.status(),
        401
    );
    assert_eq!(count(&app, "sessions").await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn logout_works_for_bearer_tokens_without_an_origin(pool: PgPool) {
    let (app, _g) = setup(pool).await;
    let token = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let auth = format!("Bearer {token}");
    assert_eq!(
        post_with(&app, "/auth/logout", &[("authorization", &auth)])
            .await
            .status(),
        204
    );
    assert_eq!(
        get_with(&app, "/me", ("authorization", &auth))
            .await
            .status(),
        401
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn removing_a_user_deletes_their_sessions(pool: PgPool) {
    let (app, _g) = setup(pool).await;
    let token = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    sqlx::query("DELETE FROM users WHERE google_sub = 'sub-m'")
        .execute(&app.db)
        .await
        .unwrap();
    assert_eq!(count(&app, "sessions").await, 0);
    let res = get_with(&app, "/me", ("authorization", &format!("Bearer {token}"))).await;
    assert_eq!(res.status(), 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn admin_accounts_cannot_be_removed_or_demoted(pool: PgPool) {
    let (app, google) = setup(pool).await;
    session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    assert!(
        sqlx::query("DELETE FROM users")
            .execute(&app.db)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("UPDATE users SET role = 'member'")
            .execute(&app.db)
            .await
            .is_err()
    );
    assert_eq!(count(&app, "users").await, 1);
}

// ---- /me: happy path, not logged in, wrong user -----------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn me_requires_login(pool: PgPool) {
    let (app, _g) = setup(pool).await;
    let res = get(app.router.clone(), "/me").await;
    assert_eq!(res.status(), 401);
    assert_eq!(json_body(res).await["code"], "unauthenticated");
    for bad in ["garbage", ""] {
        let res = get_with(&app, "/me", ("cookie", &format!("shelf_session={bad}"))).await;
        assert_eq!(res.status(), 401);
    }
    let res = get_with(&app, "/me", ("authorization", "Bearer nope")).await;
    assert_eq!(res.status(), 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn me_returns_only_the_callers_own_data(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let admin_cookie = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let member = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let mine =
        json_body(get_with(&app, "/me", ("authorization", &format!("Bearer {member}"))).await)
            .await;
    assert_eq!(mine["email"], "m@example.com");
    assert_eq!(mine["role"], "member");
    let admin = json_body(get_with(&app, "/me", ("cookie", &admin_cookie)).await).await;
    assert_eq!(admin["email"], ADMIN_EMAIL);
    assert_ne!(mine["id"], admin["id"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_bearer_header_is_not_mixed_with_a_cookie(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let cookie = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let req = Request::get("/me")
        .header("cookie", cookie)
        .header("authorization", "Bearer wrong")
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(app.router.clone(), req).await.status(), 401);
}

// ---- CSRF / CORS ----------------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn unsafe_methods_need_the_web_origin_unless_bearer(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let cookie = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    for headers in [
        vec![("cookie", cookie.as_str())],
        vec![
            ("cookie", cookie.as_str()),
            ("origin", "https://evil.example"),
        ],
        vec![("cookie", cookie.as_str()), ("origin", "null")],
    ] {
        let res = post_with(&app, "/auth/logout", &headers).await;
        assert_eq!(res.status(), 403, "{headers:?}");
        assert_eq!(json_body(res).await["code"], "forbidden");
    }
    // Rejected before doing anything: the session is still alive.
    assert_eq!(
        get_with(&app, "/me", ("cookie", &cookie)).await.status(),
        200
    );
    // An unknown route with an unsafe method is rejected too.
    assert_eq!(post_with(&app, "/nope", &[]).await.status(), 403);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn cors_allows_only_the_web_origin_with_credentials(pool: PgPool) {
    let (app, _g) = setup(pool).await;
    let preflight = |origin: &str| {
        Request::builder()
            .method("OPTIONS")
            .uri("/auth/logout")
            .header("origin", origin.to_string())
            .header("access-control-request-method", "POST")
            .body(Body::empty())
            .unwrap()
    };
    let ok = send(app.router.clone(), preflight(WEB_ORIGIN)).await;
    assert_eq!(ok.headers()["access-control-allow-origin"], WEB_ORIGIN);
    assert_eq!(ok.headers()["access-control-allow-credentials"], "true");
    let evil = send(app.router.clone(), preflight("https://evil.example")).await;
    assert!(evil.headers().get("access-control-allow-origin").is_none());

    let req = Request::get("/me")
        .header("origin", WEB_ORIGIN)
        .body(Body::empty())
        .unwrap();
    let res = send(app.router.clone(), req).await;
    assert_eq!(res.headers()["access-control-allow-origin"], WEB_ORIGIN);
    assert_eq!(res.headers()["access-control-allow-credentials"], "true");
}

// ---- rate limit -------------------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn auth_endpoints_are_rate_limited_per_ip(pool: PgPool) {
    let app = TestApp::strict(pool).await;
    let from = |ip: &str| {
        Request::get("/auth/google/start")
            .header("x-forwarded-for", format!("1.2.3.4, {ip}"))
            .body(Body::empty())
            .unwrap()
    };
    let mut last = 0;
    for _ in 0..30 {
        last = send(app.router.clone(), from("9.9.9.9"))
            .await
            .status()
            .as_u16();
        if last == 429 {
            break;
        }
    }
    assert_eq!(last, 429);
    let res = send(app.router.clone(), from("9.9.9.9")).await;
    assert_eq!(res.status(), 429);
    assert!(
        res.headers()["retry-after"]
            .to_str()
            .unwrap()
            .parse::<u64>()
            .unwrap()
            >= 1
    );
    assert_eq!(json_body(res).await["code"], "rate_limited");
    // The rightmost X-Forwarded-For entry is the client; another IP is unaffected.
    assert_eq!(
        send(app.router.clone(), from("8.8.8.8")).await.status(),
        303
    );
    // Other routes are not limited by the auth limiter.
    for _ in 0..30 {
        assert_eq!(get(app.router.clone(), "/healthz").await.status(), 200);
    }
}

// ---- access policies --------------------------------------------------------

/// The routes anyone may call. Everything else must refuse a stranger.
const OPEN: [(&str, &str); 2] = [("GET", "/healthz"), ("POST", "/auth/google/mobile")];

/// (method, path, operation) of every route in the contract.
fn operations() -> Vec<(String, String, Value)> {
    let spec = serde_json::to_value(shelf_api::openapi::spec()).unwrap();
    let mut all = Vec::new();
    for (path, item) in spec["paths"].as_object().unwrap() {
        for (method, op) in item.as_object().unwrap() {
            all.push((method.to_uppercase(), path.clone(), op.clone()));
        }
    }
    assert!(all.len() > 30, "only {} operations", all.len());
    all
}

/// The status `method path` answers to a call with these headers and no body.
async fn probe(app: &TestApp, method: &str, path: &str, headers: &[(&str, &str)]) -> u16 {
    let path = path.replace("{", "").replace("}", "");
    let mut req = Request::builder().method(method).uri(&path);
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    let req = req.body(Body::empty()).unwrap();
    send(app.router.clone(), req).await.status().as_u16()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn every_route_refuses_whom_the_contract_says_it_refuses(pool: PgPool) {
    let (app, _g) = setup(pool).await;
    for (n, (method, path, op)) in operations().into_iter().enumerate() {
        let at = format!("{method} {path}");
        if OPEN.contains(&(method.as_str(), path.as_str())) {
            assert!(op["security"].is_null(), "{at}");
            continue;
        }
        assert!(op["security"].is_array(), "{at}");
        assert!(op["responses"]["401"].is_object(), "{at}");
        let stranger = probe(&app, &method, &path, &[("origin", WEB_ORIGIN)]).await;
        assert_eq!(stranger, 401, "{at} as a stranger");

        // Without the Origin, an unsafe call gets no further than 403.
        let is_unsafe = method != "GET";
        let forged = probe(&app, &method, &path, &[]).await;
        assert_eq!(forged == 403, is_unsafe, "{at} without an Origin");

        // A new User each time: some of these calls sign the caller out.
        let (sub, email) = (format!("sub-{n}"), format!("m{n}@example.com"));
        let member = format!("Bearer {}", bearer_for(&app, &sub, &email, "member").await);
        let as_member = probe(&app, &method, &path, &[("authorization", &member)]).await;
        let admin_only = as_member == 403;
        let documented = op["responses"]["403"].is_object();
        assert_eq!(
            documented,
            admin_only || is_unsafe,
            "{at}: 403 in the contract"
        );
    }
}

#[test]
fn the_contract_lists_the_failures_any_route_can_answer() {
    for (method, path, op) in operations() {
        let at = format!("{method} {path}");
        assert!(op["responses"]["500"].is_object(), "{at}: 500");
        let limited = op["responses"]["429"].is_object();
        assert_eq!(limited, path != "/healthz", "{at}: 429");
        let has_input = op["requestBody"].is_object() || path.contains('{');
        assert_eq!(op["responses"]["400"].is_object(), has_input, "{at}: 400");
    }
}

#[tokio::test]
async fn a_route_without_a_policy_is_refused_before_it_runs() {
    let app = app_with_test_routes(Default::default());
    let res = get(app, "/no-policy").await;
    assert_eq!(res.status(), 500);
    assert!(
        res.extensions()
            .get::<shelf_api::access::Undeclared>()
            .is_some()
    );
    assert_eq!(NO_POLICY_RUNS.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_handler_that_needs_a_user_fails_closed_on_an_open_route() {
    let res = get(app_with_test_routes(Default::default()), "/wrong-policy").await;
    assert_eq!(res.status(), 500);
    let body = serde_json::to_string(&json_body(res).await).unwrap();
    assert!(!body.contains("oops"));
}

/// The extractor is evidence of the route's policy, not a second check: an
/// Admin-only handler registered for any User fails closed, Admins included,
/// so the first test that calls it finds the mistake.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_handler_under_a_signed_in_policy_fails_closed(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let router = test_routes_on(app.state.clone(), Default::default());
    let admin = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let req = Request::get("/wrong-admin")
        .header("cookie", admin)
        .body(Body::empty())
        .unwrap();
    let res = send(router, req).await;
    assert_eq!(res.status(), 500);
    let body = serde_json::to_string(&json_body(res).await).unwrap();
    assert!(!body.contains("oops"));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn admin_user_extractor_admits_only_admins(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let router = test_routes_on(app.state.clone(), Default::default());
    let admin = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let member = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let req = |h: (&str, String)| {
        Request::get("/admin-only")
            .header(h.0, h.1)
            .body(Body::empty())
            .unwrap()
    };

    assert_eq!(
        send(router.clone(), req(("cookie", admin.clone())))
            .await
            .status(),
        200
    );
    assert_eq!(
        send(
            router.clone(),
            req(("authorization", format!("Bearer {member}")))
        )
        .await
        .status(),
        403
    );
    let anon = Request::get("/admin-only").body(Body::empty()).unwrap();
    assert_eq!(send(router.clone(), anon).await.status(), 401);
    // A member route admits both.
    let m = Request::get("/member-only")
        .header("cookie", admin)
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(router, m).await.status(), 200);
}

// ---- /auth/logout: not logged in, wrong user ------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn logout_requires_login(pool: PgPool) {
    let (app, _g) = setup(pool).await;
    let res = post_with(&app, "/auth/logout", &[("origin", WEB_ORIGIN)]).await;
    assert_eq!(res.status(), 401);
    let res = post_with(
        &app,
        "/auth/logout",
        &[("origin", WEB_ORIGIN), ("cookie", "shelf_session=forged")],
    )
    .await;
    assert_eq!(res.status(), 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn logout_only_ends_the_callers_own_session(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let admin = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let member = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let member_auth = format!("Bearer {member}");

    let res = post_with(
        &app,
        "/auth/logout",
        &[("cookie", &admin), ("origin", WEB_ORIGIN)],
    )
    .await;
    assert_eq!(res.status(), 204);
    assert_eq!(
        get_with(&app, "/me", ("authorization", &member_auth))
            .await
            .status(),
        200
    );
    assert_eq!(count(&app, "sessions").await, 1);
}

// ---- mobile ID-token sign-in ----------------------------------------------

const MOBILE_AUD: &str = "test-mobile-aud";

async fn mobile(app: &TestApp, body: Value) -> axum::response::Response {
    // No Origin header: a native app has none.
    send(
        app.router.clone(),
        Request::post("/auth/google/mobile")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap(),
    )
    .await
}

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
    assert!(body["expires_at"].is_string());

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
        let (status, headers, bytes) = describe(res).await;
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

// ---- Google is down -----------------------------------------------------------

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
