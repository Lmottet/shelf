use crate::support::*;
use axum::{body::Body, http::Request};
use shelf_api::{ratelimit::RateLimiter, router::Limits};
use std::time::{Duration, Instant};

#[tokio::test]
async fn healthz_reports_ok_and_the_commit_sha() {
    let res = get(app(), "/healthz").await;
    assert_eq!(res.status(), 200);
    let body = json_body(res).await;
    assert_eq!(body, serde_json::json!({"status": "ok", "sha": TEST_SHA}));
}

/// A monitor must be answered whatever else its address is doing. The router
/// keeps production's limiter (a burst of 50), and HEAD is what some monitors
/// send.
#[tokio::test]
async fn health_probes_are_not_rate_limited() {
    let app = app();
    for _ in 0..60 {
        assert_eq!(get(app.clone(), "/healthz/bot").await.status(), 200);
    }
    let head = Request::head("/healthz/bot").body(Body::empty()).unwrap();
    assert_eq!(send_unchecked(app, head).await.status(), 200);
}

fn assert_problem(body: &serde_json::Value, status: u16, code: &str) {
    assert_eq!(body["status"], status);
    assert_eq!(body["code"], code);
    assert!(body["title"].is_string());
    assert!(body["detail"].is_string());
    assert!(body["type"].is_string());
    assert!(body["request_id"].as_str().is_some_and(|s| !s.is_empty()));
}

#[tokio::test]
async fn unknown_route_is_problem_json_with_matching_request_id() {
    let res = get_unchecked(app(), "/nope").await;
    assert_eq!(res.status(), 404);
    assert_eq!(res.headers()["content-type"], "application/problem+json");
    let header_id = res.headers()["x-request-id"].to_str().unwrap().to_string();
    let body = json_body(res).await;
    assert_problem(&body, 404, "not_found");
    assert_eq!(body["request_id"], header_id.as_str());
}

#[tokio::test]
async fn the_web_app_can_read_how_long_to_wait() {
    let req = Request::get("/nope")
        .header("origin", "http://localhost:5173")
        .body(Body::empty())
        .unwrap();
    let res = send_unchecked(app(), req).await;
    let exposed = res.headers()["access-control-expose-headers"]
        .to_str()
        .unwrap();
    assert!(
        exposed.split(',').any(|name| name == "retry-after"),
        "{exposed}"
    );
}

#[tokio::test]
async fn wrong_method_is_problem_json() {
    let req = Request::post("/healthz")
        .header("origin", "http://localhost:5173")
        .body(Body::empty())
        .unwrap();
    let res = send_unchecked(app(), req).await;
    assert_eq!(res.status(), 405);
    assert_problem(&json_body(res).await, 405, "method_not_allowed");
}

#[tokio::test]
async fn a_sane_incoming_request_id_is_propagated_and_a_hostile_one_replaced() {
    let req = Request::get("/nope")
        .header("x-request-id", "client-id-42")
        .body(Body::empty())
        .unwrap();
    let res = send_unchecked(app(), req).await;
    assert_eq!(res.headers()["x-request-id"], "client-id-42");
    assert_eq!(json_body(res).await["request_id"], "client-id-42");

    let req = Request::get("/nope")
        .header("x-request-id", "bad id\twith spaces")
        .body(Body::empty())
        .unwrap();
    let res = send_unchecked(app(), req).await;
    assert_ne!(res.headers()["x-request-id"], "bad id\twith spaces");
}

#[tokio::test]
async fn a_panicking_handler_becomes_the_generic_500() {
    let res = get_unchecked(app_with_test_routes(Limits::default()), "/boom").await;
    assert_eq!(res.status(), 500);
    assert_eq!(res.headers()["content-type"], "application/problem+json");
    let text = serde_json::to_string(&json_body(res).await).unwrap();
    assert!(!text.contains("kaboom"), "panic message leaked: {text}");
    let body: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_problem(&body, 500, "internal");
}

#[tokio::test]
async fn security_headers_are_on_every_response() {
    for res in [
        get(app(), "/healthz").await,
        get_unchecked(app(), "/nope").await,
        get_unchecked(app_with_test_routes(Limits::default()), "/boom").await,
    ] {
        let h = res.headers();
        assert_eq!(h["x-content-type-options"], "nosniff");
        assert_eq!(h["referrer-policy"], "no-referrer");
        assert_eq!(
            h["content-security-policy"],
            "default-src 'none'; frame-ancestors 'none'"
        );
        assert_eq!(h["strict-transport-security"], "max-age=31536000");
        assert_eq!(h["cache-control"], "no-store");
    }
}

#[tokio::test]
async fn oversized_bodies_are_rejected_as_problem_json() {
    let limits = Limits {
        max_body_bytes: 1024,
        ..Limits::default()
    };
    let app = app_with_test_routes(limits);

    let ok = Request::post("/echo")
        .header("origin", "http://localhost:5173")
        .body(Body::from(vec![b'a'; 1024]))
        .unwrap();
    assert_eq!(send_unchecked(app.clone(), ok).await.status(), 200);

    let big = Request::post("/echo")
        .header("origin", "http://localhost:5173")
        .body(Body::from(vec![b'a'; 1025]))
        .unwrap();
    let res = send_unchecked(app, big).await;
    assert_eq!(res.status(), 413);
    assert_problem(&json_body(res).await, 413, "payload_too_large");
}

#[tokio::test]
async fn slow_requests_time_out_as_problem_json() {
    let limits = Limits {
        timeout: Duration::from_millis(30),
        ..Limits::default()
    };
    let res = get_unchecked(app_with_test_routes(limits), "/slow").await;
    assert_eq!(res.status(), 503);
    assert_problem(&json_body(res).await, 503, "timeout");
}

#[tokio::test]
async fn concurrency_is_capped() {
    let limits = Limits {
        max_concurrency: 1,
        ..Limits::default()
    };
    let app = app_with_test_routes(limits);
    let start = Instant::now();
    let (a, b) = tokio::join!(
        get_unchecked(app.clone(), "/slow"),
        get_unchecked(app.clone(), "/slow")
    );
    assert_eq!(a.status(), 200);
    assert_eq!(b.status(), 200);
    assert!(
        start.elapsed() >= Duration::from_millis(300),
        "requests ran in parallel"
    );
}

#[tokio::test]
async fn timing_time_spent_queueing_counts_against_the_timeout() {
    let limits = Limits {
        timeout: Duration::from_millis(400),
        max_concurrency: 1,
        ..Limits::default()
    };
    // `/slow` takes 150 ms, so the one slot serves about two within 400 ms.
    let app = app_with_test_routes(limits);
    let start = Instant::now();
    let all =
        futures_util::future::join_all((0..10).map(|_| get_unchecked(app.clone(), "/slow"))).await;
    assert!(
        start.elapsed() < Duration::from_millis(1000),
        "queued requests outlived the timeout: {:?}",
        start.elapsed()
    );
    assert!(all.iter().any(|r| r.status() == 200));
    assert!(all.iter().any(|r| r.status() == 503));
}

#[tokio::test]
async fn timing_healthz_answers_while_every_slot_is_taken() {
    let limits = Limits {
        timeout: Duration::from_millis(200),
        max_concurrency: 0,
        ..Limits::default()
    };
    let app = shelf_api::router::build_router_with(unreachable_state(), limits);
    let health = tokio::time::timeout(Duration::from_secs(1), get(app, "/healthz")).await;
    assert_eq!(health.expect("healthz must not queue").status(), 200);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn unreadable_input_says_what_is_wrong(pool: sqlx::PgPool) {
    let app = TestApp::new(pool).await;
    let ann = bearer_for(&app, "sub-ann", "ann@example.com", "member").await;
    let patch = async |content_type: &str, body: &str| {
        let req = Request::patch("/me")
            .header("authorization", format!("Bearer {ann}"))
            .header("content-type", content_type)
            .body(Body::from(body.to_string()))
            .unwrap();
        let res = send(app.router.clone(), req).await;
        assert_eq!(res.headers()["content-type"], "application/problem+json");
        json_body(res).await
    };

    // Well-formed JSON of the wrong shape is a validation error like any other.
    let body = patch("application/json", r#"{"display_name": 7}"#).await;
    assert_problem(&body, 422, "validation");
    let detail = body["detail"].as_str().unwrap();
    assert!(detail.contains("display_name"), "{detail}");

    let body = patch("application/json", "{").await;
    assert_problem(&body, 400, "malformed_json");
    let body = patch("text/plain", "{}").await;
    assert_problem(&body, 415, "unsupported_media_type");

    let (_, body) = api(&app, "GET", "/editions/not-a-uuid", Some(&ann), None).await;
    assert_problem(&body, 400, "bad_request");
    let detail = body["detail"].as_str().unwrap();
    assert!(detail.contains("not-a-uuid"), "{detail}");
}

#[test]
fn server_refuses_to_start_and_names_every_bad_variable() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_server"))
        .env_clear()
        .env("PORT", "not-a-port")
        .current_dir(std::env::temp_dir()) // keep dotenvy away from any local .env
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    for name in [
        "DATABASE_URL",
        "WEB_ORIGIN",
        "GOOGLE_CLIENT_SECRET",
        "ADMIN_EMAILS",
        "PORT",
    ] {
        assert!(stderr.contains(name), "{name} not named in:\n{stderr}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn router_boots_on_a_per_test_database(pool: sqlx::PgPool) {
    let app = TestApp::new(pool).await;
    let res = get(app.router.clone(), "/healthz").await;
    assert_eq!(res.status(), 200);
    // The test database is real and migrated: citext is installed.
    let (same,): (bool,) = sqlx::query_as("SELECT 'A@x.io'::citext = 'a@X.io'::citext")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert!(same);
    assert_eq!(shelf_api::db::ping(&app.db).await.unwrap(), 1);
}

#[tokio::test]
async fn healthz_answers_while_postgres_is_unreachable() {
    // The pool points at a closed port; /healthz must not need it.
    let res = get(app(), "/healthz").await;
    assert_eq!(res.status(), 200);
    assert!(shelf_api::db::ping(&unreachable_pool()).await.is_err());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn external_client_base_url_can_point_at_the_mock_server(pool: sqlx::PgPool) {
    use wiremock::{
        Mock, ResponseTemplate,
        matchers::{method, path},
    };

    let app = TestApp::new(pool).await;
    Mock::given(method("GET"))
        .and(path("/openlibrary/isbn/9780140328721.json"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"title": "Fantastic Mr Fox"})),
        )
        .mount(&app.mock)
        .await;

    // What a client does: join a path onto the configured base URL.
    let url = app
        .config
        .open_library_base_url
        .join("isbn/9780140328721.json")
        .unwrap();
    let body: serde_json::Value = reqwest::get(url).await.unwrap().json().await.unwrap();
    assert_eq!(body["title"], "Fantastic Mr Fox");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn mock_server_can_delay_responses(pool: sqlx::PgPool) {
    use std::time::Duration;
    use wiremock::{Mock, ResponseTemplate, matchers::any};

    let app = TestApp::new(pool).await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_millis(500)))
        .mount(&app.mock)
        .await;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(100))
        .build()
        .unwrap();
    let err = client
        .get(app.config.google_jwks_url.clone())
        .send()
        .await
        .unwrap_err();
    assert!(err.is_timeout());
}

#[tokio::test]
async fn a_global_per_ip_limit_answers_429_but_spares_healthz() {
    let mut state = unreachable_state();
    state.ip_limiter = std::sync::Arc::new(RateLimiter::new(3, Duration::from_secs(60)));
    let router = shelf_api::router::build_router(state);
    let from = |ip: &str, path: &str| {
        Request::get(path.to_string())
            .header("x-forwarded-for", format!("9.9.9.9, {ip}"))
            .body(Body::empty())
            .unwrap()
    };
    for _ in 0..3 {
        let res = send_unchecked(router.clone(), from("1.1.1.1", "/nope")).await;
        assert_eq!(res.status(), 404);
    }
    let res = send_unchecked(router.clone(), from("1.1.1.1", "/nope")).await;
    assert_eq!(res.status(), 429);
    assert!(res.headers().contains_key("retry-after"));
    assert_eq!(res.headers()["content-type"], "application/problem+json");
    // Keep-alive pings are never throttled, and other IPs are independent.
    for _ in 0..10 {
        let res = send(router.clone(), from("1.1.1.1", "/healthz")).await;
        assert_eq!(res.status(), 200);
    }
    let res = send_unchecked(router.clone(), from("2.2.2.2", "/nope")).await;
    assert_eq!(res.status(), 404);
}

#[tokio::test]
async fn visitors_behind_one_proxy_hop_are_limited_apart() {
    let mut state = unreachable_state();
    state.ip_limiter = std::sync::Arc::new(RateLimiter::new(1, Duration::from_secs(60)));
    let router = shelf_api::router::build_router(state);
    let from = |ip: &str| {
        Request::get("/nope")
            .header("cf-connecting-ip", ip)
            .header("x-forwarded-for", format!("{ip}, 9.9.9.9"))
            .body(Body::empty())
            .unwrap()
    };
    for (ip, status) in [("1.1.1.1", 404), ("2.2.2.2", 404), ("1.1.1.1", 429)] {
        let res = send_unchecked(router.clone(), from(ip)).await;
        assert_eq!(res.status(), status, "{ip}");
    }
}

/// Their values are pinned beside the limiter; this pins which one goes where.
#[tokio::test]
async fn the_app_is_built_with_the_production_rate_limiters() {
    let state = unreachable_state();
    let unused = |l: &RateLimiter| format!("{l:?}");
    assert_eq!(
        unused(&state.ip_limiter),
        unused(&RateLimiter::ip_default())
    );
    assert_eq!(
        unused(&state.auth_limiter),
        unused(&RateLimiter::auth_default())
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_exhausted_pool_answers_503_with_retry_after(pool: sqlx::PgPool) {
    let mut app = TestApp::new(pool.clone()).await;
    let ann = bearer_for(&app, "sub-ann", "ann@example.com", "member").await;

    let small = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(1))
        .connect_with(pool.connect_options().as_ref().clone())
        .await
        .unwrap();
    app.state.db = small.clone();
    app.router = shelf_api::router::build_router(app.state.clone());
    let held = small.acquire().await.unwrap();

    let res = api_raw(&app, "GET", "/me", Some(&ann), None).await;

    assert_eq!(res.status(), 503);
    assert_eq!(res.headers()["retry-after"], "5");
    assert_problem(&json_body(res).await, 503, "unavailable");
    drop(held);
    small.close().await;
}

/// Postgres text holds no NUL, so one is the sender's mistake, not ours.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_nul_character_is_refused_wherever_it_is_sent(pool: sqlx::PgPool) {
    use serde_json::json;

    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "T").await;
    let nul = "a\0b";
    let typed = json!([{ "name": nul }]);
    let manual = json!({ "title": "T", "format": "ebook" });
    let (_, mine) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(manual)).await;
    let mine = format!("/editions/{}", mine["id"].as_str().unwrap());
    let body = json!({ "name": "S" });
    let (_, series) = api(&u.app, "POST", "/series", Some(&u.ann), Some(body)).await;
    let series = series["id"].as_str().unwrap();
    let body = json!({ "authors": [{ "name": "A" }] });
    let shared = format!("/editions/{shared}");
    let (_, ed) = api(&u.app, "PATCH", &shared, Some(&u.admin), Some(body)).await;
    let author = format!("/authors/{}", ed["authors"][0]["id"].as_str().unwrap());

    for (method, path, token, body) in [
        ("GET", "/authors?q=a%00b".to_string(), &u.ann, None),
        ("GET", "/series?q=%00".to_string(), &u.ann, None),
        (
            "POST",
            "/series".to_string(),
            &u.ann,
            Some(json!({ "name": nul })),
        ),
        (
            "PATCH",
            format!("/series/{series}"),
            &u.ann,
            Some(json!({ "name": nul })),
        ),
        ("PATCH", author, &u.admin, Some(json!({ "name": nul }))),
        (
            "POST",
            "/editions".to_string(),
            &u.ann,
            Some(json!({ "title": "T", "format": "ebook", "authors": typed })),
        ),
        (
            "POST",
            "/editions".to_string(),
            &u.ann,
            Some(json!({ "title": nul, "format": "ebook" })),
        ),
        (
            "PATCH",
            shared.clone(),
            &u.admin,
            Some(json!({ "authors": typed })),
        ),
        (
            "PATCH",
            shared.clone(),
            &u.admin,
            Some(json!({ "title": nul })),
        ),
        (
            "PATCH",
            mine.clone(),
            &u.admin,
            Some(json!({ "authors": typed })),
        ),
        (
            "PUT",
            format!("{shared}/series/{series}"),
            &u.ann,
            Some(json!({ "label": nul })),
        ),
    ] {
        let (status, answer) = api(&u.app, method, &path, Some(token), body).await;
        assert_eq!(
            (status, &answer["code"]),
            (422, &json!("validation")),
            "{method} {path} {answer}"
        );
    }

    // A backslash followed by "u0000" is ordinary text.
    let body = json!({ "name": "\\u0000 %00" });
    let (status, s) = api(&u.app, "POST", "/series", Some(&u.ann), Some(body)).await;
    assert_eq!(status, 201, "{s}");
}
