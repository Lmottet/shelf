//! No PII in logs (AGENTS.md, spec story 60): everything written while people
//! sign in and write notes is captured and searched for what must not be there.

use std::{
    cell::RefCell,
    io,
    sync::{Arc, Mutex, Once},
    time::Duration,
};

use crate::support::*;
use axum::{body::Body, http::Request};
use serde_json::json;
use shelf_api::{report::Reports, router::Limits};
use sqlx::PgPool;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

type Buffer = Arc<Mutex<Vec<u8>>>;

thread_local! {
    /// Where this thread's log lines go. `#[sqlx::test]` runs a test and the
    /// requests it sends on one thread, so other tests' lines stay out.
    static CAPTURE: RefCell<Option<Buffer>> = const { RefCell::new(None) };
}

struct ThisThread;

impl io::Write for ThisThread {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        CAPTURE.with_borrow(|buffer| {
            if let Some(buffer) = buffer {
                buffer.lock().unwrap().extend_from_slice(line);
            }
        });
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Capture what the server's default filter would write, and report as the
/// server does for a test that asks to (`reports`). The subscriber is the
/// process's one global, so that no callsite is cached as disabled.
pub(crate) fn capture() -> Buffer {
    static SUBSCRIBE: Once = Once::new();
    SUBSCRIBE.call_once(|| {
        tracing_subscriber::fmt()
            .with_env_filter(EnvFilter::new("info,sqlx=warn"))
            .with_ansi(false)
            .with_writer(|| ThisThread)
            .finish()
            .with(Reports::to(crate::reports::client))
            .init();
    });
    let buffer = Buffer::default();
    CAPTURE.set(Some(buffer.clone()));
    buffer
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn signing_in_and_writing_notes_logs_no_personal_data(pool: PgPool) {
    let logs = capture();
    let app = TestApp::new(pool.clone()).await;
    let google = FakeGoogle::mount(&app).await;
    let mut secrets = vec![
        "admin@example.com".to_string(),
        "stranger@example.com".to_string(),
    ];

    // Web sign-in.
    let attempt = start(&app, None).await;
    let token = IdToken::new("sub-admin", "admin@example.com")
        .nonce(&attempt.nonce)
        .sign();
    let code = google.authorize(&attempt.challenge, token.clone());
    let signed_in = callback(&app, Some(&attempt.cookie), &code, &attempt.state).await;
    let session = cookie_pair(&signed_in, "shelf_session").expect("signed in");
    let value = |pair: &str| pair.split_once('=').unwrap().1.to_string();
    secrets.extend([token, code, value(&session), value(&attempt.cookie)]);

    // A failed callback.
    let attempt = start(&app, None).await;
    let token = IdToken::new("sub-x", "stranger@example.com")
        .nonce(&attempt.nonce)
        .sign();
    let code = google.authorize(&attempt.challenge, token.clone());
    let refused = callback(&app, Some(&attempt.cookie), &code, &attempt.state).await;
    assert!(cookie_pair(&refused, "shelf_session").is_none());
    secrets.extend([token, code, value(&attempt.cookie)]);

    // Mobile sign-in.
    let token = IdToken::new("sub-admin", "admin@example.com")
        .aud("test-mobile-aud")
        .sign();
    let (status, body) = api(
        &app,
        "POST",
        "/auth/google/mobile",
        None,
        Some(json!({ "id_token": token })),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let bearer = body["token"].as_str().unwrap().to_string();

    // A notes PATCH.
    let edition = shared_edition(&pool, "9780140328721", "Book").await;
    let (status, item) = api(
        &app,
        "POST",
        "/me/library/items",
        Some(&bearer),
        Some(json!({ "edition_id": edition.to_string(), "ownership": "owned" })),
    )
    .await;
    assert_eq!(status, 201, "{item}");
    let notes = "lent to my neighbour, do not tell";
    let (status, body) = api(
        &app,
        "PATCH",
        &format!("/me/library/items/{}", item["id"].as_str().unwrap()),
        Some(&bearer),
        Some(json!({ "notes": notes })),
    )
    .await;
    assert_eq!(status, 200, "{body}");

    // A Loan to a typed name.
    let name = "Cousin Philomena";
    let (status, body) = api(
        &app,
        "POST",
        &format!("/me/library/items/{}/loans", item["id"].as_str().unwrap()),
        Some(&bearer),
        Some(json!({ "name": name })),
    )
    .await;
    assert_eq!(status, 201, "{body}");

    // A Loan to a User: the borrower reads it and returns it.
    let (lender, borrower_name) = ("Philippa Quill", "Zebulon Quist");
    let borrower = bearer_for(&app, "sub-bo", "bo@example.com", "member").await;
    let body = json!({ "display_name": lender });
    let (status, me) = api(&app, "PATCH", "/me", Some(&bearer), Some(body)).await;
    assert_eq!(status, 200, "{me}");
    let body = json!({ "display_name": borrower_name });
    let (status, them) = api(&app, "PATCH", "/me", Some(&borrower), Some(body)).await;
    assert_eq!(status, 200, "{them}");
    let edition = shared_edition(&pool, "9780306406157", "Other").await;
    let body = json!({ "edition_id": edition.to_string(), "ownership": "owned" });
    let (status, lent) = api(&app, "POST", "/me/library/items", Some(&bearer), Some(body)).await;
    assert_eq!(status, 201, "{lent}");
    let path = format!("/me/library/items/{}/loans", lent["id"].as_str().unwrap());
    // A borrower is in the lender’s Circle; the Google sign-in above joined no club.
    let lender_id = me["id"].as_str().unwrap().parse().unwrap();
    join_test_club(&app, lender_id, false).await;
    let body = json!({ "borrower_id": them["id"] });
    let (status, loan) = api(&app, "POST", &path, Some(&bearer), Some(body)).await;
    assert_eq!(status, 201, "{loan}");
    let (status, list) = api(&app, "GET", "/me/loans/borrowed", Some(&borrower), None).await;
    assert_eq!(status, 200, "{list}");
    let path = format!("/me/loans/{}/return", loan["id"].as_str().unwrap());
    let (status, body) = api(&app, "POST", &path, Some(&borrower), Some(json!({}))).await;
    assert_eq!(status, 200, "{body}");
    let personal = [lender, borrower_name, "bo@example.com"].map(String::from);
    secrets.extend(personal);
    secrets.extend([token, bearer, borrower, notes.to_string(), name.to_string()]);

    let logs = String::from_utf8(logs.lock().unwrap().clone()).unwrap();
    // The capture works, so silence about a secret means something.
    for expected in ["web sign-in refused", "/auth/google/mobile", "PATCH"] {
        assert!(logs.contains(expected), "{expected} not captured");
    }
    for (n, secret) in secrets.iter().enumerate() {
        // Only the position: the message ends up in CI's log.
        assert!(!logs.contains(secret), "secret #{n} (from 0) was logged");
    }
}

#[tokio::test]
async fn health_probes_are_left_out_of_the_request_log() {
    let logs = capture();
    let state = unreachable_state_with(&[("DISCORD_BOT_TOKEN", "test-token")]);
    let router = shelf_api::router::build_router(state.clone());
    assert_eq!(get(router.clone(), "/healthz").await.status(), 200);
    assert_eq!(get(router.clone(), "/healthz/bot").await.status(), 200);
    state.clock.advance(time::Duration::minutes(6));
    assert_eq!(get(router.clone(), "/healthz/bot").await.status(), 503);
    assert_eq!(get(router, "/me").await.status(), 401);

    let logs = String::from_utf8(logs.lock().unwrap().clone()).unwrap();
    assert!(logs.contains("route=\"/me\""), "nothing captured: {logs}");
    assert!(!logs.contains("healthz"), "{logs}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn lines_of_an_authenticated_request_name_the_user_and_nothing_else(pool: PgPool) {
    let logs = capture();
    let app = TestApp::new(pool.clone()).await;
    let google = FakeGoogle::mount(&app).await;
    let cookie = session_for(&app, &google, "sub-admin", "admin@example.com").await;
    let token = bearer_for(&app, "sub-bo", "bo@example.com", "member").await;
    let bearer = format!("Bearer {token}");
    let id_of = |email: &'static str| {
        sqlx::query_scalar::<_, uuid::Uuid>("SELECT id FROM users WHERE email = $1")
            .bind(email)
            .fetch_one(&pool)
    };
    let admin = id_of("admin@example.com").await.unwrap();
    let member = id_of("bo@example.com").await.unwrap();
    let call = async |path: &str, request_id: &str, credential: Option<(&str, &str)>| {
        let mut req = Request::get(path).header("x-request-id", request_id);
        if let Some((name, value)) = credential {
            req = req.header(name, value);
        }
        let res = send(app.router.clone(), req.body(Body::empty()).unwrap()).await;
        res.status().as_u16()
    };

    let by_cookie = Some(("cookie", cookie.as_str()));
    let by_bearer = Some(("authorization", bearer.as_str()));
    assert_eq!(call("/me", "by-cookie", by_cookie).await, 200);
    assert_eq!(call("/me", "by-bearer", by_bearer).await, 200);
    assert_eq!(call("/me", "no-credential", None).await, 401);
    let unknown = Some(("authorization", "Bearer not-a-session"));
    assert_eq!(call("/me", "unknown-session", unknown).await, 401);
    // Open to anyone, so who calls is never looked up.
    assert_eq!(call("/blog/posts", "public", by_bearer).await, 200);
    // A signed-in request that fails.
    sqlx::query("ALTER TABLE tags RENAME TO tags_gone")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(call("/tags", "failing", by_bearer).await, 500);

    // A request that warns from the task it hands its work to: the content the
    // bot holds cannot be reloaded after the write.
    sqlx::query("ALTER TABLE songs RENAME TO songs_gone")
        .execute(&pool)
        .await
        .unwrap();
    let trigger = json!({
        "keywords": ["hello"], "reply": "hi", "all_guilds": true, "guild_ids": [],
    });
    let req = Request::post("/discord/triggers")
        .header("x-request-id", "handed-on")
        .header("cookie", &cookie)
        .header("origin", WEB_ORIGIN)
        .header("content-type", "application/json")
        .body(Body::from(trigger.to_string()))
        .unwrap();
    assert_eq!(send(app.router.clone(), req).await.status(), 201);

    let logs = String::from_utf8(logs.lock().unwrap().clone()).unwrap();
    let lines = |request_id: &str| {
        let mark = format!("request_id={request_id}");
        let found: Vec<&str> = logs.lines().filter(|l| l.contains(&mark)).collect();
        assert!(!found.is_empty(), "no line for {request_id}");
        found
    };
    // The span is matched up to its closing brace: the id is all it says of them.
    for (request_id, user) in [
        ("by-cookie", admin),
        ("by-bearer", member),
        ("failing", member),
        ("handed-on", admin),
    ] {
        let id = format!("request{{request_id={request_id} route=");
        let who = format!(" user_id={user}}}:");
        for line in lines(request_id) {
            assert!(line.contains(&id) && line.contains(&who), "{line}");
        }
    }
    let reload = "Discord content not reloaded";
    let handed_on = lines("handed-on");
    assert!(
        handed_on.iter().any(|l| l.contains(reload)),
        "{handed_on:?}"
    );
    let failing = lines("failing");
    assert!(failing.iter().any(|l| l.contains(" ERROR ")), "{failing:?}");
    for request_id in ["no-credential", "unknown-session", "public"] {
        for line in lines(request_id) {
            assert!(!line.contains("user_id"), "{line}");
        }
    }
}

/// The captured lines of one request, which must have some.
fn lines_of(logs: &Buffer, request_id: &str) -> Vec<String> {
    let mark = format!("request_id={request_id}");
    let found: Vec<String> = text(logs)
        .lines()
        .filter(|l| l.contains(&mark))
        .map(str::to_owned)
        .collect();
    assert!(!found.is_empty(), "no line for {request_id}");
    found
}

pub(crate) fn text(logs: &Buffer) -> String {
    String::from_utf8(logs.lock().unwrap().clone()).unwrap()
}

/// The lines written at `ERROR`.
pub(crate) fn errors(logs: &Buffer) -> Vec<String> {
    let text = text(logs);
    let errors = text.lines().filter(|l| l.contains(" ERROR "));
    errors.map(str::to_owned).collect()
}

fn asking(path: &str, request_id: &str, token: &str) -> Request<Body> {
    Request::get(path)
        .header("x-request-id", request_id)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn two_bugs_behind_the_same_500_are_told_apart(pool: PgPool) {
    let logs = capture();
    let app = TestApp::new(pool.clone()).await;
    let token = bearer_for(&app, "sub-admin", "admin@example.com", "admin").await;
    let secret = "Tante Ursule's secret shelf";
    let body = json!({ "name": secret, "is_spoiler": false, "color": "#112233" });
    let (status, tag) = api(&app, "POST", "/tags", Some(&token), Some(body)).await;
    assert_eq!(status, 201, "{tag}");

    for (request_id, breaking) in [
        ("column", "ALTER TABLE tags RENAME COLUMN name TO name_gone"),
        ("table", "ALTER TABLE tags RENAME TO tags_gone"),
    ] {
        sqlx::query(breaking).execute(&pool).await.unwrap();
        let res = send(app.router.clone(), asking("/tags", request_id, &token)).await;
        assert_eq!(res.status(), 500);
    }

    // A request that fails while carrying what was typed.
    let req = Request::post("/tags")
        .header("x-request-id", "typed")
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(Body::from(
            json!({ "name": secret, "is_spoiler": false, "color": "#112233" }).to_string(),
        ))
        .unwrap();
    assert_eq!(send(app.router.clone(), req).await.status(), 500);
    lines_of(&logs, "typed");

    for (request_id, kind) in [("column", "database:42703"), ("table", "database:42P01")] {
        let lines = lines_of(&logs, request_id);
        let kind = format!("error_kind={kind}");
        assert!(
            lines.iter().any(|l| l.contains(" ERROR ")
                && l.contains("internal error")
                && l.contains(&kind)),
            "{lines:?}"
        );
    }
    assert!(!text(&logs).contains(secret), "a typed name was logged");
}

#[tokio::test]
async fn a_database_that_gives_no_connection_is_an_error() {
    let logs = capture();
    let router = shelf_api::router::build_router(unreachable_state());
    let res = send(router, asking("/me", "no-database", "a-token")).await;
    assert_eq!(res.status(), 503);
    let errors = errors(&logs);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].contains("error_kind=database:pool_timed_out"),
        "{errors:?}"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn google_being_down_is_a_warning_that_says_why(pool: PgPool) {
    let logs = capture();
    // Nothing plays Google, so its signing keys answer 404.
    let app = TestApp::new(pool).await;
    let token = IdToken::new("sub-admin", "admin@example.com")
        .aud("test-mobile-aud")
        .sign();
    let body = json!({ "id_token": token });
    let (status, _) = api(&app, "POST", "/auth/google/mobile", None, Some(body)).await;
    assert_eq!(status, 502);
    let logs_text = text(&logs);
    let warned = |what: &str| {
        logs_text
            .lines()
            .any(|l| l.contains(" WARN ") && l.contains(what))
    };
    assert!(warned("upstream failure"), "{logs_text}");
    assert!(warned("status=404"), "{logs_text}");
    assert_eq!(errors(&logs), [""; 0]);
}

#[tokio::test]
async fn a_request_that_times_out_is_logged() {
    let logs = capture();
    let limits = Limits {
        timeout: Duration::from_millis(10),
        ..Limits::default()
    };
    let res = get_unchecked(app_with_test_routes(limits), "/slow").await;
    assert_eq!(res.status(), 503);
    let errors = errors(&logs);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("status=503"), "{errors:?}");
}

#[tokio::test]
async fn a_handler_that_panics_is_logged_once_and_says_what_it_said() {
    let logs = capture();
    let res = get_unchecked(app_with_test_routes(Limits::default()), "/boom").await;
    assert_eq!(res.status(), 500);
    let errors = errors(&logs);
    assert_eq!(errors.len(), 1, "{errors:?}");
    for part in [
        "a request handler panicked",
        "kaboom",
        "error_kind=\"panic\"",
    ] {
        assert!(errors[0].contains(part), "{errors:?}");
    }
}
