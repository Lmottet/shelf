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
fn capture() -> Buffer {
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
        ("an email", "admin@example.com".to_string()),
        ("a refused email", "stranger@example.com".to_string()),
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
    secrets.extend([
        ("an ID token", token),
        ("an authorization code", code),
        ("a Session token", value(&session)),
        ("a Login attempt cookie", value(&attempt.cookie)),
    ]);

    // A failed callback.
    let attempt = start(&app, None).await;
    let token = IdToken::new("sub-x", "stranger@example.com")
        .nonce(&attempt.nonce)
        .sign();
    let code = google.authorize(&attempt.challenge, token.clone());
    let refused = callback(&app, Some(&attempt.cookie), &code, &attempt.state).await;
    assert!(cookie_pair(&refused, "shelf_session").is_none());
    secrets.extend([
        ("a refused ID token", token),
        ("a refused authorization code", code),
        ("a refused Login attempt cookie", value(&attempt.cookie)),
    ]);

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
    secrets.extend([
        ("a mobile ID token", token),
        ("a bearer token", bearer),
        ("notes", notes.to_string()),
    ]);

    let logs = String::from_utf8(logs.lock().unwrap().clone()).unwrap();
    // The capture works, so silence about a secret means something.
    for expected in ["web sign-in refused", "/auth/google/mobile", "PATCH"] {
        assert!(logs.contains(expected), "{expected} not captured:\n{logs}");
    }
    for (what, secret) in secrets {
        // Neither the value nor the lines: the message ends up in CI's log.
        assert!(!logs.contains(&secret), "{what} was logged");
    }
}
