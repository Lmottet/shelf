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

    fn one(&self, sitting: &Value) -> String {
        format!("{}/{}", self.path(), sitting["id"].as_str().unwrap())
    }

    /// Stops at page 10, unless the body says where.
    async fn stop(&self, sitting: &Value, mut body: Value) -> (u16, Value) {
        if body.get("position").is_none() {
            body["position"] = json!(10);
        }
        let path = format!("{}/stop", self.one(sitting));
        self.call("POST", &path, Some(body)).await
    }

    async fn pause(&self, sitting: &Value) -> (u16, Value) {
        let path = format!("{}/pause", self.one(sitting));
        self.call("POST", &path, None).await
    }

    async fn resume(&self, sitting: &Value) -> (u16, Value) {
        let path = format!("{}/resume", self.one(sitting));
        self.call("POST", &path, None).await
    }

    async fn end_reading(&self, change: Value) -> (u16, Value) {
        let path = format!("/me/library/items/{}/readings/{}", self.item, self.reading);
        self.call("PATCH", &path, Some(change)).await
    }

    async fn finish(&self) -> (u16, Value) {
        self.end_reading(json!({ "finished_on": "2026-02-10", "outcome": "finished" }))
            .await
    }

    /// The Reading's logged positions, newest first.
    async fn positions(&self) -> Vec<i64> {
        let path = format!(
            "/me/library/items/{}/readings/{}/progress",
            self.item, self.reading
        );
        let (status, list) = self.call("GET", &path, None).await;
        assert_eq!(status, 200, "{list}");
        list.as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["position"].as_i64().unwrap())
            .collect()
    }

    fn wait(&self, minutes: i64) {
        self.u.app.clock.advance(time::Duration::minutes(minutes));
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
async fn a_finished_reading_starts_no_timer_but_takes_past_ones(pool: PgPool) {
    let book = book(pool).await;
    assert_eq!(book.finish().await.0, 200);

    assert_eq!(code(&book.start().await), (409, "reading_closed"));
    assert_eq!(
        book.add("2026-02-01T10:00:00Z", "2026-02-01T11:00:00Z")
            .await
            .0,
        201
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_pause_is_kept_and_is_not_reading_time(pool: PgPool) {
    let book = book(pool).await;
    let (_, timer) = book.start().await;
    assert_eq!(
        code(&book.resume(&timer).await),
        (422, "sitting_not_paused")
    );

    book.wait(10);
    let (status, paused) = book.pause(&timer).await;
    assert_eq!(status, 200, "{paused}");
    assert_eq!(paused["paused_at"], "2026-02-10T19:10:00Z");
    assert_eq!(code(&book.pause(&timer).await), (422, "sitting_paused"));
    // Pausing asks for no position, and a paused timer is still the one timer.
    assert_eq!(book.positions().await, Vec::<i64>::new());
    assert_eq!(code(&book.start().await), (409, "sitting_running"));

    book.wait(5);
    let (status, resumed) = book.resume(&timer).await;
    assert_eq!(status, 200, "{resumed}");
    assert_eq!(resumed["paused_at"], Value::Null);
    assert_eq!(resumed["paused_seconds"], 300);
    let running = book.running().await;
    assert_eq!(running["paused_seconds"], 300);
    assert_eq!(book.list().await[0]["read_minutes"], Value::Null);
    assert_eq!(running["asks"], json!({ "unit": "page", "current": null }));

    book.wait(10);
    let (status, stopped) = book.stop(&timer, json!({ "position": 42 })).await;
    assert_eq!(status, 200, "{stopped}");
    assert_eq!(stopped["ended_at"], "2026-02-10T19:25:00Z");
    assert_eq!(stopped["paused_seconds"], 300);
    // From 19:00 to 19:25, less the 5 minutes paused.
    assert_eq!(stopped["read_minutes"], 20);
    assert_eq!(book.positions().await, [42]);
    assert_eq!(book.list().await, json!([stopped]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn stopping_a_paused_timer_ends_it_where_it_paused(pool: PgPool) {
    let book = book(pool).await;
    let (_, timer) = book.start().await;
    book.wait(20);
    assert_eq!(book.pause(&timer).await.0, 200);
    book.u.app.clock.advance(time::Duration::days(3));

    let (status, stopped) = book.stop(&timer, json!({})).await;
    assert_eq!(status, 200, "{stopped}");
    assert_eq!(stopped["ended_at"], "2026-02-10T19:20:00Z");
    // The Pause it was left in never ended, so it is none.
    assert_eq!(stopped["paused_at"], Value::Null);
    assert_eq!(stopped["paused_seconds"], 0);
    assert_eq!(stopped["read_minutes"], 20);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_day_old_timer_is_neither_paused_nor_resumed(pool: PgPool) {
    let book = book(pool).await;
    let (_, timer) = book.start().await;
    assert_eq!(book.pause(&timer).await.0, 200);
    book.wait(24 * 60 + 1);
    assert_eq!(code(&book.resume(&timer).await), (422, "sitting_too_long"));
    assert_eq!(code(&book.pause(&timer).await), (422, "sitting_too_long"));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn corrected_times_keep_their_pauses(pool: PgPool) {
    let book = book(pool).await;
    let (_, timer) = book.start().await;
    book.wait(10);
    book.pause(&timer).await;
    book.wait(10);
    book.resume(&timer).await;

    let path = book.one(&timer);
    let end = json!({ "ended_at": "2026-02-10T19:20:00Z" });
    assert_eq!(
        book.call("PATCH", &path, Some(end)).await.0,
        422,
        "an unfinished one is stopped, not given an end"
    );

    book.wait(10);
    assert_eq!(book.stop(&timer, json!({})).await.0, 200);
    for change in [
        json!({ "ended_at": "2026-02-10T19:15:00Z" }),
        json!({ "started_at": "2026-02-10T19:15:00Z" }),
    ] {
        assert_eq!(
            code(&book.call("PATCH", &path, Some(change)).await),
            (422, "sitting_pause_outside")
        );
    }
    // 19:00 to 19:30, less the 10 minutes paused.
    let change = json!({ "ended_at": "2026-02-10T19:25:00Z" });
    let (status, corrected) = book.call("PATCH", &path, Some(change)).await;
    assert_eq!(status, 200, "{corrected}");
    assert_eq!(corrected["read_minutes"], 15);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_stop_confirmed_later_ends_when_it_was_pressed(pool: PgPool) {
    let book = book(pool).await;
    let (_, timer) = book.start().await;
    book.wait(30);
    let (status, stopped) = book.stop(&timer, json!({ "ended_seconds_ago": 600 })).await;
    assert_eq!(status, 200, "{stopped}");
    assert_eq!(stopped["ended_at"], "2026-02-10T19:20:00Z");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn stopping_needs_a_position_that_fits(pool: PgPool) {
    let book = book(pool).await;
    let (_, timer) = book.start().await;
    book.wait(5);
    let path = format!("{}/stop", book.one(&timer));
    let (status, answer) = book.call("POST", &path, Some(json!({}))).await;
    assert_eq!(status, 422, "{answer}");
    assert_eq!(
        code(&book.stop(&timer, json!({ "position": 301 })).await),
        (422, "progress_out_of_bounds")
    );
    assert_eq!(book.running().await["id"], timer["id"], "still running");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn finishing_a_reading_stops_its_timer_at_the_end_of_the_book(pool: PgPool) {
    let book = book(pool).await;
    let (_, timer) = book.start().await;
    book.wait(30);
    book.pause(&timer).await;
    book.wait(30);

    assert_eq!(book.finish().await.0, 200);
    assert_eq!(book.running().await, Value::Null);
    let list = book.list().await;
    assert_eq!(list[0]["ended_at"], "2026-02-10T19:30:00Z");
    assert_eq!(book.positions().await, [300]);

    // Taken back, the end of the book goes; the reading time stays.
    let resume = json!({ "finished_on": null });
    assert_eq!(book.end_reading(resume).await.0, 200);
    assert_eq!(book.positions().await, Vec::<i64>::new());
    assert_eq!(book.list().await, list);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn finishing_without_a_timer_logs_the_end_of_the_book(pool: PgPool) {
    let book = book(pool).await;
    let progress = format!(
        "/me/library/items/{}/readings/{}/progress",
        book.item, book.reading
    );
    let logged = json!({ "position": 40, "on": "2026-02-01" });
    assert_eq!(book.call("POST", &progress, Some(logged)).await.0, 201);

    assert_eq!(book.finish().await.0, 200);
    assert_eq!(book.positions().await, [300, 40]);

    // A corrected finish date takes the entry along.
    let earlier = json!({ "finished_on": "2026-02-05" });
    assert_eq!(book.end_reading(earlier).await.0, 200);
    let (_, list) = book.call("GET", &progress, None).await;
    assert_eq!(list[0]["on"], "2026-02-05", "{list}");

    let resume = json!({ "finished_on": null });
    assert_eq!(book.end_reading(resume).await.0, 200);
    assert_eq!(book.positions().await, [40]);

    // Finished on an unknown day: the end is reached on none.
    let unknown = json!({ "outcome": "finished" });
    assert_eq!(book.end_reading(unknown).await.0, 200);
    assert_eq!(book.positions().await, [40]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn finishing_from_the_last_page_logs_it_once(pool: PgPool) {
    let book = book(pool).await;
    let (_, timer) = book.start().await;
    book.wait(5);
    assert_eq!(book.stop(&timer, json!({ "position": 300 })).await.0, 200);
    let (_, again) = book.start().await;
    assert_eq!(again["ended_at"], Value::Null);
    book.wait(5);
    assert_eq!(book.finish().await.0, 200);
    assert_eq!(book.positions().await, [300]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn stopping_a_reading_stops_its_timer_and_logs_nothing(pool: PgPool) {
    let book = book(pool).await;
    book.start().await;
    book.wait(30);
    let abandon = json!({ "finished_on": "2026-02-10", "outcome": "abandoned" });
    assert_eq!(book.end_reading(abandon).await.0, 200);
    assert_eq!(book.list().await[0]["ended_at"], "2026-02-10T19:30:00Z");
    assert_eq!(book.positions().await, Vec::<i64>::new());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_day_old_running_timer_keeps_its_reading_open(pool: PgPool) {
    let book = book(pool).await;
    book.start().await;
    book.u.app.clock.advance(time::Duration::days(2));
    let finish = json!({ "finished_on": "2026-02-12", "outcome": "finished" });
    assert_eq!(
        code(&book.end_reading(finish).await),
        (422, "sitting_too_long")
    );
    assert!(book.running().await.is_object());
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
async fn only_the_owner_reads_and_writes_sittings(pool: PgPool) {
    let book = book(pool).await;
    book.add("2026-02-09T10:00:00Z", "2026-02-09T11:00:00Z")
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
        ("POST", format!("{one}/pause"), None),
        ("POST", format!("{one}/resume"), None),
        ("PATCH", one.clone(), Some(json!({}))),
        ("DELETE", one.clone(), None),
    ] {
        let (status, answer) = api(&book.u.app, method, &path, Some(bob), body).await;
        assert_eq!(status, 404, "{method} {path}: {answer}");
    }
    let (_, running) = api(&book.u.app, "GET", "/me/sittings/running", Some(bob), None).await;
    assert_eq!(running["sitting"], Value::Null);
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

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_timer_that_crosses_midnight_logs_on_the_day_it_started(pool: PgPool) {
    let book = book(pool).await;
    let progress = format!(
        "/me/library/items/{}/readings/{}/progress",
        book.item, book.reading
    );
    // Started on the 10th at 20:00 in Paris, stopped on the 11th at 01:00.
    let (_, timer) = book.start().await;
    book.wait(5 * 60);
    assert_eq!(book.stop(&timer, json!({})).await.0, 200);
    let (_, list) = book.call("GET", &progress, None).await;
    assert_eq!(list[0]["on"], "2026-02-10", "{list}");

    // The same for the end of a book finished on an unknown day.
    book.wait(20 * 60);
    assert_eq!(book.start().await.0, 201);
    book.wait(5 * 60);
    let unknown = json!({ "outcome": "finished" });
    assert_eq!(book.end_reading(unknown).await.0, 200);
    let (_, list) = book.call("GET", &progress, None).await;
    assert_eq!(list[0]["position"], 300, "{list}");
    assert_eq!(list[0]["on"], "2026-02-11", "{list}");
}

/// A start date in the future is accepted, a year typed wrong say: it must not
/// keep the timer from stopping, and nothing is logged after today.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_start_date_in_the_future_keeps_no_timer_from_stopping(pool: PgPool) {
    let book = book(pool).await;
    let later = json!({ "started_on": "2027-01-05" });
    assert_eq!(book.end_reading(later).await.0, 200);
    let (_, timer) = book.start().await;
    book.wait(5);
    let (status, stopped) = book.stop(&timer, json!({})).await;
    assert_eq!(status, 200, "{stopped}");

    let finish = json!({ "finished_on": "2027-01-10", "outcome": "finished" });
    assert_eq!(book.end_reading(finish).await.0, 200);
    let path = format!(
        "/me/library/items/{}/readings/{}/progress",
        book.item, book.reading
    );
    let (_, list) = book.call("GET", &path, None).await;
    let days: Vec<_> = list.as_array().unwrap().iter().map(|e| &e["on"]).collect();
    assert_eq!(days, ["2026-02-10", "2026-02-10"], "{list}");
}

/// The database holds what the API checks, whoever writes.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_database_refuses_an_overlapping_or_borrowed_sitting(pool: PgPool) {
    let u = users(pool.clone()).await;
    for email in ["ann@example.com", "bob@example.com"] {
        sqlx::query(
            "WITH e AS (
                 INSERT INTO editions (id, title, format, source, created_at)
                 VALUES (gen_random_uuid(), 'Book', 'physical', 'manual', now())
                 RETURNING id
             ), i AS (
                 INSERT INTO library_items
                     (id, library_id, user_id, edition_id, ownership, created_at, updated_at)
                 SELECT gen_random_uuid(), l.id, l.user_id, e.id, 'owned', now(), now()
                 FROM libraries l JOIN users w ON w.id = l.user_id, e
                 WHERE w.email = $1
                 RETURNING id
             )
             INSERT INTO readings (id, library_item_id, created_at, updated_at)
             SELECT gen_random_uuid(), i.id, now(), now() FROM i",
        )
        .bind(email)
        .execute(&pool)
        .await
        .unwrap();
    }
    let sit = async |whose: &str, reading_of: &str| {
        sqlx::query(
            "INSERT INTO sittings (id, user_id, reading_id, started_at, ended_at,
                                   created_at, updated_at)
             SELECT gen_random_uuid(), w.id, r.id, '2026-01-05T10:00Z',
                    '2026-01-05T11:00Z', now(), now()
             FROM users w, readings r JOIN users o ON o.id = r.user_id
             WHERE w.email = $1 AND o.email = $2",
        )
        .bind(whose)
        .bind(reading_of)
        .execute(&pool)
        .await
        .map(|done| done.rows_affected())
        .map_err(|e| {
            e.as_database_error()
                .and_then(|e| e.constraint())
                .map(str::to_string)
        })
    };
    drop(u);

    let borrowed = sit("ann@example.com", "bob@example.com").await;
    assert_eq!(borrowed, Err(Some("sittings_owner".to_string())));
    assert_eq!(sit("ann@example.com", "ann@example.com").await, Ok(1));
    let again = sit("ann@example.com", "ann@example.com").await;
    assert_eq!(again, Err(Some("sittings_no_overlap".to_string())));
}
