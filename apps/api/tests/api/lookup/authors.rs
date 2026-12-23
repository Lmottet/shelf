//! Which Author a looked-up name is: by Open Library id, then Wikidata id, then
//! name. The Work and Sarah J. Maas's author document are the captured ones
//! (openlibrary.org, 2026-12-21).

use super::open_library::{
    ACOTAR_WORK_FIXTURE, EDITION_AUTHORS, PALAIS, mount_acotar_work, mount_palais_edition,
};
use super::*;
use uuid::Uuid;

const MAAS_OL: &str = "OL7115219A";
const MAAS_WIKIDATA: &str = "Q20640708";

/// Name, Open Library id, Wikidata id.
type Row = (Uuid, String, Option<String>, Option<String>);

/// An Author already in the catalogue, `age` days old.
async fn author(
    pool: &PgPool,
    name: &str,
    ol: Option<&str>,
    wikidata: Option<&str>,
    age: i32,
) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO authors (id, name, ol_author_id, wikidata_id, created_at, updated_at)
         VALUES ($1, $2, $3, $4, now() - make_interval(days => $5), now())",
    )
    .bind(id)
    .bind(name)
    .bind(ol)
    .bind(wikidata)
    .bind(age)
    .execute(pool)
    .await
    .unwrap();
    id
}

/// The ids are not on the wire, so read them where they are kept.
async fn rows(pool: &PgPool) -> Vec<Row> {
    sqlx::query_as("SELECT id, name, ol_author_id, wikidata_id FROM authors ORDER BY created_at")
        .fetch_all(pool)
        .await
        .unwrap()
}

fn owned(id: Uuid, name: &str, ol: Option<&str>, wikidata: Option<&str>) -> Row {
    (
        id,
        name.into(),
        ol.map(Into::into),
        wikidata.map(Into::into),
    )
}

/// Scans the French ACOTAR, whose Work names Sarah J. Maas, and returns the
/// Edition's Authors.
async fn scan_maas(u: &Users) -> Value {
    mount_palais_edition(&u.app).await;
    mount_acotar_work(&u.app, json_response(ACOTAR_WORK_FIXTURE)).await;
    let (status, body) = lookup(&u.app, Some(&u.ann), PALAIS).await;
    assert_eq!((status, &body["status"]), (200, &json!("found")), "{body}");
    body["edition"]["authors"].clone()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_new_author_carries_both_ids(pool: PgPool) {
    let u = users(pool.clone()).await;
    let authors = scan_maas(&u).await;
    let id = authors[0]["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(
        rows(&pool).await,
        [owned(
            id,
            "Sarah J. Maas",
            Some(MAAS_OL),
            Some(MAAS_WIKIDATA)
        )]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_open_library_id_wins_over_wikidata_and_name(pool: PgPool) {
    let u = users(pool.clone()).await;
    let namesake = author(&pool, "Sarah J. Maas", None, None, 3).await;
    let wikidata = author(&pool, "S. Maas", None, Some(MAAS_WIKIDATA), 2).await;
    let ol = author(&pool, "Maas, Sarah", Some(MAAS_OL), None, 1).await;

    let authors = scan_maas(&u).await;

    assert_eq!(authors, json!([{ "id": ol, "name": "Maas, Sarah" }]));
    // The Wikidata id is another Author's, so it stays theirs.
    assert_eq!(
        rows(&pool).await,
        [
            owned(namesake, "Sarah J. Maas", None, None),
            owned(wikidata, "S. Maas", None, Some(MAAS_WIKIDATA)),
            owned(ol, "Maas, Sarah", Some(MAAS_OL), None),
        ]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_wikidata_id_wins_over_the_name_and_fills_the_other_id(pool: PgPool) {
    let u = users(pool.clone()).await;
    let namesake = author(&pool, "Sarah J. Maas", None, None, 2).await;
    let wikidata = author(&pool, "S. Maas", None, Some(MAAS_WIKIDATA), 1).await;

    let authors = scan_maas(&u).await;

    assert_eq!(authors, json!([{ "id": wikidata, "name": "S. Maas" }]));
    assert_eq!(
        rows(&pool).await,
        [
            owned(namesake, "Sarah J. Maas", None, None),
            owned(wikidata, "S. Maas", Some(MAAS_OL), Some(MAAS_WIKIDATA)),
        ]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_name_match_ignores_case_and_accents_and_fills_both_ids(pool: PgPool) {
    let u = users(pool.clone()).await;
    let known = author(&pool, "SÁRAH j.  MAAS", None, None, 1).await;

    let authors = scan_maas(&u).await;

    assert_eq!(authors, json!([{ "id": known, "name": "SÁRAH j.  MAAS" }]));
    assert_eq!(
        rows(&pool).await,
        [owned(
            known,
            "SÁRAH j.  MAAS",
            Some(MAAS_OL),
            Some(MAAS_WIKIDATA)
        )]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_id_already_set_is_never_overwritten(pool: PgPool) {
    let u = users(pool.clone()).await;
    let known = author(&pool, "Sarah J. Maas", Some("OL1A"), Some(MAAS_WIKIDATA), 1).await;

    let authors = scan_maas(&u).await;

    assert_eq!(authors[0]["id"], json!(known));
    assert_eq!(
        rows(&pool).await,
        [owned(
            known,
            "Sarah J. Maas",
            Some("OL1A"),
            Some(MAAS_WIKIDATA)
        )]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_namesake_with_another_wikidata_id_is_someone_else(pool: PgPool) {
    let u = users(pool.clone()).await;
    let namesake = author(&pool, "Sarah J. Maas", None, Some("Q1"), 1).await;

    let authors = scan_maas(&u).await;

    assert_ne!(authors[0]["id"], json!(namesake));
    let rows = rows(&pool).await;
    assert_eq!(
        rows,
        [
            owned(namesake, "Sarah J. Maas", None, Some("Q1")),
            owned(
                rows[1].0,
                "Sarah J. Maas",
                Some(MAAS_OL),
                Some(MAAS_WIKIDATA)
            ),
        ]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_namesake_with_another_open_library_id_is_someone_else(pool: PgPool) {
    let u = users(pool.clone()).await;
    let namesake = author(&pool, "Sarah J. Maas", Some("OL1A"), None, 1).await;

    let authors = scan_maas(&u).await;

    assert_ne!(authors[0]["id"], json!(namesake));
    let rows = rows(&pool).await;
    assert_eq!(
        rows,
        [
            owned(namesake, "Sarah J. Maas", Some("OL1A"), None),
            owned(
                rows[1].0,
                "Sarah J. Maas",
                Some(MAAS_OL),
                Some(MAAS_WIKIDATA)
            ),
        ]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_fallback_authors_of_a_failing_work_carry_their_ids_too(pool: PgPool) {
    let u = users(pool.clone()).await;
    mount_palais_edition(&u.app).await;
    mount_acotar_work(&u.app, ResponseTemplate::new(500)).await;

    let (_, body) = lookup(&u.app, Some(&u.ann), PALAIS).await;

    assert_eq!(author_names(&body["edition"]), json!(EDITION_AUTHORS));
    let ids: Vec<_> = rows(&pool).await.into_iter().map(|r| (r.2, r.3)).collect();
    let ol = |id: &str| Some(id.to_string());
    assert_eq!(
        ids,
        [
            (ol(MAAS_OL), ol(MAAS_WIKIDATA)),
            (ol("OL6884154A"), None),
            (ol("OL7007818A"), None),
        ]
    );
}

/// Open Library often holds two records for one person.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn two_records_of_one_person_are_one_author_listed_once(pool: PgPool) {
    let u = users(pool.clone()).await;
    let work = json!({ "authors": [
        { "author": { "key": "/authors/OL7115219A" } },
        { "author": { "key": "/authors/OL6884154A" } },
    ] });
    Mock::given(method("GET"))
        .and(path("/openlibrary/authors/OL6884154A.json"))
        .respond_with(json_response(
            &json!({ "name": "Sarah Maas", "remote_ids": { "wikidata": MAAS_WIKIDATA } })
                .to_string(),
        ))
        .with_priority(1)
        .mount(&u.app.mock)
        .await;
    mount_palais_edition(&u.app).await;
    mount_acotar_work(&u.app, json_response(&work.to_string())).await;

    let (_, body) = lookup(&u.app, Some(&u.ann), PALAIS).await;

    assert_eq!(author_names(&body["edition"]), json!(["Sarah J. Maas"]));
    assert_eq!(rows(&pool).await.len(), 1);
}

/// `remote_ids` is free-form: whatever it holds, the author is still read.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unusable_wikidata_id_is_left_out_not_the_author(pool: PgPool) {
    let u = users(pool.clone()).await;
    for (id, remote_ids) in [
        ("OL7115219A", json!(null)),
        ("OL6884154A", json!({ "wikidata": 42 })),
        ("OL7007818A", json!({ "wikidata": "not-an-id" })),
    ] {
        Mock::given(method("GET"))
            .and(path(format!("/openlibrary/authors/{id}.json")))
            .respond_with(json_response(
                &json!({ "name": id, "remote_ids": remote_ids }).to_string(),
            ))
            .with_priority(1)
            .mount(&u.app.mock)
            .await;
    }
    mount_palais_edition(&u.app).await;
    mount_acotar_work(&u.app, ResponseTemplate::new(500)).await;

    let (_, body) = lookup(&u.app, Some(&u.ann), PALAIS).await;

    assert_eq!(
        author_names(&body["edition"]),
        json!(["OL7115219A", "OL6884154A", "OL7007818A"])
    );
    assert!(rows(&pool).await.iter().all(|r| r.3.is_none()));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_second_lookup_leaves_a_corrected_editions_authors_alone(pool: PgPool) {
    let u = users(pool.clone()).await;
    mount_palais_edition(&u.app).await;
    mount_acotar_work(&u.app, json_response(ACOTAR_WORK_FIXTURE)).await;
    let (_, body) = lookup(&u.app, Some(&u.ann), PALAIS).await;
    let path = format!("/editions/{}", body["edition"]["id"].as_str().unwrap());
    let fix = json!({ "authors": [{ "name": "Someone Else" }] });
    let (status, fixed) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(fix)).await;
    assert_eq!(status, 200, "{fixed}");

    let (_, again) = lookup(&u.app, Some(&u.bob), PALAIS).await;

    assert_eq!(again["edition"]["authors"], fixed["authors"]);
}

/// Google knows names only, and what it shows before the User confirms is
/// still plain names.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_confirmed_google_candidate_joins_its_authors_by_name(pool: PgPool) {
    let u = users(pool.clone()).await;
    let known = author(&pool, "ROALD DÁHL", Some("OL34184A"), None, 1).await;
    mount_isbn_status(&u.app, FOX, 404).await;
    mount_google(&u.app, google_response(GOOGLE_FIXTURE, "max-age=60")).await;

    let (_, shown) = lookup(&u.app, Some(&u.ann), FOX).await;
    assert_eq!(
        shown["candidate"]["authors"],
        json!(["Roald Dahl"]),
        "{shown}"
    );
    let (status, saved) = confirm(&u.app, Some(&u.ann), FOX).await;

    assert_eq!(status, 200, "{saved}");
    assert_eq!(
        saved["authors"],
        json!([{ "id": known, "name": "ROALD DÁHL" }])
    );
    assert_eq!(
        rows(&pool).await,
        [owned(known, "ROALD DÁHL", Some("OL34184A"), None)]
    );
}
