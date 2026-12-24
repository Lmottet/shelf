//! Who may call what: access policies, CSRF/CORS, rate limits and the Admin
//! account's protection.

use super::*;
use shelf_api::router::Limits;

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn admin_accounts_cannot_be_removed_or_demoted(pool: PgPool) {
    let (app, google) = setup(pool).await;
    session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    for (statement, message) in [
        ("DELETE FROM users", "admin users cannot be removed"),
        (
            "UPDATE users SET role = 'member'",
            "admin users cannot be demoted",
        ),
    ] {
        let error = sqlx::query(statement).execute(&app.db).await.unwrap_err();
        let error = error.as_database_error().expect("the database refused");
        // restrict_violation, raised by the trigger itself.
        assert_eq!(error.code().as_deref(), Some("23001"), "{statement}");
        assert_eq!(error.message(), message);
    }
    assert_eq!(count(&app, "users").await, 1);
}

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
    let unknown = Request::post("/nope").body(Body::empty()).unwrap();
    let res = send_unchecked(app.router.clone(), unknown).await;
    assert_eq!(res.status(), 403);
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
    let ok = send_unchecked(app.router.clone(), preflight(WEB_ORIGIN)).await;
    assert_eq!(ok.headers()["access-control-allow-origin"], WEB_ORIGIN);
    assert_eq!(ok.headers()["access-control-allow-credentials"], "true");
    let evil = send_unchecked(app.router.clone(), preflight("https://evil.example")).await;
    assert!(evil.headers().get("access-control-allow-origin").is_none());

    let req = Request::get("/me")
        .header("origin", WEB_ORIGIN)
        .body(Body::empty())
        .unwrap();
    let res = send(app.router.clone(), req).await;
    assert_eq!(res.headers()["access-control-allow-origin"], WEB_ORIGIN);
    assert_eq!(res.headers()["access-control-allow-credentials"], "true");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_auth_endpoints_are_rate_limited_per_ip(pool: PgPool) {
    let app = TestApp::strict(pool).await;
    let from = |ip: &str| {
        Request::get("/auth/google/start")
            .header("x-forwarded-for", format!("1.2.3.4, {ip}"))
            .body(Body::empty())
            .unwrap()
    };
    // A burst of exactly 10; the next token takes 6 s.
    for n in 1..=10 {
        let res = send(app.router.clone(), from("9.9.9.9")).await;
        assert_eq!(res.status(), 303, "request {n}");
    }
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
    // Signing out is under the same limit.
    let logout = Request::post("/auth/logout")
        .header("x-forwarded-for", "9.9.9.9")
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(app.router.clone(), logout).await.status(), 429);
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

/// The routes anyone may call. Everything else must refuse a stranger.
const OPEN: [(&str, &str); 5] = [
    ("GET", "/healthz"),
    ("GET", "/healthz/bot"),
    ("POST", "/auth/google/mobile"),
    ("GET", "/blog/posts"),
    ("GET", "/blog/posts/{slug}"),
];

/// A floor under the size of the contract, so that the sweeps below cannot pass
/// by looking at almost nothing.
const MIN_OPERATIONS: usize = 31;

/// (method, path, operation) of every route in the contract.
fn operations() -> Vec<(String, String, Value)> {
    let spec = serde_json::to_value(shelf_api::openapi::spec()).unwrap();
    let mut all = Vec::new();
    for (path, item) in spec["paths"].as_object().unwrap() {
        for (method, op) in item.as_object().unwrap() {
            all.push((method.to_uppercase(), path.clone(), op.clone()));
        }
    }
    assert!(all.len() >= MIN_OPERATIONS, "only {} operations", all.len());
    all
}

/// The status `method path` answers to a call with these headers and no body.
async fn probe(app: &TestApp, method: &str, path: &str, headers: &[(&str, &str)]) -> u16 {
    let path = path.replace(['{', '}'], "");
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
        assert_eq!(limited, !path.starts_with("/healthz"), "{at}: 429");
        let has_input = op["requestBody"].is_object() || op["parameters"].is_array();
        assert_eq!(op["responses"]["400"].is_object(), has_input, "{at}: 400");
    }
}

#[tokio::test]
async fn a_route_without_a_policy_is_refused_before_it_runs() {
    let app = app_with_test_routes(Limits::default());
    let res = get_unchecked(app, "/no-policy").await;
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
    let res = get_unchecked(app_with_test_routes(Limits::default()), "/wrong-policy").await;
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
    let router = test_routes_on(app.state.clone(), Limits::default());
    let admin = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let req = Request::get("/wrong-admin")
        .header("cookie", admin)
        .body(Body::empty())
        .unwrap();
    let res = send_unchecked(router, req).await;
    assert_eq!(res.status(), 500);
    let body = serde_json::to_string(&json_body(res).await).unwrap();
    assert!(!body.contains("oops"));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn admin_user_extractor_admits_only_admins(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let router = test_routes_on(app.state.clone(), Limits::default());
    let admin = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let member = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let req = |h: (&str, String)| {
        Request::get("/admin-only")
            .header(h.0, h.1)
            .body(Body::empty())
            .unwrap()
    };

    assert_eq!(
        send_unchecked(router.clone(), req(("cookie", admin.clone())))
            .await
            .status(),
        200
    );
    assert_eq!(
        send_unchecked(
            router.clone(),
            req(("authorization", format!("Bearer {member}")))
        )
        .await
        .status(),
        403
    );
    let anon = Request::get("/admin-only").body(Body::empty()).unwrap();
    assert_eq!(send_unchecked(router.clone(), anon).await.status(), 401);
    // A member route admits both.
    let m = Request::get("/member-only")
        .header("cookie", admin)
        .body(Body::empty())
        .unwrap();
    assert_eq!(send_unchecked(router, m).await.status(), 200);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_bearer_scheme_is_matched_in_any_case(pool: PgPool) {
    let (app, _g) = setup(pool).await;
    let token = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let auth = format!("bearer {token}");
    let res = get_with(&app, "/me", ("authorization", &auth)).await;
    assert_eq!(res.status(), 200);
    // No Origin: exempt, as any bearer call is.
    let res = post_with(&app, "/auth/logout", &[("authorization", &auth)]).await;
    assert_eq!(res.status(), 204);
    let res = get_with(&app, "/me", ("authorization", &auth)).await;
    assert_eq!(res.status(), 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn another_authorization_scheme_does_not_skip_the_origin_check(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let cookie = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let headers = [("cookie", cookie.as_str()), ("authorization", "Basic abc")];
    let res = post_with(&app, "/auth/logout", &headers).await;
    assert_eq!(res.status(), 403);
}
