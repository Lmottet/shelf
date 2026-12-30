//! Sittings: the timer on a Reading, and the past stretches added by hand.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::macros::datetime;

/// Ann's open Reading, started 2026-01-05, of a 300-page book, with the clock
/// on 2026-02-10 at 20:00 in Paris.
struct Book {
    u: Users,
    edition: String,
    item: String,
    reading: String,
}

async fn book(pool: PgPool) -> Book {
    let u = users(pool).await;
    u.app.clock.set(datetime!(2026-02-10 19:00 UTC));
    let body = json!({ "title": "Book", "format": "physical", "page_count": 300 });
    let edition = create_manual_edition(&u, &u.ann, body).await;
    let edition = edition["id"].as_str().unwrap().to_string();
    let item = add_to_library(&u, &u.ann, &edition, "owned").await;
    let reading = create_reading(&u, &u.ann, &item, json!({ "started_on": "2026-01-05" })).await;
    Book {
        u,
        edition,
        item,
        reading,
    }
}

impl Book {
    fn path(&self) -> String {
        format!(
            "/me/library/items/{}/readings/{}/sittings",
            self.item, self.reading
        )
    }

    async fn call(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        api(&self.u.app, method, path, Some(&self.u.ann), body).await
    }

    async fn start(&self) -> (u16, Value) {
        let path = format!("{}/start", self.path());
        self.call("POST", &path, None).await
    }

    async fn stop(&self, sitting: &Value, body: Value) -> (u16, Value) {
        let path = format!("{}/{}/stop", self.path(), sitting["id"].as_str().unwrap());
        self.call("POST", &path, Some(body)).await
    }

    async fn add(&self, from: &str, to: &str) -> (u16, Value) {
        let body = json!({ "started_at": from, "ended_at": to });
        self.call("POST", &self.path(), Some(body)).await
    }

    async fn running(&self) -> Value {
        let (status, answer) = self.call("GET", "/me/sittings/running", None).await;
        assert_eq!(status, 200, "{answer}");
        answer["sitting"].clone()
    }

    async fn list(&self) -> Value {
        let (status, list) = self.call("GET", &self.path(), None).await;
        assert_eq!(status, 200, "{list}");
        list
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_timer_runs_until_it_is_stopped(pool: PgPool) {
    let book = book(pool).await;
    assert_eq!(book.running().await, Value::Null);

    let (status, started) = book.start().await;
    assert_eq!(status, 201, "{started}");
    assert_eq!(started["ended_at"], Value::Null);
    let running = book.running().await;
    assert_eq!(running["id"], started["id"]);
    assert_eq!(running["item_id"], book.item.as_str());
    assert_eq!(running["reading_id"], book.reading.as_str());
    assert_eq!(running["edition_id"], book.edition.as_str());
    assert_eq!(running["title"], "Book");

    book.u.app.clock.advance(time::Duration::minutes(30));
    let (status, stopped) = book.stop(&started, json!({})).await;
    assert_eq!(status, 200, "{stopped}");
    assert!(stopped["ended_at"].is_string(), "{stopped}");
    assert_eq!(book.running().await, Value::Null);
    assert_eq!(book.list().await, json!([stopped]));
}

fn code(answer: &(u16, Value)) -> (u16, &str) {
    (answer.0, answer.1["code"].as_str().unwrap_or_default())
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn one_timer_runs_at_a_time(pool: PgPool) {
    let book = book(pool).await;
    let (_, first) = book.start().await;
    assert_eq!(code(&book.start().await), (409, "sitting_running"));

    book.u.app.clock.advance(time::Duration::minutes(5));
    assert_eq!(book.stop(&first, json!({})).await.0, 200);
    assert_eq!(
        code(&book.stop(&first, json!({})).await),
        (409, "sitting_stopped")
    );
    assert_eq!(book.start().await.0, 201);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_sitting_keeps_within_its_bounds(pool: PgPool) {
    let book = book(pool).await;
    // Now is 2026-02-10 19:00 UTC.
    for (from, to, refusal) in [
        (
            "2026-02-10T18:00:00Z",
            "2026-02-10T19:30:00Z",
            "sitting_in_future",
        ),
        (
            "2026-02-11T10:00:00Z",
            "2026-02-11T11:00:00Z",
            "sitting_in_future",
        ),
        (
            "2026-02-09T11:00:00Z",
            "2026-02-09T10:00:00Z",
            "sitting_backwards",
        ),
        (
            "2026-02-08T10:00:00Z",
            "2026-02-09T10:01:00Z",
            "sitting_too_long",
        ),
    ] {
        assert_eq!(
            code(&book.add(from, to).await),
            (422, refusal),
            "{from} {to}"
        );
    }
    let whole_day = book
        .add("2026-02-08T10:00:00Z", "2026-02-09T10:00:00Z")
        .await;
    assert_eq!(whole_day.0, 201, "{}", whole_day.1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn sittings_of_one_user_never_overlap(pool: PgPool) {
    let book = book(pool).await;
    let held = book
        .add("2026-02-09T10:00:00Z", "2026-02-09T11:00:00Z")
        .await;
    assert_eq!(held.0, 201, "{}", held.1);
    for (from, to) in [
        ("2026-02-09T10:30:00Z", "2026-02-09T11:30:00Z"),
        ("2026-02-09T09:00:00Z", "2026-02-09T12:00:00Z"),
        ("2026-02-09T10:15:00Z", "2026-02-09T10:45:00Z"),
    ] {
        assert_eq!(
            code(&book.add(from, to).await),
            (422, "sitting_overlap"),
            "{from}"
        );
    }
    // One may start where another ends.
    assert_eq!(
        book.add("2026-02-09T11:00:00Z", "2026-02-09T12:00:00Z")
            .await
            .0,
        201
    );
    assert_eq!(
        book.add("2026-02-09T09:00:00Z", "2026-02-09T10:00:00Z")
            .await
            .0,
        201
    );

    // A running timer reaches to any later instant.
    let (_, timer) = book.start().await;
    book.u.app.clock.advance(time::Duration::hours(1));
    assert_eq!(
        code(
            &book
                .add("2026-02-10T19:10:00Z", "2026-02-10T19:20:00Z")
                .await
        ),
        (422, "sitting_overlap")
    );
    // Nor can its start be moved into an earlier one.
    let path = format!("{}/{}", book.path(), timer["id"].as_str().unwrap());
    let back = json!({ "started_at": "2026-02-09T11:30:00Z" });
    assert_eq!(
        code(&book.call("PATCH", &path, Some(back)).await),
        (422, "sitting_overlap")
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_forgotten_timer_is_stopped_at_the_time_given(pool: PgPool) {
    let book = book(pool).await;
    let (_, timer) = book.start().await;
    book.u.app.clock.advance(time::Duration::days(2));
    assert_eq!(
        code(&book.stop(&timer, json!({})).await),
        (422, "sitting_too_long")
    );
    let (status, stopped) = book
        .stop(&timer, json!({ "ended_at": "2026-02-10T20:00:00Z" }))
        .await;
    assert_eq!(status, 200, "{stopped}");
    assert_eq!(stopped["ended_at"], "2026-02-10T20:00:00Z");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_finished_reading_starts_no_timer_but_stops_and_takes_past_ones(pool: PgPool) {
    let book = book(pool).await;
    let (_, timer) = book.start().await;
    let reading = format!("/me/library/items/{}/readings/{}", book.item, book.reading);
    let finish = json!({ "finished_on": "2026-02-10", "outcome": "finished" });
    assert_eq!(book.call("PATCH", &reading, Some(finish)).await.0, 200);

    book.u.app.clock.advance(time::Duration::minutes(5));
    assert_eq!(book.stop(&timer, json!({})).await.0, 200);
    assert_eq!(code(&book.start().await), (409, "reading_closed"));
    assert_eq!(
        book.add("2026-02-01T10:00:00Z", "2026-02-01T11:00:00Z")
            .await
            .0,
        201
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn times_are_corrected_and_sittings_removed(pool: PgPool) {
    let book = book(pool).await;
    let (_, held) = book
        .add("2026-02-09T10:00:00Z", "2026-02-09T11:00:00Z")
        .await;
    let path = format!("{}/{}", book.path(), held["id"].as_str().unwrap());
    let later = json!({ "ended_at": "2026-02-09T11:30:00Z" });
    let (status, changed) = book.call("PATCH", &path, Some(later)).await;
    assert_eq!(status, 200, "{changed}");
    assert_eq!(changed["started_at"], "2026-02-09T10:00:00Z");
    assert_eq!(changed["ended_at"], "2026-02-09T11:30:00Z");

    assert_eq!(book.call("DELETE", &path, None).await.0, 204);
    assert_eq!(book.list().await, json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_the_owner_writes_and_others_see_ended_sittings(pool: PgPool) {
    let book = book(pool).await;
    let (_, past) = book
        .add("2026-02-09T10:00:00Z", "2026-02-09T11:00:00Z")
        .await;
    let (_, timer) = book.start().await;
    let bob = &book.u.bob;
    let one = format!("{}/{}", book.path(), timer["id"].as_str().unwrap());
    for (method, path, body) in [
        ("GET", book.path(), None),
        (
            "POST",
            book.path(),
            Some(
                json!({ "started_at": "2026-02-01T10:00:00Z", "ended_at": "2026-02-01T11:00:00Z" }),
            ),
        ),
        ("POST", format!("{}/start", book.path()), None),
        ("POST", format!("{one}/stop"), Some(json!({}))),
        ("PATCH", one.clone(), Some(json!({}))),
        ("DELETE", one.clone(), None),
    ] {
        let (status, answer) = api(&book.u.app, method, &path, Some(bob), body).await;
        assert_eq!(status, 404, "{method} {path}: {answer}");
    }
    let (_, running) = api(&book.u.app, "GET", "/me/sittings/running", Some(bob), None).await;
    assert_eq!(running["sitting"], Value::Null);

    let library = library_id(&book.u, &book.u.ann).await;
    let seen = format!(
        "/libraries/{library}/items/{}/readings/{}/sittings",
        book.item, book.reading
    );
    let (status, list) = api(&book.u.app, "GET", &seen, Some(bob), None).await;
    assert_eq!(status, 200, "{list}");
    assert_eq!(list, json!([past]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_day_with_a_sitting_counts_for_the_streak_and_the_years(pool: PgPool) {
    let book = book(pool).await;
    // 2025-12-31 23:30 in Paris, ending in 2026: it counts on the day it started.
    assert_eq!(
        book.add("2025-12-31T22:30:00Z", "2026-01-01T00:30:00Z")
            .await
            .0,
        201
    );
    // Yesterday; a running timer today counts only once stopped.
    assert_eq!(
        book.add("2026-02-09T10:00:00Z", "2026-02-09T11:00:00Z")
            .await
            .0,
        201
    );
    let (_, timer) = book.start().await;

    let streak = async || {
        let (status, badges) = book.call("GET", "/me/library/badges", None).await;
        assert_eq!(status, 200, "{badges}");
        badges["streak"]["current"].clone()
    };
    assert_eq!(streak().await, 1);
    let (_, stats) = book.call("GET", "/me/library/stats", None).await;
    assert_eq!(stats["active_years"], json!([2025, 2026]));

    book.u.app.clock.advance(time::Duration::minutes(5));
    assert_eq!(book.stop(&timer, json!({})).await.0, 200);
    assert_eq!(streak().await, 2);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn times_are_kept_to_the_minute(pool: PgPool) {
    let book = book(pool).await;
    book.u.app.clock.set(datetime!(2026-02-10 19:00:40 UTC));
    let (_, timer) = book.start().await;
    assert_eq!(timer["started_at"], "2026-02-10T19:00:00Z");
    book.u.app.clock.set(datetime!(2026-02-10 19:30:45 UTC));
    let (_, stopped) = book.stop(&timer, json!({})).await;
    assert_eq!(stopped["ended_at"], "2026-02-10T19:30:00Z");

    // So the next one may start at the minute shown as the end.
    book.u.app.clock.set(datetime!(2026-02-10 20:00:00 UTC));
    let next = book
        .add("2026-02-10T19:30:00Z", "2026-02-10T19:45:00Z")
        .await;
    assert_eq!(next.0, 201, "{}", next.1);
}
