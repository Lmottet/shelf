//! What Expo receives about a Meeting: tests set `Clock`, run what is due, and
//! read the requests the mock server got. The background loop is not started by
//! `TestApp`; one test starts it, to hold the wakes.

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use futures_util::FutureExt;
use serde_json::{Value, json};
use shelf_api::timer;
use sqlx::PgPool;
use time::{OffsetDateTime, format_description::well_known::Rfc3339, macros::datetime};
use tokio::{io::AsyncReadExt, net::TcpListener};
use wiremock::{
    Mock, MockServer, Request, Respond, ResponseTemplate,
    matchers::{method, path as at},
};

use super::{create, path};
use crate::support::*;

pub(super) const SEND: &str = "/expo/--/api/v2/push/send";

/// Expo accepting every message: one `ok` ticket each.
pub(super) struct Accepting;

impl Respond for Accepting {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let messages: Vec<Value> = request.body_json().unwrap();
        let tickets: Vec<_> = (0..messages.len())
            .map(|i| json!({ "status": "ok", "id": format!("ticket-{i}") }))
            .collect();
        ResponseTemplate::new(200).set_body_json(json!({ "data": tickets }))
    }
}

pub(super) async fn expo(mock: &MockServer, answer: impl Respond + 'static) {
    Mock::given(method("POST"))
        .and(at(SEND))
        .respond_with(answer)
        .mount(mock)
        .await;
}

/// The requests Expo got so far, each as its list of messages.
pub(super) async fn requests(mock: &MockServer) -> Vec<Vec<Value>> {
    mock.received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path() == SEND)
        .map(|r| r.body_json().unwrap())
        .collect()
}

/// Every message of every request, in the order of the phones.
pub(super) async fn messages(mock: &MockServer) -> Vec<Value> {
    let mut all: Vec<Value> = requests(mock).await.into_iter().flatten().collect();
    all.sort_by_key(|m| m["to"].as_str().unwrap().to_owned());
    all
}

pub(super) fn phone(name: &str) -> String {
    format!("ExponentPushToken[{name}]")
}

pub(super) async fn register(app: &TestApp, bearer: &str, name: &str) {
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
pub(super) async fn club(pool: PgPool) -> Users {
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

pub(super) fn parsed(value: &Value) -> OffsetDateTime {
    OffsetDateTime::parse(value.as_str().unwrap(), &Rfc3339).unwrap()
}

/// The wire keeps microseconds; so does what `run_due` returns.
pub(super) const NOW: OffsetDateTime = datetime!(2030-03-01 12:00 UTC);

/// A Meeting announced at [`NOW`], on Thursday 14 March at 19:00 Paris.
async fn announced(u: &Users) -> Value {
    u.app.clock.set(NOW);
    create(
        u,
        json!({ "starts_at": "2030-03-14T18:00:00Z", "place": "Chez Léa" }),
    )
    .await
}

pub(super) async fn claims(u: &Users) -> i64 {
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
                "title": "New book club meeting",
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

    // Before any Answer request is due.
    u.app.clock.set(datetime!(2030-03-07 08:00 UTC));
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
async fn an_announcement_with_no_phone_to_reach_waits_for_one(pool: PgPool) {
    let u = cast(pool).await;
    expo(&u.app.mock, Accepting).await;
    announced(&u).await;

    // Nothing to wake for: the next wake or hourly tick tries again.
    assert_eq!(timer::run_due(&u.app.state).await, None);
    assert_eq!(claims(&u).await, 0);
    assert_eq!(requests(&u.app.mock).await.len(), 0);

    register(&u.app, &u.ann, "ann").await;
    timer::run_due(&u.app.state).await;
    assert_eq!(messages(&u.app.mock).await.len(), 1);
    assert_eq!(claims(&u).await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_demoted_admin_can_be_removed_and_their_meeting_stays(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    let eve = bearer_for(&u.app, "sub-eve", "eve@example.com", "admin").await;
    u.app.clock.set(NOW);
    let body = json!({ "starts_at": "2030-03-14T18:00:00Z" });
    let (status, meeting) = api(&u.app, "POST", "/meetings", Some(&eve), Some(body)).await;
    assert_eq!(status, 201, "{meeting}");
    let (_, me) = api(&u.app, "GET", "/me", Some(&eve), None).await;
    // The app cannot demote an Admin, so this takes manual SQL.
    for sql in [
        "ALTER TABLE users DISABLE TRIGGER users_protect_admin_update",
        "UPDATE users SET role = 'member' WHERE google_sub = 'sub-eve'",
        "ALTER TABLE users ENABLE TRIGGER users_protect_admin_update",
    ] {
        sqlx::query(sql).execute(&u.pool).await.unwrap();
    }

    let url = format!("/users/{}", me["id"].as_str().unwrap());
    let res = api_raw(&u.app, "DELETE", &url, Some(&u.admin), None).await;

    assert_eq!(res.status(), 204);
    let (status, _) = api(&u.app, "GET", &path(&meeting), Some(&u.ann), None).await;
    assert_eq!(status, 200);
    // With no creator left to skip, everyone is told.
    assert_eq!(run_at(&u, NOW).await.len(), 3);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_deleted_meeting_sends_nothing(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    let deleted = announced(&u).await;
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

pub(super) async fn edit(u: &Users, meeting: &Value, body: Value) {
    let (status, _) = api(&u.app, "PATCH", &path(meeting), Some(&u.admin), Some(body)).await;
    assert_eq!(status, 200);
}

pub(super) async fn cancel(u: &Users, meeting: &Value) {
    let url = format!("{}/cancel", path(meeting));
    let (status, _) = api(&u.app, "POST", &url, Some(&u.admin), None).await;
    assert_eq!(status, 200);
}

/// What a run sends, shortly after `at`: `Clock` moves on from where it is set,
/// so what was written at `at` is stamped a little after it.
pub(super) async fn run_at(u: &Users, at: OffsetDateTime) -> Vec<Value> {
    let before = requests(&u.app.mock).await.len();
    u.app.clock.set(at + time::Duration::seconds(30));
    timer::run_due(&u.app.state).await;
    let mut sent: Vec<Value> = requests(&u.app.mock)
        .await
        .split_off(before)
        .into_iter()
        .flatten()
        .collect();
    sent.sort_by_key(|m| m["to"].as_str().unwrap().to_owned());
    sent
}

/// The messages to the Admin, Ann (French both) and Bob (English).
fn to_all(meeting: &Value, kind: &str, fr: (&str, &str), en: (&str, &str)) -> Vec<Value> {
    let data = json!({ "meeting_id": meeting["id"], "kind": kind });
    [("admin", fr), ("ann", fr), ("bob", en)]
        .into_iter()
        .map(|(name, (title, body))| {
            json!({
                "to": phone(name),
                "title": title,
                "body": body,
                "channelId": "meetings",
                "priority": "normal",
                "data": data,
            })
        })
        .collect()
}

/// An announced Meeting whose announcement has gone out.
async fn told(u: &Users) -> Value {
    expo(&u.app.mock, Accepting).await;
    let meeting = announced(u).await;
    assert_eq!(run_at(u, NOW).await.len(), 2);
    meeting
}

fn minutes(n: i64) -> OffsetDateTime {
    NOW + time::Duration::minutes(n)
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_new_start_is_told_once_to_everyone(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;

    u.app.clock.set(minutes(10));
    edit(&u, &meeting, json!({ "starts_at": "2030-03-15T18:30:00Z" })).await;

    assert_eq!(
        run_at(&u, minutes(10)).await,
        to_all(
            &meeting,
            "changed",
            (
                "Rencontre modifiée",
                "Nouvelle date\u{202f}: Vendredi 15 mars à 19:30 · Chez Léa"
            ),
            (
                "Meeting changed",
                "New date: Friday 15 March at 19:30 · Chez Léa"
            ),
        )
    );
    assert_eq!(run_at(&u, minutes(70)).await, Vec::<Value>::new());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn edits_two_minutes_apart_push_twice_the_second_naming_both(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;

    u.app.clock.set(minutes(10));
    edit(&u, &meeting, json!({ "place": "Au café" })).await;
    let first = run_at(&u, minutes(10)).await;
    u.app.clock.set(minutes(12));
    edit(&u, &meeting, json!({ "link": "https://meet.example/x" })).await;
    let second = run_at(&u, minutes(12)).await;

    assert_eq!(
        first,
        to_all(
            &meeting,
            "changed",
            (
                "Rencontre modifiée",
                "Jeudi 14 mars à 19:00 · Nouveau lieu\u{202f}: Au café"
            ),
            (
                "Meeting changed",
                "Thursday 14 March at 19:00 · New place: Au café"
            ),
        )
    );
    assert_eq!(
        second,
        to_all(
            &meeting,
            "changed",
            (
                "Rencontre modifiée",
                "Jeudi 14 mars à 19:00 · Nouveau lieu\u{202f}: Au café · Nouveau lien\u{202f}: https://meet.example/x"
            ),
            (
                "Meeting changed",
                "Thursday 14 March at 19:00 · New place: Au café · New link: https://meet.example/x"
            ),
        )
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_cleared_place_or_link_is_named(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;
    u.app.clock.set(minutes(10));
    edit(&u, &meeting, json!({ "link": "https://meet.example/x" })).await;
    run_at(&u, minutes(10)).await;

    u.app.clock.set(minutes(30));
    edit(&u, &meeting, json!({ "place": null, "link": null })).await;

    assert_eq!(
        run_at(&u, minutes(30)).await,
        to_all(
            &meeting,
            "changed",
            (
                "Rencontre modifiée",
                "Jeudi 14 mars à 19:00 · Lieu retiré · Lien retiré"
            ),
            (
                "Meeting changed",
                "Thursday 14 March at 19:00 · Place removed · Link removed"
            ),
        )
    );
}

/// Expo takes 4096 bytes a message: a longer link is left to the Meeting.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_link_too_long_for_a_push_is_named_without_its_value(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;
    u.app.clock.set(minutes(10));
    let link = format!("https://meet.example/{}", "é".repeat(1_500));
    edit(&u, &meeting, json!({ "link": link })).await;

    let sent = run_at(&u, minutes(10)).await;

    assert_eq!(
        sent[2]["body"],
        "Thursday 14 March at 19:00 · Chez Léa · Link changed"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_description_an_end_or_an_answer_set_by_an_admin_pushes_nothing(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;
    u.app.clock.set(minutes(10));
    edit(&u, &meeting, json!({ "description": "Bring cake" })).await;
    edit(&u, &meeting, json!({ "ends_at": "2030-03-14T20:00:00Z" })).await;
    let (_, me) = api(&u.app, "GET", "/me", Some(&u.ann), None).await;
    let url = format!("{}/answers/{}", path(&meeting), me["id"].as_str().unwrap());
    let body = json!({ "going": true });
    let (status, _) = api(&u.app, "PUT", &url, Some(&u.admin), Some(body)).await;
    assert_eq!(status, 200);

    assert_eq!(run_at(&u, minutes(10)).await, Vec::<Value>::new());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_cancellation_is_told_to_everyone_and_nothing_after_it(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    let meeting = announced(&u).await;
    // Neither the announcement nor the change has gone out yet.
    u.app.clock.set(minutes(1));
    edit(&u, &meeting, json!({ "place": "Au café" })).await;
    u.app.clock.set(minutes(2));
    cancel(&u, &meeting).await;

    assert_eq!(
        run_at(&u, minutes(2)).await,
        to_all(
            &meeting,
            "cancelled",
            ("Rencontre annulée", "Jeudi 14 mars à 19:00 · Au café"),
            ("Meeting cancelled", "Thursday 14 March at 19:00 · Au café"),
        )
    );
    assert_eq!(run_at(&u, minutes(70)).await, Vec::<Value>::new());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_change_or_a_cancellation_after_the_start_is_dropped(pool: PgPool) {
    let u = club(pool).await;
    let changed = told(&u).await;
    let after = datetime!(2030-03-14 19:00 UTC);
    u.app.clock.set(after);
    edit(&u, &changed, json!({ "place": "Au café" })).await;
    cancel(&u, &changed).await;

    assert_eq!(run_at(&u, after).await, Vec::<Value>::new());
    assert_eq!(claims(&u).await, 1, "only the announcement's");
}

/// Create a shared Series and a Meeting that discusses it, then `more`.
async fn discussing(u: &Users, name: &str, more: Value) -> Value {
    let body = json!({ "name": name });
    let (status, series) = api(&u.app, "POST", "/series", Some(&u.ann), Some(body)).await;
    assert_eq!(status, 201, "{series}");
    let mut body = json!({
        "starts_at": "2030-03-14T18:00:00Z",
        "references": [{ "kind": "series", "id": series["id"] }],
    });
    body.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    u.app.clock.set(NOW);
    create(u, body).await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_push_names_the_first_book_discussed(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    let book = shared_edition(&u.app.db, "9780000000001", "Germinal").await;
    let meeting = discussing(&u, "Les Rougon-Macquart", json!({ "place": "Chez Léa" })).await;

    let announced = run_at(&u, NOW).await;
    assert_eq!(
        announced[0]["body"],
        "Jeudi 14 mars à 19:00 · Les Rougon-Macquart · Chez Léa"
    );

    u.app.clock.set(minutes(10));
    let body = json!({ "references": [{ "kind": "edition", "id": book }], "place": "Au café" });
    edit(&u, &meeting, body).await;
    assert_eq!(
        run_at(&u, minutes(10)).await[1]["body"],
        "Jeudi 14 mars à 19:00 · Germinal · Nouveau lieu\u{202f}: Au café"
    );

    u.app.clock.set(minutes(20));
    cancel(&u, &meeting).await;
    assert_eq!(
        run_at(&u, minutes(20)).await[2]["body"],
        "Thursday 14 March at 19:00 · Germinal · Au café"
    );
}

/// Every text at its longest once in JSON, where a control character takes six
/// bytes and a backslash two.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_longest_message_fits_what_expo_takes(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    let longest_token = format!(
        "admin{}",
        "x".repeat(255 - "ExponentPushToken[admin]".len())
    );
    register(&u.app, &u.admin, &longest_token).await;
    let name = "\u{1}".repeat(500);
    let meeting = discussing(&u, &name, json!({})).await;
    run_at(&u, NOW).await;

    for (minute, fill) in [(10, "\\"), (20, "a")] {
        u.app.clock.set(minutes(minute));
        let link = format!("https://meet.example/{}", fill.repeat(2_000 - 21));
        let body = json!({
            "starts_at": format!("2030-09-25T18:{minute}:00Z"),
            "place": format!("{}{minute}", "\u{1}".repeat(198)),
            "link": link,
        });
        edit(&u, &meeting, body).await;
        let sent = run_at(&u, minutes(minute)).await;
        assert_eq!(sent.len(), 3);
        for message in &sent {
            let bytes = serde_json::to_vec(message).unwrap().len();
            assert!(bytes <= 4096, "{bytes} bytes");
        }
        assert!(sent[0]["body"].as_str().unwrap().contains("…"));
    }
}

/// An Expo that reads each request and hangs up without answering, so it may
/// have taken the messages. Returns its URL and the requests it read.
async fn hanging_up() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let read = Arc::new(AtomicUsize::new(0));
    let counter = read.clone();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            if socket.read(&mut [0; 4096]).await.unwrap() > 0 {
                counter.fetch_add(1, Ordering::SeqCst);
            }
        }
    });
    (url, read)
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_request_that_expo_may_have_taken_is_not_sent_again(pool: PgPool) {
    let u = club(pool.clone()).await;
    let (url, read) = hanging_up().await;
    let other = TestApp::with_env(pool, &[("EXPO_PUSH_BASE_URL", &url)]).await;
    announced(&u).await;
    // Past the announcement, which was stamped a little after NOW.
    other.clock.set(minutes(1));

    timer::run_due(&other.state).await;
    timer::run_due(&other.state).await;

    assert_eq!(read.load(Ordering::SeqCst), 1);
    assert_eq!(claims(&u).await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_expo_that_cannot_be_reached_releases_the_claim(pool: PgPool) {
    let u = club(pool.clone()).await;
    // A port that was just free, with nothing listening.
    let url = {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        format!("http://{}", listener.local_addr().unwrap())
    };
    let other = TestApp::with_env(pool, &[("EXPO_PUSH_BASE_URL", &url)]).await;
    announced(&u).await;
    // Past the announcement, which was stamped a little after NOW.
    other.clock.set(minutes(1));

    let next = timer::run_due(&other.state).await;

    assert_eq!(next, None, "it was due");
    assert_eq!(claims(&u).await, 0);
}

/// [`Accepting`], late enough for a test to write while a send is under way.
struct Slowly;

impl Respond for Slowly {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        Accepting.respond(request).set_delay(Duration::from_secs(2))
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_push_says_what_the_meeting_says_when_it_is_sent(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Slowly).await;
    announced(&u).await;
    // Starts later, so it is told after the first.
    let later = create(
        &u,
        json!({ "starts_at": "2030-03-20T18:00:00Z", "place": "Chez Léa" }),
    )
    .await;

    let editing = async {
        while requests(&u.app.mock).await.is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        edit(&u, &later, json!({ "place": "Au café" })).await;
    };
    let (sent, ()) = tokio::join!(run_at(&u, NOW), editing);

    let told: Vec<_> = sent
        .iter()
        .filter(|m| m["data"]["meeting_id"] == later["id"])
        .map(|m| m["body"].as_str().unwrap())
        .collect();
    assert_eq!(told.len(), 2);
    assert!(
        told.iter().all(|body| body.ends_with("· Au café")),
        "{told:?}"
    );
}
