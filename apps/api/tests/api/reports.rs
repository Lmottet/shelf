//! What is reported to Sentry (ADR 0015), through the router and the timer,
//! with a transport that keeps what would be sent.

use std::{
    cell::RefCell,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use axum::{body::Body, http::Request};
use futures_util::FutureExt;
use sentry::{Client, Envelope, Transport, protocol::Event};
use serde_json::{Value, json};
use shelf_api::{
    report::{self, Reporter},
    router::Limits,
    timer,
};
use sqlx::PgPool;
use wiremock::MockServer;

use crate::{logs::capture, support::*};

const DSN: &str = "https://public@sentry.invalid/1";

thread_local! {
    /// Where this thread's errors are reported, as `logs::CAPTURE` for lines.
    static CLIENT: RefCell<Option<Arc<Client>>> = const { RefCell::new(None) };
}

pub(crate) fn client() -> Option<Arc<Client>> {
    CLIENT.with_borrow(Clone::clone)
}

#[derive(Default)]
struct Sent {
    envelopes: Mutex<Vec<Envelope>>,
    flushes: AtomicUsize,
    shutdowns: AtomicUsize,
}

impl Transport for Sent {
    fn send_envelope(&self, envelope: Envelope) {
        self.envelopes.lock().unwrap().push(envelope);
    }

    fn flush(&self, _: Duration) -> bool {
        self.flushes.fetch_add(1, Ordering::SeqCst);
        true
    }

    fn shutdown(&self, _: Duration) -> bool {
        self.shutdowns.fetch_add(1, Ordering::SeqCst);
        true
    }
}

impl Sent {
    fn events(&self) -> Vec<Event<'static>> {
        let envelopes = self.envelopes.lock().unwrap();
        envelopes
            .iter()
            .filter_map(|e| e.event().cloned())
            .collect()
    }
}

/// Report as the server does, but keep what would be sent.
fn reporting() -> (Reporter, Arc<Sent>) {
    capture();
    let state = unreachable_state_with(&[("SENTRY_DSN", DSN)]);
    let mut options = report::options(&state.config).expect("a DSN is set");
    let sent = Arc::new(Sent::default());
    options.transport = Some(Arc::new(sent.clone()));
    let reporter = Reporter::start(options);
    CLIENT.set(Some(reporter.client()));
    (reporter, sent)
}

fn tag<'a>(event: &'a Event<'_>, name: &str) -> &'a str {
    event.tags.get(name).map_or("", String::as_str)
}

fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

/// The innermost frame, which names the issue.
fn top_function(event: &Event<'_>) -> String {
    let stacktrace = event.exception[0].stacktrace.as_ref().expect("a stack");
    let frame = stacktrace.frames.last().expect("frames");
    frame.function.clone().unwrap_or_default()
}

#[tokio::test]
async fn without_a_dsn_nothing_is_started() {
    assert!(report::options(&unreachable_state().config).is_none());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_failing_request_reports_the_allowed_fields_and_nothing_else(pool: PgPool) {
    let (_reporter, sent) = reporting();
    let app = TestApp::new(pool.clone()).await;
    let token = bearer_for(&app, "sub-bo", "bo@example.com", "admin").await;
    let user: uuid::Uuid = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind("bo@example.com")
        .fetch_one(&pool)
        .await
        .unwrap();
    let name = "Tante Ursule's shelf";
    let body = json!({ "name": name, "is_spoiler": false, "color": "#112233" });
    let call = async |method: &str, path: &str, request_id: &str| {
        let req = Request::builder()
            .method(method)
            .uri(path)
            .header("x-request-id", request_id)
            .header("authorization", format!("Bearer {token}"))
            .header("cf-connecting-ip", "203.0.113.7")
            .header("user-agent", "Ursule-phone")
            .header("cookie", "crumb=Ursule-cookie")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        send(app.router.clone(), req).await.status().as_u16()
    };
    let breaking = async |statement: &'static str| {
        sqlx::query(statement).execute(&pool).await.unwrap();
    };

    breaking("ALTER TABLE tags RENAME COLUMN name TO name_gone").await;
    assert_eq!(call("GET", "/tags?q=Ursule-query", "column").await, 500);
    assert_eq!(call("GET", "/tags", "again").await, 500);
    breaking("ALTER TABLE tags RENAME TO tags_gone").await;
    assert_eq!(call("GET", "/tags", "table").await, 500);
    assert_eq!(call("POST", "/tags", "typed").await, 500);

    let events = sent.events();
    // `again` is `column` repeated, which is not sent twice.
    assert_eq!(events.len(), 3, "{events:?}");
    let [column, table, typed] = &events[..] else {
        unreachable!()
    };
    assert_ne!(column.fingerprint, table.fingerprint);
    // The same failure of the same path, by another method.
    assert_ne!(table.fingerprint, typed.fingerprint);
    assert_eq!(
        *column.fingerprint,
        ["internal error", "GET /tags", "database:42703"]
    );
    assert_eq!(column.release.as_deref(), Some(TEST_SHA));
    assert_eq!(tag(column, "request_id"), "column");
    assert_eq!(tag(column, "route"), "GET /tags");
    assert_eq!(column.exception[0].ty, "internal error");
    let said = column.exception[0].value.as_deref().unwrap();
    assert!(said.contains("database"), "{said}");
    assert!(column.exception[0].stacktrace.is_some());
    let top = top_function(column);
    assert!(!top.contains("tracing") && !top.contains("report"), "{top}");

    for event in &events {
        let json = serde_json::to_value(event).unwrap();
        let allowed = [
            "contexts",
            "environment",
            "event_id",
            "exception",
            "fingerprint",
            "platform",
            "release",
            "sdk",
            "tags",
            "timestamp",
            "user",
        ];
        for key in keys(&json) {
            assert!(allowed.contains(&key), "{key} leaves");
        }
        assert_eq!(keys(&json["tags"]), ["error_kind", "request_id", "route"]);
        assert_eq!(json["user"], json!({ "id": user.to_string() }));
        for key in keys(&json["contexts"]) {
            assert!(["device", "os", "rust"].contains(&key), "{key} leaves");
        }
        let text = json.to_string();
        // Not the name or the token themselves in the message: it ends up in
        // CI's log.
        for (n, secret) in [
            name,
            "Ursule",
            "bo@example.com",
            &token,
            "203.0.113.7",
            "?q=",
        ]
        .iter()
        .enumerate()
        {
            assert!(!text.contains(secret), "secret #{n} (from 0) leaves");
        }
    }
}

#[tokio::test]
async fn a_handler_that_panics_is_reported_once_and_does_not_wait() {
    let (_reporter, sent) = reporting();
    let req = Request::get("/boom")
        .header("x-request-id", "panicked")
        .body(Body::empty())
        .unwrap();
    let res = send_unchecked(app_with_test_routes(Limits::default()), req).await;
    assert_eq!(res.status(), 500);

    let events = sent.events();
    assert_eq!(events.len(), 1, "{events:?}");
    let event = &events[0];
    assert_eq!(event.level, sentry::Level::Fatal);
    assert_eq!(event.exception[0].ty, "a request handler panicked");
    assert_eq!(event.exception[0].value.as_deref(), Some("kaboom"));
    assert_eq!(tag(event, "route"), "GET /boom");
    assert_eq!(tag(event, "request_id"), "panicked");
    // Where it panicked, not where the panic was caught. Files and lines take
    // debug information, which a test run may be built without.
    let top = top_function(event);
    assert!(top.contains("test_routes_on"), "{top}");
    assert_eq!(sent.flushes.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn what_a_panic_quotes_stays_here_and_the_route_is_the_template() {
    let (_reporter, sent) = reporting();
    let router = app_with_test_routes(Limits::default());
    for said in ["Ursule", "Philomena"] {
        let res = get_unchecked(router.clone(), &format!("/boom/{said}")).await;
        assert_eq!(res.status(), 500);
    }

    let events = sent.events();
    // Two values, one issue: the second is a repeat.
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(tag(&events[0], "route"), "GET /boom/{said}");
    let text = serde_json::to_string(&events).unwrap();
    assert!(!text.contains("Ursule"), "{text}");
}

#[tokio::test(start_paused = true)]
async fn a_timer_that_keeps_panicking_is_reported_once_an_hour() {
    let (_reporter, sent) = reporting();
    let runs = AtomicUsize::new(0);
    timer::supervise(|| async {
        // Restarted every 15 minutes: at 0, 15, 30, 45, 60 and 75.
        assert!(runs.fetch_add(1, Ordering::SeqCst) >= 6, "the job broke");
    })
    .await;
    // Nothing is left of the panics held back: this line has no stack to take.
    tracing::error!(target: "server", panic = "the job broke", "joined");

    let events = sent.events();
    assert_eq!(events.len(), 2, "{events:?}");
    assert_eq!(events[0].fingerprint, events[1].fingerprint);
    assert_eq!(
        events[0].exception[0].value.as_deref(),
        Some("the job broke")
    );
    assert!(events[0].exception[0].stacktrace.is_some());
}

#[tokio::test]
async fn a_panic_logged_again_as_it_travels_is_reported_once() {
    let (_reporter, sent) = reporting();
    let task = report::logging_panic("inner", async { panic!("kaboom") });
    let caught = std::panic::AssertUnwindSafe(report::logging_panic("outer", task))
        .catch_unwind()
        .await;
    assert!(caught.is_err());

    let events = sent.events();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(tag(&events[0], "error_kind"), "panic:inner");
}

#[test]
fn a_panic_is_reported_once_whichever_thread_logs_it() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .build()
        .unwrap();
    let (_reporter, sent) = runtime.block_on(async { reporting() });

    // In a spawned task, which logs it where it happens.
    let here = client();
    let task = runtime.spawn(async {
        CLIENT.set(here);
        report::logging_panic("spawned", async { panic!("in a task") }).await;
    });
    assert!(runtime.block_on(task).is_err());
    // On a thread that logs nothing: whoever joins it does, twice.
    let joined = std::thread::spawn(|| panic!("far away")).join();
    assert!(joined.is_err());
    for _ in 0..2 {
        tracing::error!(target: "server", panic = "far away", "joined");
    }

    let events = sent.events();
    let said: Vec<_> = events
        .iter()
        .map(|event| event.exception[0].value.as_deref().unwrap_or_default())
        .collect();
    assert_eq!(said, ["in a task", "far away"]);
    assert!(events.iter().all(|e| e.exception[0].stacktrace.is_some()));
}

#[tokio::test]
async fn an_error_outside_a_request_names_the_user_it_says() {
    let (_reporter, sent) = reporting();
    tracing::error!(target: "server", user_id = %"0190-bo", "a push was refused");

    let events = sent.events();
    let user = events[0].user.as_ref().expect("a User");
    assert_eq!(user.id.as_deref(), Some("0190-bo"));
}

#[tokio::test]
async fn a_repeat_is_held_back_for_its_user_and_issue_alone() {
    let (_reporter, sent) = reporting();
    for user in ["0190-bo", "0190-bo", "0190-al"] {
        tracing::error!(target: "server", user_id = %user, "a push was refused");
    }
    assert_eq!(sent.events().len(), 2);
    tracing::error!(target: "server", user_id = %"0190-bo", "a Song was not posted");
    assert_eq!(sent.events().len(), 3);
}

#[tokio::test]
async fn only_our_errors_are_reported() {
    let (_reporter, sent) = reporting();
    tracing::warn!(target: "shelf_api::here", "expected now and then");
    tracing::error!(target: "twilight_gateway::shard", "a dependency's");
    assert_eq!(sent.events().len(), 0);
    tracing::error!(target: "server", "the server failed");
    assert_eq!(sent.events().len(), 1);
}

#[tokio::test]
async fn what_is_pending_goes_over_the_network_at_shutdown() {
    let sentry = MockServer::start().await;
    let dsn = sentry.uri().replace("://", "://public@") + "/1";
    let state = unreachable_state_with(&[("SENTRY_DSN", &dsn)]);
    let reporter = Reporter::start(report::options(&state.config).unwrap());
    reporter.client().capture_event(Event::default(), None);
    drop(reporter);

    let received = sentry.received_requests().await.unwrap();
    assert_eq!(received.len(), 1);
    assert_eq!(received[0].url.path(), "/api/1/envelope/");
}

#[tokio::test]
async fn the_transport_is_shut_down_with_the_reporter() {
    let (reporter, sent) = reporting();
    CLIENT.set(None);
    drop(reporter);
    assert_eq!(sent.shutdowns.load(Ordering::SeqCst), 1);
}
