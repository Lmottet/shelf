//! The BnF, asked for French ISBNs next to Open Library. Fixtures are
//! captured; see `fixtures/bnf/README.md`.

use super::open_library::{ACOTAR_WORK_FIXTURE, PALAIS, mount_acotar_work, mount_palais_edition};
use super::*;

/// The French "Harry Potter and the Philosopher's Stone", with its translator.
const POTTER: &str = "9782070643028";
const POTTER_RECORD: &str = include_str!("../fixtures/bnf/translator.xml");

fn bnf_response(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.as_bytes().to_vec(), "text/xml")
}

/// What the BnF answers when asked for `isbn`.
async fn mount_bnf(app: &TestApp, isbn: &str, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/bnf/SRU"))
        .and(query_param("version", "1.2"))
        .and(query_param("operation", "searchRetrieve"))
        .and(query_param("recordSchema", "unimarcXchange"))
        .and(query_param("maximumRecords", "10"))
        .and(query_param(
            "query",
            format!("bib.fuzzyISBN adj \"{isbn}\""),
        ))
        .respond_with(response)
        .mount(&app.mock)
        .await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_book_only_the_bnf_knows_is_saved_at_once(pool: PgPool) {
    let w = users(pool.clone()).await;
    // Late enough tonight that it is already tomorrow in Paris.
    let today = w.app.clock.now().date();
    w.app
        .clock
        .set(today.with_time(time::macros::time!(23:30)).assume_utc());
    mount_isbn_status(&w.app, POTTER, 404).await;
    mount_bnf(&w.app, POTTER, bnf_response(POTTER_RECORD)).await;

    let (status, body) = lookup(&w.app, Some(&w.ann), POTTER).await;

    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "found", "{body}");
    assert_eq!(body["source"], "bnf");
    let ed = &body["edition"];
    assert_eq!(ed["title"], "Harry Potter à l'école des sorciers");
    assert_eq!(author_names(ed), json!(["J. K. Rowling"]));
    assert_eq!(ed["page_count"], 322);
    assert_eq!(ed["publication_year"], 2011);
    assert_eq!(ed["language"], "fre");
    assert_eq!(ed["cover_url"], Value::Null);
    assert_eq!(ed["format"], "physical");
    assert_eq!(ed["series"], json!([]));
    let in_paris = today.next_day().unwrap().to_string();
    assert_eq!(ed["bnf_retrieved_on"], in_paris);
    assert_eq!(requests_to(&w.app, "/books/").await, 0);
    assert_eq!(edition_count(&pool).await, 1);
}

/// Scans a book Open Library answers 404 about and the BnF has `record` of.
async fn scan_bnf_only(w: &Users, isbn: &str, record: &str) -> Value {
    mount_isbn_status(&w.app, isbn, 404).await;
    mount_bnf(&w.app, isbn, bnf_response(record)).await;
    scan(w, &w.ann, isbn).await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn what_the_bnf_records_is_read(pool: PgPool) {
    let w = users(pool).await;
    for (isbn, record, title, authors, pages) in [
        // Only an illustrator, who is then the Author.
        (
            "9782330165628",
            include_str!("../fixtures/bnf/illustrator-only.xml"),
            "Khamsa khamsa khamsa",
            &["Julia Gat"][..],
            48,
        ),
        // A volume whose main title is the series' name, and whose roles are
        // words: two translators are left out, who is not said to be anything
        // is a writer.
        (
            "9782344068649",
            include_str!("../fixtures/bnf/recent-stub-volume-title.xml"),
            "Sakamoto days, vol. 22",
            &["Yūto Suzuki"],
            188,
        ),
        // Writer and illustrator named in words; the volume's number.
        (
            "9782344073377",
            include_str!("../fixtures/bnf/recent-stub-no-role-codes.xml"),
            "La chute des géants, 1",
            &["Didier Alcante", "Ken Follett"],
            100,
        ),
        // Two writers, in the record's order; a series link not read yet.
        (
            "9782012101333",
            include_str!("../fixtures/bnf/series-link-control-chars.xml"),
            "Astérix le Gaulois",
            &["Albert Uderzo", "René Goscinny"],
            48,
        ),
        // A page count inside descriptive text.
        (
            "9782266287883",
            include_str!("../fixtures/bnf/page-count-descriptive.xml"),
            "Lettres de prison",
            &["Nelson Mandela"],
            803,
        ),
        // Catalogued under its ISBN-10, in a collection which is no Series.
        (
            "9782070360024",
            include_str!("../fixtures/bnf/collection-no-series-isbn10.xml"),
            "L'Étranger",
            &["Albert Camus"],
            191,
        ),
        // Two records: the older one, linked to a series.
        (
            "9782070612369",
            include_str!("../fixtures/bnf/several-records.xml"),
            "Harry Potter à l'école des sorciers",
            &["J. K. Rowling"],
            306,
        ),
        // Two records: the full one, not the newer stub.
        (
            "9782075142618",
            include_str!("../fixtures/bnf/several-records-stub.xml"),
            "Love, drama, etc !",
            &["Wibke Brueggemann"],
            359,
        ),
        // An ISBN reused: the record printing it as an ISBN-13.
        (
            "9782203110397",
            include_str!("../fixtures/bnf/illustrator-only-isbn-reused.xml"),
            "Le voleur de poule",
            &["Béatrice Rodriguez"],
            24,
        ),
    ] {
        let edition = scan_bnf_only(&w, isbn, record).await;
        assert_eq!(edition["title"], title, "{isbn}");
        assert_eq!(author_names(&edition), json!(authors), "{isbn}");
        assert_eq!(edition["page_count"], pages, "{isbn}");
        assert_eq!(edition["series"], json!([]), "{isbn}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn pages_are_read_from_the_description_of_a_single_volume(pool: PgPool) {
    let w = users(pool).await;
    for (isbn, description, pages) in [
        (POTTER, "1 vol. (non paginé [24] p.)", json!(24)),
        ("9782070360024", "XVI-86 p.", json!(86)),
        ("9782070612758", "54-[8] p.", json!(54)),
        ("9782253004226", "1 volume 652 p", json!(652)),
        ("9782732487595", "2 vol. (300, 312 p.)", Value::Null),
        ("9782070612369", "Coffret de 3 livres, 900 p.", Value::Null),
        ("9782070518425", "1 vol. (non paginé)", Value::Null),
    ] {
        let record = POTTER_RECORD
            .replace("978-2-07-064302-8", isbn)
            .replace(POTTER, isbn)
            .replace("1 vol. (322 p.)", description);
        let edition = scan_bnf_only(&w, isbn, &record).await;
        assert_eq!(edition["page_count"], pages, "{description}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn marks_for_sorting_are_removed(pool: PgPool) {
    let w = users(pool).await;
    let record = POTTER_RECORD
        .replace(
            "Harry Potter à l'école",
            "&#136;Une &#137;aventure à l'école",
        )
        .replace(">Rowling<", ">&#152;de &#156;Rowling<");

    let edition = scan_bnf_only(&w, POTTER, &record).await;

    assert_eq!(edition["title"], "Une aventure à l'école des sorciers");
    assert_eq!(author_names(&edition), json!(["J. K. de Rowling"]));
}

async fn mount_google_empty(app: &TestApp) {
    Mock::given(method("GET"))
        .and(path("/books/volumes"))
        .respond_with(google_response(GOOGLE_EMPTY, "max-age=60"))
        .mount(&app.mock)
        .await;
}

/// Google Books' answer for the Potter.
async fn mount_google_potter(app: &TestApp) {
    let volume = GOOGLE_FIXTURE.replace(FOX, POTTER);
    Mock::given(method("GET"))
        .and(path("/books/volumes"))
        .respond_with(google_response(&volume, "max-age=60"))
        .mount(&app.mock)
        .await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_isbn_quoted_as_erroneous_is_no_record(pool: PgPool) {
    let w = users(pool).await;
    let isbn = "9782000000006";
    let record = include_str!("../fixtures/bnf/erroneous-isbn-010z.xml");
    mount_isbn_status(&w.app, isbn, 404).await;
    mount_bnf(&w.app, isbn, bnf_response(record)).await;
    mount_google_empty(&w.app).await;

    let (_, body) = lookup(&w.app, Some(&w.ann), isbn).await;

    assert_eq!(body["status"], "not_found", "{body}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_book_no_source_knows_is_remembered_as_missed(pool: PgPool) {
    let w = users(pool).await;
    mount_isbn_status(&w.app, POTTER, 404).await;
    mount_google_empty(&w.app).await;

    for _ in 0..2 {
        let (_, body) = lookup(&w.app, Some(&w.ann), POTTER).await;
        assert_eq!(body["status"], "not_found", "{body}");
    }
    assert_eq!(requests_to(&w.app, "/bnf/").await, 1);
    assert_eq!(requests_to(&w.app, "/books/").await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_bnf_failure_is_not_a_miss(pool: PgPool) {
    let w = users(pool).await;
    mount_isbn_status(&w.app, POTTER, 404).await;
    mount_google_empty(&w.app).await;
    let diagnostic = include_str!("../fixtures/bnf/diagnostic-bad-index.xml");
    let counted_and_not_given = include_str!("../fixtures/bnf/no-record.xml")
        .replace(">0</srw:numberOfRecords>", ">1</srw:numberOfRecords>");
    // None of these is an answer to the search, so none says "no record".
    for (what, failure) in [
        ("diagnostic", bnf_response(diagnostic)),
        ("404", ResponseTemplate::new(404)),
        ("400", ResponseTemplate::new(400)),
        ("500", ResponseTemplate::new(500)),
        ("not XML", bnf_response("<html>maintenance")),
        ("records missing", bnf_response(&counted_and_not_given)),
    ] {
        let _bnf = Mock::given(path("/bnf/SRU"))
            .respond_with(failure)
            .mount_as_scoped(&w.app.mock)
            .await;
        // Asked again each time: nothing was remembered.
        let asked = requests_to(&w.app, "/bnf/").await;
        let (status, body) = lookup(&w.app, Some(&w.ann), POTTER).await;
        assert_eq!(status, 200, "{what}: {body}");
        assert_eq!(body["status"], "unavailable", "{what}: {body}");
        assert!(requests_to(&w.app, "/bnf/").await > asked, "{what}");
    }
}

fn logged(logs: &std::sync::Mutex<Vec<u8>>) -> String {
    String::from_utf8(logs.lock().unwrap().clone()).unwrap()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_bnf_failure_leaves_googles_answer_standing_and_warns(pool: PgPool) {
    let logs = crate::logs::capture();
    let w = users(pool).await;
    mount_isbn_status(&w.app, POTTER, 404).await;
    mount_bnf(&w.app, POTTER, ResponseTemplate::new(400)).await;
    mount_google_potter(&w.app).await;

    let (_, body) = lookup(&w.app, Some(&w.ann), POTTER).await;

    assert_eq!(body["status"], "candidate", "{body}");
    let logged = logged(&logs);
    assert!(
        logged.contains("WARN") && logged.contains("provider refused"),
        "{logged}"
    );
    assert!(!logged.contains("ERROR"), "{logged}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_open_library_hit_is_used_when_it_has_the_book(pool: PgPool) {
    let w = users(pool).await;
    mount_palais_edition(&w.app).await;
    mount_acotar_work(&w.app, json_response(ACOTAR_WORK_FIXTURE)).await;
    let record = POTTER_RECORD.replace(POTTER, PALAIS);
    mount_bnf(&w.app, PALAIS, bnf_response(&record)).await;

    let edition = scan(&w, &w.ann, PALAIS).await;

    assert_eq!(edition["source"], "open_library");
    assert_eq!(edition["title"], "Un palais d'épines et de roses");
    assert_eq!(edition["bnf_retrieved_on"], Value::Null);
    assert_eq!(requests_to(&w.app, "/books/").await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_open_library_failure_leaves_the_bnfs_answer_standing(pool: PgPool) {
    let w = users(pool).await;
    mount_isbn_status(&w.app, POTTER, 500).await;
    mount_bnf(&w.app, POTTER, bnf_response(POTTER_RECORD)).await;

    let edition = scan(&w, &w.ann, POTTER).await;

    assert_eq!(edition["source"], "bnf");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_french_isbns_reach_the_bnf(pool: PgPool) {
    let w = users(pool).await;
    mount_google_empty(&w.app).await;
    for isbn in [FOX, "9780804429573", "9783161484100"] {
        mount_isbn_status(&w.app, isbn, 404).await;
        let (_, body) = lookup(&w.app, Some(&w.ann), isbn).await;
        assert_eq!(body["status"], "not_found", "{isbn}: {body}");
    }
    assert_eq!(requests_to(&w.app, "/bnf/").await, 0);

    // 979-10 is French too.
    let isbn = "9791028101411";
    mount_isbn_status(&w.app, isbn, 404).await;
    lookup(&w.app, Some(&w.ann), isbn).await;
    assert_eq!(requests_to(&w.app, "/bnf/").await, 1);
}

/// An Author already in the catalogue, listed by a book typed by hand.
async fn known_author(w: &Users, name: &str) -> Value {
    let book = json!({ "title": "Another", "format": "physical", "authors": [{ "name": name }] });
    let (status, edition) = api(&w.app, "POST", "/editions", Some(&w.ann), Some(book)).await;
    assert_eq!(status, 201, "{edition}");
    edition["authors"][0]["id"].clone()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_bnf_writer_joins_the_author_of_that_name(pool: PgPool) {
    let w = users(pool).await;
    let known = known_author(&w, "j. k.  ROWLING").await;

    let edition = scan_bnf_only(&w, POTTER, POTTER_RECORD).await;

    assert_eq!(edition["authors"][0]["id"], known);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_name_two_authors_bear_picks_neither(pool: PgPool) {
    let w = users(pool).await;
    let first = known_author(&w, "J. K. Rowling").await;
    let second = known_author(&w, "J. K. Rowling").await;

    let edition = scan_bnf_only(&w, POTTER, POTTER_RECORD).await;

    let id = &edition["authors"][0]["id"];
    assert_ne!(*id, first);
    assert_ne!(*id, second);
}

// ---- Time --------------------------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_the_bnf_may_take_longer_than_the_other_providers(pool: PgPool) {
    let mut w = users(pool).await;
    w.app = w.app.with_provider_timeout(Duration::from_millis(300));
    let slow = bnf_response(POTTER_RECORD).set_delay(Duration::from_millis(900));
    mount_bnf(&w.app, POTTER, slow).await;
    mount_isbn_status(&w.app, POTTER, 404).await;

    let edition = scan(&w, &w.ann, POTTER).await;

    assert_eq!(edition["source"], "bnf");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_hanging_bnf_does_not_cost_googles_answer(pool: PgPool) {
    let logs = crate::logs::capture();
    let mut w = users(pool).await;
    w.app = w.app.with_lookup_deadline(Duration::from_secs(4));
    let slow = bnf_response(POTTER_RECORD).set_delay(Duration::from_secs(30));
    mount_bnf(&w.app, POTTER, slow).await;
    mount_isbn_status(&w.app, POTTER, 404).await;
    mount_google_potter(&w.app).await;

    let started = Instant::now();
    let (_, body) = lookup(&w.app, Some(&w.ann), POTTER).await;

    assert_eq!(body["status"], "candidate", "{body}");
    let took = started.elapsed();
    assert!(took >= Duration::from_secs(3), "{took:?}");
    assert!(took < Duration::from_secs(4), "{took:?}");
    let logged = logged(&logs);
    assert!(logged.contains("BnF ran out of time"), "{logged}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_hanging_open_library_does_not_cost_the_bnfs_answer(pool: PgPool) {
    let mut w = users(pool).await;
    w.app = w
        .app
        .with_lookup_deadline(Duration::from_secs(3))
        .with_provider_timeout(Duration::from_secs(30));
    mount_bnf(&w.app, POTTER, bnf_response(POTTER_RECORD)).await;
    Mock::given(path(format!("/openlibrary/isbn/{POTTER}.json")))
        .respond_with(ResponseTemplate::new(404).set_delay(Duration::from_secs(30)))
        .mount(&w.app.mock)
        .await;

    let started = Instant::now();
    let edition = scan(&w, &w.ann, POTTER).await;

    assert_eq!(edition["source"], "bnf");
    let took = started.elapsed();
    assert!(took < Duration::from_secs(4), "{took:?}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_an_open_library_hit_does_not_wait_for_the_bnf(pool: PgPool) {
    let w = users(pool).await;
    mount_palais_edition(&w.app).await;
    mount_acotar_work(&w.app, json_response(ACOTAR_WORK_FIXTURE)).await;
    let slow = bnf_response(POTTER_RECORD).set_delay(Duration::from_secs(30));
    mount_bnf(&w.app, PALAIS, slow).await;

    let started = Instant::now();
    let edition = scan(&w, &w.ann, PALAIS).await;

    assert_eq!(edition["source"], "open_library");
    let took = started.elapsed();
    assert!(took < Duration::from_secs(4), "{took:?}");
}
