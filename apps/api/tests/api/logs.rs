//! No PII in logs (AGENTS.md, spec story 60): everything written while people
//! sign in and write notes is captured and searched for what must not be there.

use std::{
    cell::RefCell,
    io,
    sync::{Arc, Mutex, Once},
};

use crate::support::*;
use serde_json::json;
use sqlx::PgPool;
use tracing_subscriber::EnvFilter;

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

/// Capture what the server's default filter would write. The subscriber is the
/// process's one global, so that no callsite is cached as disabled.
pub(crate) fn capture() -> Buffer {
    static SUBSCRIBE: Once = Once::new();
    SUBSCRIBE.call_once(|| {
        tracing_subscriber::fmt()
            .with_env_filter(EnvFilter::new("info,sqlx=warn"))
            .with_ansi(false)
            .with_writer(|| ThisThread)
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
