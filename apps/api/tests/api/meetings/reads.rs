use super::{create, path, starting};
use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::macros::datetime;
use uuid::Uuid;

/// A detail as a User who is no Admin reads it.
fn without_silent_names(mut meeting: Value) -> Value {
    meeting.as_object_mut().unwrap().remove("no_answer");
    meeting
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn every_user_reads_a_meeting_with_every_optional_field(pool: PgPool) {
    let u = users(pool).await;
    let made = create(
        &u,
        json!({
            "starts_at": "2031-03-05T19:00:00+01:00",
            "ends_at": "2031-03-05T21:00:00+01:00",
            "place": "  Café des Arts ",
            "link": "https://meet.example.test/club",
            "description": "We talk about chapter one.",
        }),
    )
    .await;
    let expected = json!({
        "id": made["id"],
        "starts_at": "2031-03-05T18:00:00Z",
        "ends_at": "2031-03-05T20:00:00Z",
        "has_started": false,
        "is_over": false,
        "place": "Café des Arts",
        "link": "https://meet.example.test/club",
        "description": "We talk about chapter one.",
        "cancelled_at": null,
        "references": [],
        "counts": { "going": 0, "not_going": 0, "no_answer": 3 },
        "my_answer": null,
        "club": { "id": TEST_CLUB, "name": "Test club" },
        "can_manage": true,
    });
    let mut detail = expected.clone();
    detail["going"] = json!([]);
    detail["not_going"] = json!([]);
    assert_eq!(without_silent_names(made.clone()), detail);

    let (status, got) = api(&u.app, "GET", &path(&made), Some(&u.ann), None).await;
    // Only its Organisers may write it.
    let mut expected = expected;
    expected["can_manage"] = json!(false);
    detail["can_manage"] = json!(false);
    assert_eq!((status, got), (200, detail));
    let (status, list) = api(&u.app, "GET", "/meetings", Some(&u.bob), None).await;
    assert_eq!((status, list), (200, json!([expected])));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_meeting_needs_only_a_start(pool: PgPool) {
    let u = users(pool).await;
    let made = starting(&u, "2031-03-05T18:00:00Z").await;
    for field in ["ends_at", "place", "link", "description", "cancelled_at"] {
        assert_eq!(made[field], Value::Null, "{field}");
    }
    let (_, got) = api(&u.app, "GET", &path(&made), Some(&u.ann), None).await;
    let mut expected = without_silent_names(made);
    expected["can_manage"] = json!(false);
    assert_eq!(got, expected);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn upcoming_meetings_come_soonest_first_then_past_ones_newest_first(pool: PgPool) {
    let u = users(pool).await;
    u.app.clock.set(datetime!(2026-06-15 12:00 UTC));
    let mut ids = Vec::new();
    for start in [
        "2026-08-01T18:00:00Z",
        "2026-01-01T18:00:00Z",
        "2026-07-01T18:00:00Z",
        "2026-05-01T18:00:00Z",
        "2026-09-01T18:00:00Z",
        // Now is not before this start: it has started.
        "2026-06-15T12:00:00Z",
    ] {
        ids.push(starting(&u, start).await["id"].clone());
    }
    let (status, cancelled) = api(
        &u.app,
        "POST",
        &format!("/meetings/{}/cancel", ids[0].as_str().unwrap()),
        Some(&u.admin),
        None,
    )
    .await;
    assert_eq!(status, 200, "{cancelled}");

    let (_, list) = api(&u.app, "GET", "/meetings", Some(&u.ann), None).await;
    let listed: Vec<&Value> = list.as_array().unwrap().iter().map(|m| &m["id"]).collect();
    let expected = [&ids[2], &ids[0], &ids[4], &ids[5], &ids[3], &ids[1]];
    assert_eq!(listed, expected);
    assert_eq!(list[1]["cancelled_at"], cancelled["cancelled_at"]);
    assert!(list[1]["cancelled_at"].is_string());
    assert_eq!(list[0]["cancelled_at"], Value::Null);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn reading_meetings_needs_a_login(pool: PgPool) {
    let u = users(pool).await;
    let made = starting(&u, "2031-03-05T18:00:00Z").await;
    for read in ["/meetings".to_string(), path(&made)] {
        let (status, _) = api(&u.app, "GET", &read, None, None).await;
        assert_eq!(status, 401, "{read}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unknown_meeting_is_not_found(pool: PgPool) {
    let u = users(pool).await;
    let unknown = format!("/meetings/{}", Uuid::now_v7());
    let (status, _) = api(&u.app, "GET", &unknown, Some(&u.ann), None).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_past_meeting_says_it_has_started_and_is_over(pool: PgPool) {
    let u = users(pool).await;
    for (starts_at, past) in [
        ("1999-03-05T18:00:00Z", true),
        ("2031-03-05T18:00:00Z", false),
    ] {
        let made = starting(&u, starts_at).await;
        assert_eq!(
            (&made["has_started"], &made["is_over"]),
            (&json!(past), &json!(past))
        );
    }
}
