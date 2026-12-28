//! Series seeded from the Open Library Work when a scan creates the shared
//! Edition. The editions, Works and series documents are captured ones
//! (openlibrary.org, 2026-12-23), trimmed of bulky fields.

use super::*;
use uuid::Uuid;

/// The French "A Court of Silver Flames": tome 5 to Open Library, "T4" in print.
const FLAMES: &str = "9782732498775";
const FLAMES_EDITION: &str =
    include_str!("../fixtures/open_library/edition_un_palais_de_flammes_d_argent.json");
const FLAMES_WORK: &str =
    include_str!("../fixtures/open_library/work_a_court_of_silver_flames.json");
const ACOTAR_SERIES: &str =
    include_str!("../fixtures/open_library/series_a_court_of_thorns_and_roses.json");

async fn mount_json(app: &TestApp, at: &str, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(format!("/openlibrary/{at}.json")))
        .respond_with(response)
        .mount(&app.mock)
        .await;
}

async fn mount_author(app: &TestApp, id: &str, name: &str) {
    let body = json!({ "name": name }).to_string();
    mount_json(app, &format!("authors/{id}"), json_response(&body)).await;
}

/// The French ACOSF without its series document, which each test mounts.
async fn mount_flames(app: &TestApp) {
    let edition = json_response(FLAMES_EDITION);
    mount_json(app, &format!("isbn/{FLAMES}"), edition).await;
    mount_json(app, "works/OL21703979W", json_response(FLAMES_WORK)).await;
    mount_author(app, "OL7115219A", "Sarah J. Maas").await;
}

async fn mount_acotar_series(app: &TestApp, response: ResponseTemplate) {
    mount_json(app, "series/OL327003L", response).await;
}

/// The ids and keys that are not on the wire.
async fn series_rows(pool: &PgPool) -> Vec<(String, Option<String>)> {
    sqlx::query_as("SELECT name, ol_series_key FROM series ORDER BY name")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_scan_creates_the_series_the_work_names(pool: PgPool) {
    let u = users(pool.clone()).await;
    mount_flames(&u.app).await;
    mount_acotar_series(&u.app, json_response(ACOTAR_SERIES)).await;

    let edition = scan(&u, &u.ann, FLAMES).await;

    let id = &edition["series"][0]["series_id"];
    assert_eq!(
        edition["series"],
        json!([{
            "series_id": id, "name": "A Court of Thorns and Roses",
            "position": 5.0, "label": null,
        }])
    );
    assert_eq!(
        series_rows(&pool).await,
        [(
            "A Court of Thorns and Roses".to_string(),
            Some("OL327003L".to_string())
        )]
    );
    let added_by_ann: bool = sqlx::query_scalar(
        "SELECT u.email = 'ann@example.com' FROM edition_series m JOIN users u ON u.id = m.added_by",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(added_by_ann);
}

/// A Series Shelf already has under Open Library's key, under its own name.
pub(super) async fn known_series(pool: &PgPool, name: &str, ol_key: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO series (id, name, ol_series_key, created_at, updated_at)
         VALUES ($1, $2, $3, now(), now())",
    )
    .bind(id)
    .bind(name)
    .bind(ol_key)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn membership_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM edition_series")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_known_series_key_is_reused_without_asking_for_its_name(pool: PgPool) {
    let u = users(pool.clone()).await;
    let acotar = known_series(&pool, "ACOTAR", "OL327003L").await;
    mount_flames(&u.app).await;

    let edition = scan(&u, &u.ann, FLAMES).await;

    assert_eq!(
        edition["series"],
        json!([{ "series_id": acotar, "name": "ACOTAR", "position": 5.0, "label": null }])
    );
    assert_eq!(requests_to(&u.app, "/openlibrary/series").await, 0);
    assert_eq!(series_rows(&pool).await.len(), 1);
}

/// Mounts a captured edition and its Work, scans it and answers its one
/// membership as (name, position, label).
async fn membership_of(pool: PgPool, book: [&str; 5]) -> (Value, Value, Value) {
    let [isbn, edition, work_key, work, series] = book;
    let u = users(pool).await;
    let app = &u.app;
    mount_json(app, &format!("isbn/{isbn}"), json_response(edition)).await;
    mount_json(app, &format!("works/{work_key}"), json_response(work)).await;
    let key = serde_json::from_str::<Value>(series).unwrap()["type"]["key"].clone();
    let key = key.as_str().unwrap().trim_start_matches('/').to_string();
    mount_json(app, &key, json_response(series)).await;

    let edition = scan(&u, &u.ann, isbn).await;
    assert_eq!(edition["series"].as_array().unwrap().len(), 1, "{edition}");
    let m = &edition["series"][0];
    (m["name"].clone(), m["position"].clone(), m["label"].clone())
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_list_of_positions_is_kept_as_the_label_only(pool: PgPool) {
    let untamed = [
        "9781419718694",
        include_str!("../fixtures/open_library/edition_untamed.json"),
        "OL20109585W",
        include_str!("../fixtures/open_library/work_untamed.json"),
        include_str!("../fixtures/open_library/series_splintered.json"),
    ];
    assert_eq!(
        membership_of(pool, untamed).await,
        (json!("Splintered"), json!(null), json!("1.5, 3.5"))
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_decimal_position_is_the_series_position(pool: PgPool) {
    let spectacular = [
        "9781250893444",
        include_str!("../fixtures/open_library/edition_caraval_3_5.json"),
        "OL37830197W",
        include_str!("../fixtures/open_library/work_caraval_3_5.json"),
        include_str!("../fixtures/open_library/series_caraval.json"),
    ];
    assert_eq!(
        membership_of(pool, spectacular).await,
        (json!("Caraval"), json!(3.5), json!(null))
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_failed_series_fetch_still_saves_the_edition(pool: PgPool) {
    let u = users(pool.clone()).await;
    mount_flames(&u.app).await;
    mount_acotar_series(&u.app, ResponseTemplate::new(500)).await;

    let edition = scan(&u, &u.ann, FLAMES).await;

    assert_eq!(edition["series"], json!([]));
    assert_eq!(author_names(&edition), json!(["Sarah J. Maas"]));
    assert_eq!(series_rows(&pool).await, []);
}

/// The deadline is under the provider's own timeout, so only the series budget
/// can save the scan. A Series already in Shelf is seeded all the same.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_late_series_fetch_still_saves_the_edition_within_the_deadline(pool: PgPool) {
    let mut u = users(pool.clone()).await;
    u.app = u.app.with_lookup_deadline(Duration::from_secs(3));
    let known = known_series(&pool, "Prythian", "OL1L").await;
    let work = json!({
        "authors": [{ "author": { "key": "/authors/OL7115219A" } }],
        "series": [
            { "series": { "key": "/series/OL327003L" }, "position": "5" },
            { "series": { "key": "/series/OL1L" }, "position": "2" },
        ],
    });
    let response = json_response(&work.to_string());
    Mock::given(method("GET"))
        .and(path("/openlibrary/works/OL21703979W.json"))
        .respond_with(response)
        .with_priority(1)
        .mount(&u.app.mock)
        .await;
    mount_flames(&u.app).await;
    let slow = json_response(ACOTAR_SERIES).set_delay(Duration::from_secs(30));
    mount_acotar_series(&u.app, slow).await;

    let started = Instant::now();
    let edition = scan(&u, &u.ann, FLAMES).await;

    assert!(
        started.elapsed() < Duration::from_secs(6),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(author_names(&edition), json!(["Sarah J. Maas"]));
    assert_eq!(
        edition["series"],
        json!([{ "series_id": known, "name": "Prythian", "position": 2.0, "label": null }])
    );
    assert_eq!(series_rows(&pool).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_retry_still_knows_the_works_series(pool: PgPool) {
    let mut u = users(pool).await;
    u.app = u.app.with_lookup_deadline(Duration::from_secs(3));
    let slow = json_response(r#"{"name":"Sarah J. Maas"}"#).set_delay(Duration::from_secs(30));
    Mock::given(method("GET"))
        .and(path("/openlibrary/authors/OL7115219A.json"))
        .respond_with(slow)
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&u.app.mock)
        .await;
    mount_flames(&u.app).await;
    mount_acotar_series(&u.app, json_response(ACOTAR_SERIES)).await;

    let (_, body) = lookup(&u.app, Some(&u.ann), FLAMES).await;
    assert_eq!(body["status"], "unavailable");
    let edition = scan(&u, &u.ann, FLAMES).await;

    assert_eq!(edition["series"][0]["position"], 5.0);
    assert_eq!(requests_to(&u.app, "/openlibrary/works").await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_later_scan_never_touches_the_curated_memberships(pool: PgPool) {
    let u = users(pool.clone()).await;
    mount_flames(&u.app).await;
    mount_acotar_series(&u.app, json_response(ACOTAR_SERIES)).await;
    let edition = scan(&u, &u.ann, FLAMES).await;
    let id = edition["series"][0]["series_id"].as_str().unwrap();
    let membership = format!("/editions/{}/series/{id}", edition["id"].as_str().unwrap());

    let body = json!({ "position": 4, "label": "T4" });
    let (status, curated) = api(&u.app, "PUT", &membership, Some(&u.bob), Some(body)).await;
    assert_eq!(status, 200, "{curated}");
    let again = scan(&u, &u.ann, FLAMES).await;
    assert_eq!(again["series"], curated["series"]);

    let (status, _) = api(&u.app, "DELETE", &membership, Some(&u.bob), None).await;
    assert_eq!(status, 204);
    let again = scan(&u, &u.ann, FLAMES).await;
    assert_eq!(again["series"], json!([]));
    assert_eq!(membership_count(&pool).await, 0);
}

/// Another instance saves the Edition, and someone curates it, while this scan
/// is still asking: the row that is there wins and nothing is seeded.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_scan_that_loses_the_insert_race_seeds_nothing(pool: PgPool) {
    let u = users(pool.clone()).await;
    mount_flames(&u.app).await;
    let slow = json_response(ACOTAR_SERIES).set_delay(Duration::from_secs(1));
    mount_acotar_series(&u.app, slow).await;

    let winner = async {
        while requests_to(&u.app, "/openlibrary/series").await == 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let edition = shared_edition(&pool, FLAMES, "Already there").await;
        let curated = known_series(&pool, "Mine", "OL2L").await;
        let path = format!("/editions/{edition}/series/{curated}");
        let body = json!({ "position": 1 });
        api(&u.app, "PUT", &path, Some(&u.bob), Some(body)).await.1
    };
    let (found, curated) = tokio::join!(scan(&u, &u.ann, FLAMES), winner);

    assert_eq!(found["id"], curated["id"]);
    assert_eq!(found["series"], curated["series"]);
    assert_eq!(membership_count(&pool).await, 1);
    assert_eq!(
        series_rows(&pool).await,
        [("Mine".to_string(), Some("OL2L".to_string()))]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn confirming_a_google_candidate_seeds_no_series(pool: PgPool) {
    let u = users(pool.clone()).await;
    mount_isbn_status(&u.app, FOX, 404).await;
    let mut volumes: Value = serde_json::from_str(GOOGLE_FIXTURE).unwrap();
    volumes["items"][0]["volumeInfo"]["seriesInfo"] = json!({ "bookDisplayNumber": "1" });
    mount_google(&u.app, google_response(&volumes.to_string(), "max-age=60")).await;
    let (_, body) = lookup(&u.app, Some(&u.ann), FOX).await;
    assert_eq!(body["status"], "candidate", "{body}");

    let (status, edition) = confirm(&u.app, Some(&u.ann), FOX).await;

    assert_eq!(status, 200, "{edition}");
    assert_eq!(edition["series"], json!([]));
    assert_eq!(series_rows(&pool).await, []);
}

/// A Work of Sarah J. Maas in these series, in this order, mounted over the
/// captured one.
async fn mount_work_in(app: &TestApp, series: &[(&str, &str)]) {
    let series: Vec<Value> = series
        .iter()
        .map(|(key, position)| {
            json!({ "series": { "key": format!("/series/{key}") }, "position": position })
        })
        .collect();
    let work = json!({
        "authors": [{ "author": { "key": "/authors/OL7115219A" } }],
        "series": series,
    });
    Mock::given(method("GET"))
        .and(path("/openlibrary/works/OL21703979W.json"))
        .respond_with(json_response(&work.to_string()))
        .with_priority(1)
        .mount(&app.mock)
        .await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_long_position_is_cut_to_a_label(pool: PgPool) {
    let u = users(pool.clone()).await;
    known_series(&pool, "Known", "OL1L").await;
    let printed = format!("{} {}", "é".repeat(49), "é".repeat(9));
    mount_work_in(&u.app, &[("OL1L", &printed)]).await;
    mount_flames(&u.app).await;

    let edition = scan(&u, &u.ann, FLAMES).await;

    assert_eq!(edition["series"][0]["label"], json!("é".repeat(49)));
    assert_eq!(edition["series"][0]["position"], json!(null));
}

/// What a provider says is kept without its NULs and cut to what Shelf holds.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn odd_provider_text_never_fails_a_scan(pool: PgPool) {
    let u = users(pool.clone()).await;
    let long = "é".repeat(600);
    let mut book: Value = serde_json::from_str(FLAMES_EDITION).unwrap();
    book["title"] = json!("Fla\0mes");
    mount_json(
        &u.app,
        &format!("isbn/{FLAMES}"),
        json_response(&book.to_string()),
    )
    .await;
    mount_work_in(
        &u.app,
        &[("OL327003L", "1\0-4"), ("OL2L", "1"), ("OL3L", "2")],
    )
    .await;
    mount_author(&u.app, "OL7115219A", &format!("\0{long}")).await;
    for (key, name) in [
        ("OL327003L", "A\0cotar"),
        ("OL2L", long.as_str()),
        ("OL3L", "\0"),
    ] {
        let body = json!({ "name": name }).to_string();
        mount_json(&u.app, &format!("series/{key}"), json_response(&body)).await;
    }

    let edition = scan(&u, &u.ann, FLAMES).await;

    assert_eq!(edition["title"], "Flames");
    assert_eq!(author_names(&edition), json!(["é".repeat(500)]));
    let kept: Vec<_> = edition["series"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["name"].clone(), m["label"].clone()))
        .collect();
    assert_eq!(
        kept,
        [
            (json!("Acotar"), json!("1-4")),
            (json!("é".repeat(500)), json!(null)),
        ]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn odd_google_text_never_fails_a_confirm(pool: PgPool) {
    let u = users(pool.clone()).await;
    mount_isbn_status(&u.app, FOX, 404).await;
    let mut volumes: Value = serde_json::from_str(GOOGLE_FIXTURE).unwrap();
    let info = &mut volumes["items"][0]["volumeInfo"];
    info["title"] = json!("F\0ox");
    info["authors"] = json!(["\0", "é".repeat(600)]);
    mount_google(&u.app, google_response(&volumes.to_string(), "max-age=60")).await;
    let (_, body) = lookup(&u.app, Some(&u.ann), FOX).await;
    assert_eq!(body["status"], "candidate", "{body}");

    let (status, edition) = confirm(&u.app, Some(&u.ann), FOX).await;

    assert_eq!(status, 200, "{edition}");
    assert_eq!(edition["title"], "Fox");
    assert_eq!(author_names(&edition), json!(["é".repeat(500)]));
}

async fn for_update(tx: &mut sqlx::PgConnection, series: Uuid) {
    sqlx::query("SELECT id FROM series WHERE id = $1 FOR UPDATE")
        .bind(series)
        .execute(tx)
        .await
        .unwrap();
}

/// A merge locks its two Series in id order; a seed must do the same, in
/// whatever order the Work lists them.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_scan_and_a_merge_of_its_series_never_deadlock(pool: PgPool) {
    let u = users(pool.clone()).await;
    let low = known_series(&pool, "Low", "OL1L").await;
    let high = known_series(&pool, "High", "OL2L").await;
    mount_work_in(&u.app, &[("OL2L", "1"), ("OL1L", "2")]).await;
    mount_flames(&u.app).await;

    let mut merge = pool.begin().await.unwrap();
    for_update(&mut merge, low).await;
    let merging = async {
        until_blocked(&pool, "the scan").await;
        for_update(&mut merge, high).await;
        merge.commit().await.unwrap();
    };
    let (edition, ()) = tokio::join!(scan(&u, &u.ann, FLAMES), merging);

    assert_eq!(edition["series"].as_array().unwrap().len(), 2, "{edition}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_seed_follows_its_key_to_the_series_merged_into(pool: PgPool) {
    let u = users(pool.clone()).await;
    let survivor = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO series (id, name, created_at, updated_at) VALUES ($1, 'Kept', now(), now())",
    )
    .bind(survivor)
    .execute(&pool)
    .await
    .unwrap();
    let gone = known_series(&pool, "Gone", "OL327003L").await;
    mount_flames(&u.app).await;

    let mut merge = pool.begin().await.unwrap();
    for_update(&mut merge, survivor).await;
    for_update(&mut merge, gone).await;
    let merging = async {
        until_blocked(&pool, "the scan").await;
        sqlx::query("DELETE FROM series WHERE id = $1")
            .bind(gone)
            .execute(&mut *merge)
            .await
            .unwrap();
        sqlx::query("UPDATE series SET ol_series_key = 'OL327003L' WHERE id = $1")
            .bind(survivor)
            .execute(&mut *merge)
            .await
            .unwrap();
        merge.commit().await.unwrap();
    };
    let (edition, ()) = tokio::join!(scan(&u, &u.ann, FLAMES), merging);

    assert_eq!(
        edition["series"][0]["series_id"],
        json!(survivor),
        "{edition}"
    );
}

// ---- After a merge -----------------------------------------------------------

/// Merges `from` into `into`, as the Admin.
async fn merge(u: &Users, from: Uuid, into: Uuid) {
    let path = format!("/series/{from}/merge");
    let body = json!({ "into": into });
    let (status, body) = api(&u.app, "POST", &path, Some(&u.admin), Some(body)).await;
    assert_eq!(status, 200, "{body}");
}

/// Scans the French ACOSF and returns the names of the Series it is in.
async fn series_of_flames(u: &Users) -> Vec<Value> {
    mount_flames(&u.app).await;
    let edition = scan(u, &u.ann, FLAMES).await;
    let memberships = edition["series"].as_array().unwrap();
    memberships.iter().map(|m| m["name"].clone()).collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_key_dropped_by_a_merge_finds_the_survivor_without_asking_for_a_name(pool: PgPool) {
    let u = users(pool.clone()).await;
    let kept = known_series(&pool, "Kept", "OL1L").await;
    let gone = known_series(&pool, "Gone", "OL327003L").await;
    merge(&u, gone, kept).await;
    mount_acotar_series(&u.app, json_response(ACOTAR_SERIES)).await;

    assert_eq!(series_of_flames(&u).await, ["Kept"]);

    assert_eq!(requests_to(&u.app, "/openlibrary/series").await, 0);
    assert_eq!(
        series_rows(&pool).await,
        [("Kept".to_string(), Some("OL1L".to_string()))]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_dropped_key_follows_the_survivors_own_merge(pool: PgPool) {
    let u = users(pool.clone()).await;
    let first = known_series(&pool, "First", "OL327003L").await;
    let second = known_series(&pool, "Second", "OL2L").await;
    let last = known_series(&pool, "Last", "OL3L").await;
    merge(&u, first, second).await;
    merge(&u, second, last).await;

    assert_eq!(series_of_flames(&u).await, ["Last"]);
}

/// The release before this one knows no dropped keys: while a deploy overlaps,
/// it can give one to a new Series.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_series_that_has_the_key_wins_over_the_one_it_was_dropped_for(pool: PgPool) {
    let u = users(pool.clone()).await;
    let kept = known_series(&pool, "Kept", "OL1L").await;
    let gone = known_series(&pool, "Gone", "OL327003L").await;
    merge(&u, gone, kept).await;
    known_series(&pool, "Back", "OL327003L").await;

    assert_eq!(series_of_flames(&u).await, ["Back"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_duplicate_series_that_came_back_merges_again(pool: PgPool) {
    let u = users(pool.clone()).await;
    let kept = known_series(&pool, "Kept", "OL1L").await;
    let gone = known_series(&pool, "Gone", "OL327003L").await;
    merge(&u, gone, kept).await;
    let back = known_series(&pool, "Back", "OL327003L").await;
    merge(&u, back, kept).await;

    assert_eq!(series_of_flames(&u).await, ["Kept"]);
}

/// Merged elsewhere, the key goes with the Series that had it, and leaves the
/// one it was dropped for.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_duplicate_series_that_came_back_takes_its_key_where_it_is_merged(pool: PgPool) {
    let u = users(pool.clone()).await;
    let kept = known_series(&pool, "Kept", "OL1L").await;
    let gone = known_series(&pool, "Gone", "OL327003L").await;
    merge(&u, gone, kept).await;
    let back = known_series(&pool, "Back", "OL327003L").await;
    let other = known_series(&pool, "Other", "OL2L").await;
    merge(&u, back, other).await;

    assert_eq!(series_of_flames(&u).await, ["Other"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_deleted_survivors_dropped_keys_are_forgotten(pool: PgPool) {
    let u = users(pool.clone()).await;
    let kept = known_series(&pool, "Kept", "OL1L").await;
    let gone = known_series(&pool, "Gone", "OL327003L").await;
    merge(&u, gone, kept).await;
    let path = format!("/series/{kept}");
    let (status, _) = api(&u.app, "DELETE", &path, Some(&u.admin), None).await;
    assert_eq!(status, 204);
    mount_acotar_series(&u.app, json_response(ACOTAR_SERIES)).await;

    assert_eq!(series_of_flames(&u).await, ["A Court of Thorns and Roses"]);
}

/// As in a merge, the place in the survivor wins, in whatever order the Work
/// lists the two.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_work_in_both_merged_series_takes_its_place_in_the_survivor(pool: PgPool) {
    let u = users(pool.clone()).await;
    let kept = known_series(&pool, "Kept", "OL1L").await;
    let gone = known_series(&pool, "Gone", "OL2L").await;
    merge(&u, gone, kept).await;
    mount_work_in(&u.app, &[("OL1L", "1"), ("OL2L", "2")]).await;
    mount_flames(&u.app).await;

    let edition = scan(&u, &u.ann, FLAMES).await;

    assert_eq!(
        edition["series"],
        json!([{ "series_id": kept, "name": "Kept", "position": 1.0, "label": null }])
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_seed_follows_a_key_the_merge_it_waited_for_drops(pool: PgPool) {
    let u = users(pool.clone()).await;
    let kept = known_series(&pool, "Kept", "OL1L").await;
    let gone = known_series(&pool, "Gone", "OL327003L").await;
    mount_flames(&u.app).await;

    let mut merge = pool.begin().await.unwrap();
    for_update(&mut merge, kept).await;
    for_update(&mut merge, gone).await;
    let merging = async {
        until_blocked(&pool, "the scan").await;
        for sql in [
            "DELETE FROM series WHERE ol_series_key = 'OL327003L'",
            "INSERT INTO series_former_keys (ol_series_key, series_id)
             SELECT 'OL327003L', id FROM series",
        ] {
            sqlx::query(sql).execute(&mut *merge).await.unwrap();
        }
        merge.commit().await.unwrap();
    };
    let (edition, ()) = tokio::join!(scan(&u, &u.ann, FLAMES), merging);

    assert_eq!(edition["series"][0]["series_id"], json!(kept), "{edition}");
}
