//! Progress entries: where the owner stands in a Reading, and the current
//! position each Reading shows.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::macros::datetime;

/// Ann's Reading, started 2026-01-05, of an Edition with this Format and
/// Length (pages, chapters, minutes).
struct Book {
    u: Users,
    edition: String,
    item: String,
    reading: String,
}

async fn book(pool: PgPool, format: &str, length: [Option<i32>; 3]) -> Book {
    let u = users(pool).await;
    let body = json!({
        "title": "Book", "format": format, "page_count": length[0],
        "chapter_count": length[1], "duration_minutes": length[2],
    });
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

fn entries(item: &str, reading: &str) -> String {
    format!("/me/library/items/{item}/readings/{reading}/progress")
}

impl Book {
    fn path(&self) -> String {
        entries(&self.item, &self.reading)
    }

    fn entry_path(&self, entry: &Value) -> String {
        format!("{}/{}", self.path(), entry["id"].as_str().unwrap())
    }

    async fn call(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        api(&self.u.app, method, path, Some(&self.u.ann), body).await
    }

    async fn add(&self, body: Value) -> (u16, Value) {
        self.call("POST", &self.path(), Some(body)).await
    }

    async fn added(&self, body: Value) -> Value {
        let (status, entry) = self.add(body).await;
        assert_eq!(status, 201, "{entry}");
        entry
    }

    async fn list(&self) -> Value {
        let (status, list) = self.call("GET", &self.path(), None).await;
        assert_eq!(status, 200, "{list}");
        list
    }

    /// The Reading as the Readings list shows it.
    async fn read(&self) -> Value {
        let path = format!("/me/library/items/{}/readings", self.item);
        let (status, list) = self.call("GET", &path, None).await;
        assert_eq!(status, 200, "{list}");
        list.as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == self.reading.as_str())
            .unwrap()
            .clone()
    }

    async fn finish(&self, on: &str) -> Value {
        let change = json!({ "finished_on": on });
        change_reading(&self.u, &self.u.ann, &self.item, &self.reading, change).await
    }

    async fn reading_status(&self) -> Value {
        own_item(&self.u, &self.u.ann, &self.item).await["reading_status"].clone()
    }
}

const PAGES: [Option<i32>; 3] = [Some(300), None, None];

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_entry_takes_the_unit_of_the_format_and_a_percentage(pool: PgPool) {
    let book = book(pool, "physical", PAGES).await;

    let entry = book
        .added(json!({ "position": 100, "on": "2026-01-06" }))
        .await;

    assert_eq!(entry["unit"], "page");
    assert_eq!(entry["position"], 100);
    assert_eq!(entry["on"], "2026-01-06");
    assert_eq!(entry["percent"], 33, "rounded down");
    assert!(entry["created_at"].is_string(), "{entry}");
    assert_eq!(book.list().await, json!([entry]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_ebook_counts_the_finished_chapters(pool: PgPool) {
    let book = book(pool, "ebook", [None, Some(3), None]).await;
    for (chapter, percent) in [(1, 0), (2, 33), (3, 66)] {
        let entry = book.added(json!({ "position": chapter })).await;
        assert_eq!(entry["unit"], "chapter");
        assert_eq!(entry["percent"], percent, "chapter {chapter}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_audiobook_counts_the_time_listened(pool: PgPool) {
    let book = book(pool, "audio", [None, None, Some(3)]).await;
    for (remaining, percent) in [(3, 0), (2, 33), (1, 66), (0, 100)] {
        let entry = book.added(json!({ "position": remaining })).await;
        assert_eq!(entry["unit"], "remaining_minutes");
        assert_eq!(entry["percent"], percent, "{remaining} left");
    }
}

// ---- Bounds ------------------------------------------------------------------

/// Each position, and whether it is taken.
async fn expect_positions(book: &Book, positions: &[(i64, bool)]) {
    for &(position, taken) in positions {
        let (status, body) = book.add(json!({ "position": position })).await;
        if taken {
            assert_eq!(status, 201, "{position} -> {body}");
        } else {
            assert_eq!(status, 422, "{position} -> {body}");
            assert_eq!(body["code"], "progress_out_of_bounds", "{body}");
        }
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_page_runs_from_zero_to_the_page_count(pool: PgPool) {
    let book = book(pool, "physical", PAGES).await;
    expect_positions(&book, &[(-1, false), (0, true), (300, true), (301, false)]).await;
    let (_, refused) = book.add(json!({ "position": 301 })).await;
    assert_eq!(refused["detail"], "position must be from 0 to 300");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_chapter_runs_from_one_to_the_chapter_count(pool: PgPool) {
    let book = book(pool, "ebook", [Some(300), Some(12), None]).await;
    expect_positions(&book, &[(0, false), (1, true), (12, true), (13, false)]).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_remaining_time_runs_from_zero_to_the_duration(pool: PgPool) {
    let book = book(pool, "audio", [None, None, Some(65)]).await;
    expect_positions(&book, &[(-1, false), (0, true), (65, true), (66, false)]).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn without_a_page_count_only_the_cap_applies(pool: PgPool) {
    let book = book(pool, "physical", [None, Some(5), Some(5)]).await;
    expect_positions(
        &book,
        &[
            (-1, false),
            (0, true),
            (100_000, true),
            (100_001, false),
            (i64::from(i32::MAX) + 1, false),
        ],
    )
    .await;
    assert_eq!(book.list().await[0]["percent"], json!(null));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn without_a_chapter_count_only_the_cap_applies(pool: PgPool) {
    let book = book(pool, "ebook", [Some(5), None, None]).await;
    expect_positions(
        &book,
        &[(0, false), (1, true), (10_000, true), (10_001, false)],
    )
    .await;
    assert_eq!(book.list().await[0]["percent"], json!(null));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn without_a_duration_only_the_cap_applies(pool: PgPool) {
    let book = book(pool, "audio", [Some(5), None, None]).await;
    expect_positions(
        &book,
        &[(-1, false), (0, true), (100_000, true), (100_001, false)],
    )
    .await;
    assert_eq!(book.list().await[0]["percent"], json!(null));
}

// ---- The current position ----------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_latest_day_then_the_last_created_is_current(pool: PgPool) {
    let book = book(pool, "physical", PAGES).await;
    assert_eq!(book.read().await["progress"], json!(null));

    let first = book
        .added(json!({ "position": 50, "on": "2026-01-08" }))
        .await;
    let second = book
        .added(json!({ "position": 30, "on": "2026-01-08" }))
        .await;
    let backdated = book
        .added(json!({ "position": 200, "on": "2026-01-07" }))
        .await;

    assert_eq!(book.list().await, json!([second, first, backdated]));
    assert_eq!(
        book.read().await["progress"],
        json!({ "unit": "page", "position": 30, "on": "2026-01-08", "percent": 10 })
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn every_reading_answer_carries_the_current_position(pool: PgPool) {
    let book = book(pool, "physical", PAGES).await;
    book.added(json!({ "position": 150, "on": "2026-01-08" }))
        .await;

    let finished = book.finish("2026-01-09").await;
    // Finishing logs the end of the book.
    assert_eq!(finished["progress"]["position"], 300, "{finished}");

    // A re-read starts with no position, and leaves the first pass its own.
    let path = format!("/me/library/items/{}/readings", book.item);
    let (status, again) = book.call("POST", &path, Some(json!({}))).await;
    assert_eq!(status, 201, "{again}");
    assert_eq!(again["progress"], json!(null));
    let (_, list) = book.call("GET", &path, None).await;
    assert_eq!(list[0]["progress"], json!(null));
    assert_eq!(list[1]["progress"]["percent"], 100);
}

// ---- Dates -------------------------------------------------------------------

fn refused_date(answer: (u16, Value), detail: &str) {
    let (status, body) = answer;
    assert_eq!(status, 422, "{body}");
    assert_eq!(body["code"], "entry_date_out_of_range", "{body}");
    assert_eq!(body["detail"], detail);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_date_defaults_to_today_in_paris_and_stays_inside_the_reading(pool: PgPool) {
    let book = book(pool, "physical", PAGES).await;
    // Already the 11th in Paris.
    book.u.app.clock.set(datetime!(2026-01-10 23:30 UTC));

    let entry = book.added(json!({ "position": 1 })).await;
    assert_eq!(entry["on"], "2026-01-11");
    book.added(json!({ "position": 1, "on": "2026-01-05" }))
        .await;

    refused_date(
        book.add(json!({ "position": 1, "on": "2026-01-12" })).await,
        "on must be 2026-01-11 or earlier",
    );
    refused_date(
        book.add(json!({ "position": 1, "on": "2026-01-04" })).await,
        "on must be 2026-01-05 or later",
    );
    let path = book.entry_path(&entry);
    refused_date(
        book.call("PATCH", &path, Some(json!({ "on": "2026-01-12" })))
            .await,
        "on must be 2026-01-11 or earlier",
    );
    refused_date(
        book.call("PATCH", &path, Some(json!({ "on": "2026-01-04" })))
            .await,
        "on must be 2026-01-05 or later",
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reading_without_a_start_date_has_no_lower_bound(pool: PgPool) {
    let mut book = book(pool, "physical", PAGES).await;
    book.reading = create_reading(&book.u, &book.u.ann, &book.item, json!({})).await;
    book.added(json!({ "position": 1, "on": "1999-01-01" }))
        .await;
}

/// A date the Reading's new dates left outside stays, but the next edit of the
/// entry is checked against the new bounds, even one that sends no date.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn changing_a_readings_dates_leaves_its_entries(pool: PgPool) {
    let book = book(pool, "physical", PAGES).await;
    let entry = book
        .added(json!({ "position": 10, "on": "2026-01-06" }))
        .await;
    let reading = format!("/me/library/items/{}/readings/{}", book.item, book.reading);

    let (status, body) = book
        .call(
            "PATCH",
            &reading,
            Some(json!({ "started_on": "2026-01-08" })),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(book.list().await, json!([entry]));

    let path = book.entry_path(&entry);
    refused_date(
        book.call("PATCH", &path, Some(json!({ "position": 11 })))
            .await,
        "on must be 2026-01-08 or later",
    );
    assert_eq!(book.list().await, json!([entry]));
    let (status, edited) = book
        .call(
            "PATCH",
            &path,
            Some(json!({ "position": 11, "on": "2026-01-08" })),
        )
        .await;
    assert_eq!(status, 200, "{edited}");

    book.finish("2026-01-09").await;
    let (status, body) = book
        .call(
            "PATCH",
            &reading,
            Some(json!({ "started_on": "2026-01-05", "finished_on": "2026-01-07" })),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    refused_date(
        book.call("PATCH", &path, Some(json!({ "position": 12 })))
            .await,
        "on must be 2026-01-07 or earlier",
    );
    // The entry Finish added follows the corrected date; the typed one stays.
    let list = book.list().await;
    assert_eq!(list[0], edited, "{list}");
    assert_eq!(list[1]["on"], "2026-01-07", "{list}");
}

// ---- Closed Readings, edits and deletes ---------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_closed_reading_takes_no_new_entry_but_edits_and_deletes(pool: PgPool) {
    let book = book(pool, "physical", PAGES).await;
    let entry = book
        .added(json!({ "position": 10, "on": "2026-01-06" }))
        .await;
    book.finish("2026-01-09").await;

    let (status, body) = book.add(json!({ "position": 20 })).await;
    assert_eq!(
        (status, &body["code"]),
        (409, &json!("reading_closed")),
        "{body}"
    );

    let path = book.entry_path(&entry);
    refused_date(
        book.call("PATCH", &path, Some(json!({ "on": "2026-01-10" })))
            .await,
        "on must be 2026-01-09 or earlier",
    );
    let (status, edited) = book
        .call(
            "PATCH",
            &path,
            Some(json!({ "position": 300, "on": "2026-01-09" })),
        )
        .await;
    assert_eq!(status, 200, "{edited}");
    assert_eq!(edited["percent"], 100);
    assert_eq!(edited["created_at"], entry["created_at"]);
    // Beside the end of the book that Finish logged, created after it.
    let list = book.list().await;
    assert_eq!(list[1], edited, "{list}");
    assert_eq!(list[0]["position"], 300, "{list}");

    let (status, _) = book.call("DELETE", &path, None).await;
    assert_eq!(status, 204);
    assert_eq!(book.list().await, json!([list[0]]));
    assert_eq!(book.read().await["progress"]["position"], 300);
    let (status, _) = book.call("DELETE", &path, None).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edit_refuses_null_and_a_position_out_of_bounds(pool: PgPool) {
    let book = book(pool, "physical", PAGES).await;
    let entry = book.added(json!({ "position": 10 })).await;
    let path = book.entry_path(&entry);
    for (change, code) in [
        (json!({ "position": null }), "validation"),
        (json!({ "on": null }), "validation"),
        (json!({ "unit": "chapter" }), "validation"),
        (json!({ "position": 301 }), "progress_out_of_bounds"),
    ] {
        let (status, body) = book.call("PATCH", &path, Some(change.clone())).await;
        assert_eq!(
            (status, &body["code"]),
            (422, &json!(code)),
            "{change} -> {body}"
        );
    }
    assert_eq!(book.list().await, json!([entry]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn no_entry_write_changes_the_reading_status(pool: PgPool) {
    let book = book(pool, "physical", PAGES).await;
    let before = book.read().await;
    assert_eq!(book.reading_status().await, "reading");

    // The last page does not finish the book.
    let entry = book.added(json!({ "position": 300 })).await;
    let path = book.entry_path(&entry);
    let (status, _) = book
        .call("PATCH", &path, Some(json!({ "position": 1 })))
        .await;
    assert_eq!(status, 200);
    let (status, _) = book.call("DELETE", &path, None).await;
    assert_eq!(status, 204);

    assert_eq!(book.reading_status().await, "reading");
    assert_eq!(book.read().await, before);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn deleting_a_reading_removes_its_entries(pool: PgPool) {
    let book = book(pool.clone(), "physical", PAGES).await;
    book.added(json!({ "position": 10 })).await;
    let reading = format!("/me/library/items/{}/readings/{}", book.item, book.reading);

    let (status, _) = book.call("DELETE", &reading, None).await;
    assert_eq!(status, 204);

    let (status, _) = book.call("GET", &book.path(), None).await;
    assert_eq!(status, 404);
    // No route shows the entries of a Reading that is gone.
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM progress_entries")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

// ---- After an Admin correction -----------------------------------------------

/// A shared Edition, which an Admin corrects: read by Ann, 300 pages and 30
/// chapters.
async fn shared_book(pool: PgPool) -> Book {
    let edition = shared_edition(&pool, "9780140328721", "Matilda").await;
    sqlx::query("UPDATE editions SET page_count = 300, chapter_count = 30 WHERE id = $1")
        .bind(edition)
        .execute(&pool)
        .await
        .unwrap();
    let u = users(pool).await;
    let item = add_to_library(&u, &u.ann, &edition, "owned").await;
    let reading = create_reading(&u, &u.ann, &item, json!({})).await;
    Book {
        u,
        edition: edition.to_string(),
        item,
        reading,
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn old_entries_keep_their_unit_after_a_format_correction(pool: PgPool) {
    let book = shared_book(pool).await;
    let page = book.added(json!({ "position": 150 })).await;

    correct_edition(&book.u, &book.edition, json!({ "format": "ebook" })).await;

    assert_eq!(book.list().await, json!([page]));
    let path = book.entry_path(&page);
    // Still a page: checked against the page count, not the chapter count.
    let (status, edited) = book
        .call("PATCH", &path, Some(json!({ "position": 270 })))
        .await;
    assert_eq!(status, 200, "{edited}");
    assert_eq!(
        (&edited["unit"], &edited["percent"]),
        (&json!("page"), &json!(90))
    );
    let chapter = book.added(json!({ "position": 4 })).await;
    assert_eq!(
        (&chapter["unit"], &chapter["percent"]),
        (&json!("chapter"), &json!(10))
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_length_corrected_below_an_entry_caps_the_percentage(pool: PgPool) {
    let book = shared_book(pool).await;
    book.added(json!({ "position": 200 })).await;

    correct_edition(&book.u, &book.edition, json!({ "page_count": 100 })).await;

    let list = book.list().await;
    assert_eq!(
        (&list[0]["position"], &list[0]["percent"]),
        (&json!(200), &json!(100))
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edit_of_the_date_keeps_a_position_past_a_corrected_length(pool: PgPool) {
    let book = shared_book(pool).await;
    let entry = book.added(json!({ "position": 200 })).await;

    correct_edition(&book.u, &book.edition, json!({ "page_count": 100 })).await;

    let path = book.entry_path(&entry);
    let (status, edited) = book
        .call("PATCH", &path, Some(json!({ "on": "2026-01-06" })))
        .await;
    assert_eq!(status, 200, "{edited}");
    assert_eq!(edited["position"], 200);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_duration_corrected_below_the_remaining_time_shows_zero(pool: PgPool) {
    let book = book(pool, "audio", [None, None, Some(100)]).await;
    book.added(json!({ "position": 80 })).await;

    correct_edition(&book.u, &book.edition, json!({ "duration_minutes": 50 })).await;

    assert_eq!(book.list().await[0]["percent"], 0);
    assert_eq!(book.read().await["progress"]["percent"], 0);
}

// ---- Who may call --------------------------------------------------------------

/// Every Progress endpoint, against this Reading and entry.
fn calls(base: &str, entry: &str) -> [(&'static str, String, Option<Value>); 4] {
    let one = format!("{base}/{entry}");
    [
        ("GET", base.to_string(), None),
        ("POST", base.to_string(), Some(json!({ "position": 1 }))),
        ("PATCH", one.clone(), Some(json!({ "position": 2 }))),
        ("DELETE", one, None),
    ]
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn progress_requires_login(pool: PgPool) {
    let book = book(pool, "physical", PAGES).await;
    let entry = book.added(json!({ "position": 10 })).await;
    for (method, path, body) in calls(&book.path(), entry["id"].as_str().unwrap()) {
        let (status, _) = api(&book.u.app, method, &path, None, body).await;
        assert_eq!(status, 401, "{method} {path}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn another_users_reading_answers_404(pool: PgPool) {
    let book = book(pool, "physical", PAGES).await;
    let entry = book.added(json!({ "position": 10 })).await;
    for bearer in [&book.u.bob, &book.u.admin] {
        for (method, path, body) in calls(&book.path(), entry["id"].as_str().unwrap()) {
            let (status, got) = api(&book.u.app, method, &path, Some(bearer), body).await;
            assert_eq!(status, 404, "{method} {path} -> {got}");
        }
    }
    assert_eq!(book.list().await, json!([entry]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reading_or_entry_reached_through_the_wrong_parent_is_a_404(pool: PgPool) {
    let book = book(pool.clone(), "physical", PAGES).await;
    let entry = book.added(json!({ "position": 10 })).await;
    let id = entry["id"].as_str().unwrap();
    let second = shared_edition(&pool, "9780140328721", "Matilda").await;
    let (status, other) = book
        .call(
            "POST",
            "/me/library/items",
            Some(json!({ "edition_id": second.to_string(), "ownership": "wishlist" })),
        )
        .await;
    assert_eq!(status, 201, "{other}");
    let other_item = other["id"].as_str().unwrap();
    let other_reading = create_reading(&book.u, &book.u.ann, &book.item, json!({})).await;

    // Ann's Reading, under another of her items.
    for (method, path, body) in calls(&entries(other_item, &book.reading), id) {
        let (status, got) = book.call(method, &path, body).await;
        assert_eq!(status, 404, "{method} {path} -> {got}");
    }
    // Ann's entry, under another of her Readings.
    let path = format!("{}/{id}", entries(&book.item, &other_reading));
    for (method, body) in [("PATCH", Some(json!({ "position": 2 }))), ("DELETE", None)] {
        let (status, got) = book.call(method, &path, body).await;
        assert_eq!(status, 404, "{method} {path} -> {got}");
    }
    assert_eq!(book.list().await, json!([entry]));
}

async fn viewed(
    u: &Users,
    bearer: Option<&str>,
    library: &str,
    item: &str,
    reading: &str,
) -> (u16, Value) {
    let path = format!("/libraries/{library}/items/{item}/readings/{reading}/progress");
    api(&u.app, "GET", &path, bearer, None).await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn every_member_reads_a_readings_entries_as_its_owner_does(pool: PgPool) {
    let u = users(pool).await;
    u.app.clock.set(datetime!(2026-03-10 12:00 UTC));
    let item = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let reading = create_reading(&u, &u.ann, &item, json!({ "started_on": "2026-03-01" })).await;
    let library = library_id(&u, &u.ann).await;
    assert_eq!(
        viewed(&u, Some(&u.bob), &library, &item, &reading).await,
        (200, json!([]))
    );
    log_progress(&u, &u.ann, &item, &reading, 30, "2026-03-05").await;
    log_progress(&u, &u.ann, &item, &reading, 10, "2026-03-02").await;

    let (status, own) = api(&u.app, "GET", &entries(&item, &reading), Some(&u.ann), None).await;
    assert_eq!(status, 200, "{own}");
    assert_eq!(own[0]["position"], 30);
    assert_eq!(own[1]["position"], 10);
    for viewer in [&u.bob, &u.admin, &u.ann] {
        assert_eq!(
            viewed(&u, Some(viewer), &library, &item, &reading).await,
            (200, own.clone())
        );
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn viewed_entries_need_a_login_and_a_reading_of_that_item_and_library(pool: PgPool) {
    let u = users(pool).await;
    let item = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let other = add_new_to_library(&u, &u.ann, "9780306406157", "owned").await;
    let reading = create_reading(&u, &u.ann, &item, json!({})).await;
    let library = library_id(&u, &u.ann).await;
    let bobs = library_id(&u, &u.bob).await;
    let unknown = uuid::Uuid::now_v7().to_string();

    assert_eq!(viewed(&u, None, &library, &item, &reading).await.0, 401);
    for (library, item, reading) in [
        (&bobs, &item, &reading),
        (&unknown, &item, &reading),
        (&library, &other, &reading),
        (&library, &item, &unknown),
    ] {
        let (status, problem) = viewed(&u, Some(&u.bob), library, item, reading).await;
        assert_eq!(status, 404, "{problem}");
    }
}
