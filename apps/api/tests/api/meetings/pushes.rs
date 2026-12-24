//! What Expo receives about a Meeting: tests set `Clock`, run what is due, and
//! read the requests the mock server got. The background loop is not started by
//! `TestApp`; one test starts it, to hold the wakes.

use std::time::Duration;

use futures_util::FutureExt;
use serde_json::{Value, json};
use shelf_api::timer;
use sqlx::PgPool;
use time::{OffsetDateTime, format_description::well_known::Rfc3339, macros::datetime};
use wiremock::{
    Mock, MockServer, Request, Respond, ResponseTemplate,
    matchers::{method, path as at},
};

use super::{create, path};
use crate::support::*;

const SEND: &str = "/expo/--/api/v2/push/send";

/// Expo accepting every message: one `ok` ticket each.
struct Accepting;

impl Respond for Accepting {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let messages: Vec<Value> = request.body_json().unwrap();
        let tickets: Vec<_> = (0..messages.len())
            .map(|i| json!({ "status": "ok", "id": format!("ticket-{i}") }))
            .collect();
        ResponseTemplate::new(200).set_body_json(json!({ "data": tickets }))
    }
}

async fn expo(mock: &MockServer, answer: impl Respond + 'static) {
    Mock::given(method("POST"))
        .and(at(SEND))
        .respond_with(answer)
        .mount(mock)
        .await;
}

/// The requests Expo got so far, each as its list of messages.
async fn requests(mock: &MockServer) -> Vec<Vec<Value>> {
    mock.received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path() == SEND)
        .map(|r| r.body_json().unwrap())
        .collect()
}

/// Every message of every request, in the order of the phones.
async fn messages(mock: &MockServer) -> Vec<Value> {
    let mut all: Vec<Value> = requests(mock).await.into_iter().flatten().collect();
    all.sort_by_key(|m| m["to"].as_str().unwrap().to_owned());
    all
}

fn phone(name: &str) -> String {
    format!("ExponentPushToken[{name}]")
}

async fn register(app: &TestApp, bearer: &str, name: &str) {
    let body = json!({ "token": phone(name) });
    let res = api_raw(app, "PUT", "/me/push-token", Some(bearer), Some(body)).await;
    assert_eq!(res.status(), 204);
}

/// The usual cast, signed in at [`NOW`]: Sessions expire by the same `Clock`.
async fn cast(pool: PgPool) -> Users {
    let app = TestApp::new(pool.clone()).await;
    app.clock.set(NOW);
    let admin = bearer_for(&app, "sub-admin", "admin@example.com", "admin").await;
    let ann = bearer_for(&app, "sub-ann", "ann@example.com", "member").await;
    let bob = bearer_for(&app, "sub-bob", "bob@example.com", "member").await;
    Users {
        app,
        pool,
        admin,
        ann,
        bob,
    }
}

/// The usual cast with a phone each, Bob reading English, and an Expo that
/// accepts everything unless the test mounts something first.
async fn club(pool: PgPool) -> Users {
    let u = cast(pool).await;
    register(&u.app, &u.admin, "admin").await;
    register(&u.app, &u.ann, "ann").await;
    register(&u.app, &u.bob, "bob").await;
    let body = json!({ "language": "en" });
    let (status, _) = api(&u.app, "PATCH", "/me", Some(&u.bob), Some(body)).await;
    assert_eq!(status, 200);
    u
}

fn rfc3339(at: OffsetDateTime) -> String {
    at.format(&Rfc3339).unwrap()
}

fn parsed(value: &Value) -> OffsetDateTime {
    OffsetDateTime::parse(value.as_str().unwrap(), &Rfc3339).unwrap()
}

/// The wire keeps microseconds; so does what `run_due` returns.
const NOW: OffsetDateTime = datetime!(2030-03-01 12:00 UTC);

/// A Meeting announced at [`NOW`], on Thursday 14 March at 19:00 Paris.
async fn announced(u: &Users) -> Value {
    u.app.clock.set(NOW);
    create(
        u,
        json!({ "starts_at": "2030-03-14T18:00:00Z", "place": "Chez Léa" }),
    )
    .await
}

async fn claims(u: &Users) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM meeting_push_claims")
        .fetch_one(&u.pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn everyone_but_the_creator_is_told_once_in_their_language(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    let meeting = announced(&u).await;

    assert_eq!(timer::run_due(&u.app.state).await, None);

    let data = json!({ "meeting_id": meeting["id"], "kind": "announced" });
    assert_eq!(
        messages(&u.app.mock).await,
        [
            json!({
                "to": phone("ann"),
                "title": "Nouvelle rencontre du club",
                "body": "Jeudi 14 mars à 19:00 · Chez Léa",
                "channelId": "meetings",
                "priority": "normal",
                "data": data,
            }),
            json!({
                "to": phone("bob"),
                "title": "New book club Meeting",
                "body": "Thursday 14 March at 19:00 · Chez Léa",
                "channelId": "meetings",
                "priority": "normal",
                "data": data,
            }),
        ]
    );
    let sent = u.app.mock.received_requests().await.unwrap();
    let send = sent.iter().find(|r| r.url.path() == SEND).unwrap();
    assert_eq!(send.headers["authorization"], "Bearer test-expo-token");
    assert_eq!(
        requests(&u.app.mock).await.len(),
        1,
        "one claim, one request"
    );

    assert_eq!(timer::run_due(&u.app.state).await, None);
    assert_eq!(messages(&u.app.mock).await.len(), 2, "never twice");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn two_processes_running_at_once_send_it_once(pool: PgPool) {
    let u = club(pool.clone()).await;
    expo(&u.app.mock, Accepting).await;
    let other = TestApp::with_env(pool, &[]).await;
    expo(&other.mock, Accepting).await;
    announced(&u).await;
    other.clock.set(NOW);

    tokio::join!(timer::run_due(&u.app.state), timer::run_due(&other.state));

    let sent = requests(&u.app.mock).await.len() + requests(&other.mock).await.len();
    assert_eq!(sent, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_meeting_recorded_after_the_fact_is_not_announced(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    u.app.clock.set(NOW);
    create(&u, json!({ "starts_at": "2030-02-01T18:00:00Z" })).await;

    assert_eq!(timer::run_due(&u.app.state).await, None);
    assert_eq!(requests(&u.app.mock).await.len(), 0);
    assert_eq!(claims(&u).await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_announcement_the_server_slept_through_goes_out_until_the_start(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    u.app.clock.set(NOW);
    let started = create(&u, json!({ "starts_at": "2030-03-02T18:00:00Z" })).await;
    let ahead = create(&u, json!({ "starts_at": "2030-03-14T18:00:00Z" })).await;

    u.app.clock.set(datetime!(2030-03-10 08:00 UTC));
    timer::run_due(&u.app.state).await;

    let sent = messages(&u.app.mock).await;
    assert_eq!(sent.len(), 2);
    for message in sent {
        assert_eq!(message["data"]["meeting_id"], ahead["id"]);
        assert_ne!(message["data"]["meeting_id"], started["id"]);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_expo_outage_releases_the_claim_for_a_later_run(pool: PgPool) {
    let u = club(pool).await;
    Mock::given(at(SEND))
        .respond_with(ResponseTemplate::new(503))
        .up_to_n_times(3)
        .expect(3)
        .mount(&u.app.mock)
        .await;
    expo(&u.app.mock, Accepting).await;
    announced(&u).await;

    // The planned time is past: returning it would make the loop spin.
    assert_eq!(timer::run_due(&u.app.state).await, None);
    assert_eq!(claims(&u).await, 0);
    assert_eq!(requests(&u.app.mock).await.len(), 3);

    timer::run_due(&u.app.state).await;
    assert_eq!(claims(&u).await, 1);
    assert_eq!(requests(&u.app.mock).await.len(), 4);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_refused_request_is_not_retried_within_the_run(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, ResponseTemplate::new(400)).await;
    announced(&u).await;

    timer::run_due(&u.app.state).await;
    assert_eq!(requests(&u.app.mock).await.len(), 1);
    assert_eq!(claims(&u).await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_claim_is_kept_once_any_message_was_accepted(pool: PgPool) {
    let u = club(pool).await;
    let one_of_two = json!({ "data": [
        { "status": "error", "message": "gone", "details": { "error": "DeviceNotRegistered" } },
        { "status": "ok", "id": "ticket" },
    ] });
    expo(
        &u.app.mock,
        ResponseTemplate::new(200).set_body_json(one_of_two),
    )
    .await;
    announced(&u).await;

    timer::run_due(&u.app.state).await;
    assert_eq!(claims(&u).await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn tickets_that_all_refuse_release_the_claim(pool: PgPool) {
    let u = club(pool).await;
    let refused = json!({ "status": "error", "message": "slow down" });
    let both = json!({ "data": [refused, refused] });
    expo(&u.app.mock, ResponseTemplate::new(200).set_body_json(both)).await;
    announced(&u).await;

    timer::run_due(&u.app.state).await;
    assert_eq!(claims(&u).await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_success_without_one_ticket_per_message_keeps_the_claim(pool: PgPool) {
    let u = club(pool).await;
    let none = json!({ "data": [] });
    expo(&u.app.mock, ResponseTemplate::new(200).set_body_json(none)).await;
    announced(&u).await;

    timer::run_due(&u.app.state).await;
    assert_eq!(claims(&u).await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unreadable_success_keeps_the_claim(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, ResponseTemplate::new(200).set_body_string("?")).await;
    announced(&u).await;

    timer::run_due(&u.app.state).await;
    assert_eq!(claims(&u).await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn more_than_100_phones_are_sent_in_batches(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    sqlx::query(
        "WITH new_users AS (
             INSERT INTO users (id, google_sub, email, role, created_at)
             SELECT gen_random_uuid(), 'sub-' || n, n || '@example.com', 'member', $1
             FROM generate_series(1, 150) n
             RETURNING id
         ), new_sessions AS (
             INSERT INTO sessions (id, user_id, kind, token_hash, created_at, last_used_at)
             SELECT gen_random_uuid(), id, 'mobile', sha256(id::text::bytea), $1, $1
             FROM new_users
             RETURNING id
         )
         INSERT INTO push_tokens (session_id, token, created_at, updated_at)
         SELECT id, 'ExpoPushToken[' || id || ']', $1, $1 FROM new_sessions",
    )
    .bind(NOW)
    .execute(&u.pool)
    .await
    .unwrap();
    announced(&u).await;

    timer::run_due(&u.app.state).await;
    let sizes: Vec<usize> = requests(&u.app.mock).await.iter().map(Vec::len).collect();
    assert_eq!(sizes, [100, 52]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn with_push_unconfigured_nothing_is_claimed_or_sent(pool: PgPool) {
    let app = TestApp::with_env(pool.clone(), &[("EXPO_ACCESS_TOKEN", "")]).await;
    app.clock.set(NOW);
    let admin = bearer_for(&app, "sub-admin", "admin@example.com", "admin").await;
    let ann = bearer_for(&app, "sub-ann", "ann@example.com", "member").await;
    register(&app, &ann, "ann").await;
    expo(&app.mock, Accepting).await;
    let body = json!({ "starts_at": "2030-03-14T18:00:00Z" });
    let (status, _) = api(&app, "POST", "/meetings", Some(&admin), Some(body)).await;
    assert_eq!(status, 201);

    assert_eq!(timer::run_due(&app.state).await, None);
    assert_eq!(requests(&app.mock).await.len(), 0);
    let claims: i64 = sqlx::query_scalar("SELECT count(*) FROM meeting_push_claims")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(claims, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_cancelled_or_deleted_meeting_is_never_announced(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    let cancelled = announced(&u).await;
    let deleted = announced(&u).await;
    let url = format!("{}/cancel", path(&cancelled));
    let (status, _) = api(&u.app, "POST", &url, Some(&u.admin), None).await;
    assert_eq!(status, 200);
    let res = api_raw(&u.app, "DELETE", &path(&deleted), Some(&u.admin), None).await;
    assert_eq!(res.status(), 204);

    assert_eq!(timer::run_due(&u.app.state).await, None);
    assert_eq!(requests(&u.app.mock).await.len(), 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_next_due_instant_is_the_earliest_planned_time_to_come(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    let first = announced(&u).await;
    u.app.clock.set(NOW + time::Duration::hours(1));
    create(&u, json!({ "starts_at": "2030-03-14T18:00:00Z" })).await;
    // As a process whose clock is behind the writer's would see it.
    u.app.clock.set(NOW - time::Duration::hours(1));

    let next = timer::run_due(&u.app.state).await.unwrap();

    let stored: OffsetDateTime =
        sqlx::query_scalar("SELECT created_at FROM meetings WHERE id = $1::uuid")
            .bind(first["id"].as_str().unwrap())
            .fetch_one(&u.pool)
            .await
            .unwrap();
    assert_eq!(rfc3339(next), rfc3339(stored));
    assert!((next - NOW).abs() < time::Duration::seconds(5));
    assert!(parsed(&first["starts_at"]) > next);
    assert_eq!(requests(&u.app.mock).await.len(), 0);
}

/// Whether a write left the timer a wake; takes it.
fn woken(app: &TestApp) -> bool {
    app.state.timer_wake.notified().now_or_never().is_some()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn writes_that_change_what_is_due_wake_the_timer(pool: PgPool) {
    let u = cast(pool).await;
    let meeting = create(&u, json!({ "starts_at": "2030-03-14T18:00:00Z" })).await;
    assert!(woken(&u.app), "create");

    let change = async |body: Value| {
        let (status, _) = api(&u.app, "PATCH", &path(&meeting), Some(&u.admin), Some(body)).await;
        assert_eq!(status, 200);
    };
    change(json!({ "description": "Bring cake" })).await;
    assert!(!woken(&u.app), "a description is not told");
    change(json!({ "place": "Chez Léa" })).await;
    assert!(woken(&u.app), "a place");

    let url = format!("{}/cancel", path(&meeting));
    api(&u.app, "POST", &url, Some(&u.admin), None).await;
    assert!(woken(&u.app), "cancel");
    api_raw(&u.app, "DELETE", &path(&meeting), Some(&u.admin), None).await;
    assert!(woken(&u.app), "delete");
    api_raw(&u.app, "DELETE", &path(&meeting), Some(&u.admin), None).await;
    assert!(!woken(&u.app), "nothing was deleted");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_running_timer_sends_when_a_write_wakes_it(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    u.app.clock.set(NOW);
    let task = tokio::spawn(timer::run(u.app.state.clone()));
    announced(&u).await;

    // Far less than the hourly tick.
    let sent = async {
        while requests(&u.app.mock).await.is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), sent)
        .await
        .expect("sent on the wake");
    task.abort();
}
