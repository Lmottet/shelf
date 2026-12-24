use super::{create, path, starting};
use crate::{logs, support::*};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime, macros::datetime};
use uuid::Uuid;

/// What the push slices read, none of it on the wire.
#[derive(Debug, PartialEq, sqlx::FromRow)]
struct Notified {
    created_at: OffsetDateTime,
    schedule_set_at: OffsetDateTime,
    changed_at: Option<OffsetDateTime>,
    changed_start: bool,
    changed_place: bool,
    changed_link: bool,
}

impl Notified {
    fn flags(&self) -> (bool, bool, bool) {
        (self.changed_start, self.changed_place, self.changed_link)
    }
}

async fn notified(u: &Users, meeting: &Value) -> Notified {
    sqlx::query_as(
        "SELECT created_at, schedule_set_at, changed_at, changed_start, changed_place,
                changed_link
         FROM meetings WHERE id = $1::uuid",
    )
    .bind(meeting["id"].as_str().unwrap())
    .fetch_one(&u.pool)
    .await
    .unwrap()
}

async fn patch(u: &Users, meeting: &Value, body: Value) -> Value {
    let (status, updated) = api(&u.app, "PATCH", &path(meeting), Some(&u.admin), Some(body)).await;
    assert_eq!(status, 200, "{updated}");
    updated
}

/// `at` is within a few seconds of `expected`: the test clock keeps ticking.
fn near(at: OffsetDateTime, expected: OffsetDateTime) -> bool {
    (at - expected).abs() < Duration::seconds(30)
}

/// Before the real time the test Users signed in at, so their Sessions hold.
const NOW: OffsetDateTime = datetime!(2026-01-10 12:00 UTC);

fn full() -> Value {
    json!({
        "starts_at": "2026-03-05T18:00:00Z",
        "ends_at": "2026-03-05T20:00:00Z",
        "place": "Library",
        "link": "https://meet.example.test/club",
        "description": "Chapter one.",
    })
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_new_meeting_is_announced_and_scheduled_but_not_changed(pool: PgPool) {
    let u = users(pool).await;
    u.app.clock.set(NOW);
    let made = create(&u, full()).await;
    let row = notified(&u, &made).await;
    assert!(near(row.created_at, NOW));
    assert_eq!(row.schedule_set_at, row.created_at);
    assert_eq!(row.changed_at, None);
    assert_eq!(row.flags(), (false, false, false));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn any_start_is_accepted_past_included(pool: PgPool) {
    let u = users(pool).await;
    let made = starting(&u, "1999-03-05T18:00:00Z").await;
    assert_eq!(made["starts_at"], "1999-03-05T18:00:00Z");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn fields_that_do_not_fit_are_refused_by_name(pool: PgPool) {
    let u = users(pool).await;
    let start = "2026-03-05T18:00:00Z";
    let long_link = format!("https://example.test/{}", "a".repeat(2000));
    for (field, value) in [
        ("ends_at", json!("2026-03-05T17:00:00Z")),
        ("ends_at", json!(start)),
        // Apart by less than what is stored.
        ("ends_at", json!("2026-03-05T18:00:00.000000500Z")),
        ("place", json!("p".repeat(201))),
        ("place", json!("   ")),
        ("description", json!("d".repeat(2001))),
        ("link", json!("ftp://example.test/")),
        ("link", json!("example.test/meet")),
        ("link", json!("https:example.test")),
        ("link", json!("https://exa mple.test/")),
        ("link", json!(long_link)),
    ] {
        let mut body = json!({ "starts_at": start });
        body[field] = value.clone();
        let (status, problem) = api(&u.app, "POST", "/meetings", Some(&u.admin), Some(body)).await;
        assert_eq!(status, 422, "{field} {value} {problem}");
        let detail = problem["detail"].as_str().unwrap();
        assert!(detail.contains(field), "{field}: {detail}");
    }
    // A UTC year no answer could be written with.
    for start in ["9999-12-31T23:00:00-12:00", "0000-01-01T00:00:00+12:00"] {
        let body = json!({ "starts_at": start });
        let (status, problem) = api(&u.app, "POST", "/meetings", Some(&u.admin), Some(body)).await;
        assert_eq!(status, 422, "{start} {problem}");
        assert!(problem["detail"].as_str().unwrap().contains("starts_at"));
    }
    let made = create(
        &u,
        json!({
            "starts_at": start,
            "place": "p".repeat(200),
            "description": "d".repeat(2000),
            "link": "HTTP://example.test",
        }),
    )
    .await;
    assert_eq!(made["link"], "HTTP://example.test");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_update_keeps_what_is_absent_and_clears_what_is_null(pool: PgPool) {
    let u = users(pool).await;
    let made = create(&u, full()).await;
    assert_eq!(patch(&u, &made, json!({})).await, made);

    let renamed = patch(&u, &made, json!({ "place": "Park" })).await;
    let mut expected = made.clone();
    expected["place"] = json!("Park");
    assert_eq!(renamed, expected);

    let cleared = patch(
        &u,
        &made,
        json!({ "ends_at": null, "place": null, "link": null, "description": null }),
    )
    .await;
    for field in ["ends_at", "place", "link", "description"] {
        assert_eq!(cleared[field], Value::Null, "{field}");
    }
    let (_, got) = api(&u.app, "GET", &path(&made), Some(&u.admin), None).await;
    assert_eq!(got, cleared);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_update_is_held_to_the_same_rules(pool: PgPool) {
    let u = users(pool).await;
    let made = create(&u, full()).await;
    for (field, body) in [
        ("starts_at", json!({ "starts_at": null })),
        // Past the end that is kept.
        ("ends_at", json!({ "starts_at": "2026-03-06T18:00:00Z" })),
        ("ends_at", json!({ "ends_at": "2026-03-05T17:00:00Z" })),
        ("place", json!({ "place": "p".repeat(201) })),
        ("link", json!({ "link": "mailto:a@example.test" })),
        ("description", json!({ "description": "d".repeat(2001) })),
    ] {
        let (status, problem) =
            api(&u.app, "PATCH", &path(&made), Some(&u.admin), Some(body)).await;
        assert_eq!(status, 422, "{problem}");
        let detail = problem["detail"].as_str().unwrap();
        assert!(detail.contains(field), "{field}: {detail}");
    }
    let unknown = format!("/meetings/{}", Uuid::now_v7());
    let (status, _) = api(&u.app, "PATCH", &unknown, Some(&u.admin), Some(json!({}))).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_meeting_can_be_edited_after_it_started(pool: PgPool) {
    let u = users(pool).await;
    let made = create(&u, full()).await;
    u.app.clock.set(datetime!(2026-04-01 12:00 UTC));
    let updated = patch(&u, &made, json!({ "place": "Where we really met" })).await;
    assert_eq!(updated["place"], "Where we really met");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn notifiable_edits_are_recorded_and_accumulate_within_five_minutes(pool: PgPool) {
    let u = users(pool).await;
    u.app.clock.set(NOW);
    let made = create(&u, full()).await;
    let created = notified(&u, &made).await;

    u.app.clock.set(NOW + Duration::hours(1));
    patch(&u, &made, json!({ "place": "Park" })).await;
    let placed = notified(&u, &made).await;
    assert_eq!(placed.flags(), (false, true, false));
    assert!(near(placed.changed_at.unwrap(), NOW + Duration::hours(1)));
    assert_eq!(placed.schedule_set_at, created.schedule_set_at);

    // Neither the description nor the end is notifiable.
    u.app.clock.advance(Duration::minutes(1));
    patch(
        &u,
        &made,
        json!({ "description": "Chapter two.", "ends_at": "2026-03-05T21:00:00Z" }),
    )
    .await;
    assert_eq!(notified(&u, &made).await, placed);

    u.app.clock.advance(Duration::minutes(1));
    patch(&u, &made, json!({ "starts_at": "2026-03-05T19:00:00Z" })).await;
    let moved = notified(&u, &made).await;
    assert_eq!(moved.flags(), (true, true, false));
    assert!(moved.changed_at > placed.changed_at);
    assert_eq!(Some(moved.schedule_set_at), moved.changed_at);

    u.app.clock.advance(Duration::minutes(6));
    patch(&u, &made, json!({ "link": null })).await;
    let unlinked = notified(&u, &made).await;
    assert_eq!(unlinked.flags(), (false, false, true));
    assert_eq!(unlinked.schedule_set_at, moved.schedule_set_at);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn sending_the_same_values_again_changes_nothing(pool: PgPool) {
    let u = users(pool).await;
    u.app.clock.set(NOW);
    let mut body = full();
    body["starts_at"] = json!("2026-03-05T18:00:00.123456789Z");
    let made = create(&u, body.clone()).await;
    let created = notified(&u, &made).await;

    u.app.clock.advance(Duration::hours(1));
    body["place"] = json!(" Library ");
    patch(&u, &made, body).await;
    // The same instant, written from Paris.
    patch(
        &u,
        &made,
        json!({ "starts_at": "2026-03-05T19:00:00.123456+01:00" }),
    )
    .await;
    assert_eq!(notified(&u, &made).await, created);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_cancelled_meeting_is_kept_and_takes_no_more_writes(pool: PgPool) {
    let u = users(pool).await;
    let made = create(&u, full()).await;
    let cancel = format!("{}/cancel", path(&made));
    let (status, cancelled) = api(&u.app, "POST", &cancel, Some(&u.admin), None).await;
    assert_eq!(status, 200, "{cancelled}");
    assert!(cancelled["cancelled_at"].is_string());
    let (_, got) = api(&u.app, "GET", &path(&made), Some(&u.admin), None).await;
    assert_eq!(got, cancelled);

    for (method, at, body) in [
        ("POST", cancel.clone(), None),
        ("PATCH", path(&made), Some(json!({ "place": "Park" }))),
        ("PATCH", path(&made), Some(json!({}))),
    ] {
        let (status, problem) = api(&u.app, method, &at, Some(&u.admin), body).await;
        assert_eq!(status, 409, "{method} {problem}");
        assert_eq!(problem["code"], "meeting_cancelled");
    }
    let (_, after) = api(&u.app, "GET", &path(&made), Some(&u.admin), None).await;
    assert_eq!(after, cancelled);

    // A mistake can still be removed.
    let (status, _) = api(&u.app, "DELETE", &path(&made), Some(&u.admin), None).await;
    assert_eq!(status, 204);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_deleted_meeting_is_gone(pool: PgPool) {
    let u = users(pool).await;
    let made = create(&u, full()).await;
    let (status, _) = api(&u.app, "DELETE", &path(&made), Some(&u.admin), None).await;
    assert_eq!(status, 204);
    let (status, _) = api(&u.app, "GET", &path(&made), Some(&u.ann), None).await;
    assert_eq!(status, 404);
    let (status, _) = api(&u.app, "DELETE", &path(&made), Some(&u.admin), None).await;
    assert_eq!(status, 404);
    let cancel = format!("{}/cancel", path(&made));
    let (status, _) = api(&u.app, "POST", &cancel, Some(&u.admin), None).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_admin_writes_meetings(pool: PgPool) {
    let u = users(pool).await;
    let made = create(&u, full()).await;
    let cancel = format!("{}/cancel", path(&made));
    let (_, before) = api(&u.app, "GET", "/meetings", Some(&u.ann), None).await;
    for (method, at, body) in [
        ("POST", "/meetings".to_string(), Some(full())),
        ("PATCH", path(&made), Some(json!({ "place": "Park" }))),
        ("POST", cancel, None),
        ("DELETE", path(&made), None),
    ] {
        let (status, _) = api(&u.app, method, &at, None, body.clone()).await;
        assert_eq!(status, 401, "{method} {at}");
        let (status, _) = api(&u.app, method, &at, Some(&u.ann), body).await;
        assert_eq!(status, 403, "{method} {at}");
    }
    let (_, list) = api(&u.app, "GET", "/meetings", Some(&u.ann), None).await;
    assert_eq!(list, before);
    assert_eq!(list[0]["id"], made["id"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn no_log_line_carries_a_description(pool: PgPool) {
    let logs = logs::capture();
    let u = users(pool).await;
    let mut body = full();
    body["description"] = json!("whispered-words");
    let made = create(&u, body).await;
    patch(&u, &made, json!({ "description": "whispered-again" })).await;
    let written = String::from_utf8(logs.lock().unwrap().clone()).unwrap();
    assert!(written.contains("/meetings"), "nothing was captured");
    assert!(!written.contains("whispered"), "{written}");
}
