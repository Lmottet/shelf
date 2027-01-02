//! The BnF, asked for French ISBNs next to Open Library. Fixtures are
//! captured; see `fixtures/bnf/README.md`.

use std::fmt::Write as _;

use super::open_library::{
    ACOTAR_WORK_FIXTURE, EDITION_AUTHORS, PALAIS, mount_acotar_work, mount_palais_edition,
};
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
    for (isbn, record, title, authors, pages, series) in [
        // Only an illustrator, who is then the Author.
        (
            "9782330165628",
            include_str!("../fixtures/bnf/illustrator-only.xml"),
            "Khamsa khamsa khamsa",
            &["Julia Gat"][..],
            48,
            json!([]),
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
            json!([]),
        ),
        // Writer and illustrator named in words; the volume's number.
        (
            "9782344073377",
            include_str!("../fixtures/bnf/recent-stub-no-role-codes.xml"),
            "La chute des géants, 1",
            &["Didier Alcante", "Ken Follett"],
            100,
            json!([]),
        ),
        // Two writers, in the record's order.
        (
            "9782012101333",
            include_str!("../fixtures/bnf/series-link-control-chars.xml"),
            "Astérix le Gaulois",
            &["Albert Uderzo", "René Goscinny"],
            48,
            json!([["Une aventure d'Astérix", 1.0, null]]),
        ),
        // A page count inside descriptive text.
        (
            "9782266287883",
            include_str!("../fixtures/bnf/page-count-descriptive.xml"),
            "Lettres de prison",
            &["Nelson Mandela"],
            803,
            json!([]),
        ),
        // Catalogued under its ISBN-10, in a collection which is no Series.
        (
            "9782070360024",
            include_str!("../fixtures/bnf/collection-no-series-isbn10.xml"),
            "L'Étranger",
            &["Albert Camus"],
            191,
            json!([]),
        ),
        // Two records: the older one, linked to a series.
        (
            "9782070612369",
            include_str!("../fixtures/bnf/several-records.xml"),
            "Harry Potter à l'école des sorciers",
            &["J. K. Rowling"],
            306,
            json!([["Harry Potter", 1.0, null]]),
        ),
        // Two records: the full one, not the newer stub.
        (
            "9782075142618",
            include_str!("../fixtures/bnf/several-records-stub.xml"),
            "Love, drama, etc !",
            &["Wibke Brueggemann"],
            359,
            json!([]),
        ),
        // An ISBN reused: the record printing it as an ISBN-13.
        (
            "9782203110397",
            include_str!("../fixtures/bnf/illustrator-only-isbn-reused.xml"),
            "Le voleur de poule",
            &["Béatrice Rodriguez"],
            24,
            json!([]),
        ),
    ] {
        let edition = scan_bnf_only(&w, isbn, record).await;
        assert_eq!(edition["title"], title, "{isbn}");
        assert_eq!(author_names(&edition), json!(authors), "{isbn}");
        assert_eq!(edition["page_count"], pages, "{isbn}");
        assert_eq!(placed(&edition), series, "{isbn}");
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
        // Plates are not the book's pages.
        ("9782266282390", "1 vol. (16 p. de pl., 320 p.)", json!(320)),
        ("9782266287883", "1 vol. ([8] p. de pl.-420 p.)", json!(420)),
        ("9782330165628", "1 vol. (16 p. de planches)", Value::Null),
        // Unless unnumbered ones are the plates.
        ("9782344068649", "1 vol. (320-[16] p. de pl.)", json!(320)),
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

/// The captured record, as one of the Palais.
fn palais_record() -> String {
    POTTER_RECORD
        .replace("978-2-07-064302-8", PALAIS)
        .replace(POTTER, PALAIS)
}

/// Scans the Palais, which Open Library has and the BnF has `record` of.
async fn scan_palais(w: &Users, record: &str) -> Value {
    mount_palais_edition(&w.app).await;
    mount_acotar_work(&w.app, json_response(ACOTAR_WORK_FIXTURE)).await;
    mount_bnf(&w.app, PALAIS, bnf_response(record)).await;
    scan(w, &w.ann, PALAIS).await
}

const PALAIS_COVER: &str = "https://covers.openlibrary.org/b/id/14346854-L.jpg";

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_book_both_know_takes_the_bnfs_record_and_the_open_library_cover(pool: PgPool) {
    let w = users(pool).await;
    let today = w.app.clock.now().date();
    w.app
        .clock
        .set(today.with_time(time::macros::time!(12:00)).assume_utc());
    let record = palais_record().replace(">fre</mxc:subfield>", ">eng</mxc:subfield>");

    let edition = scan_palais(&w, &record).await;

    assert_eq!(edition["source"], "open_library");
    assert_eq!(edition["title"], "Harry Potter à l'école des sorciers");
    assert_eq!(edition["page_count"], 322);
    assert_eq!(edition["publication_year"], 2011);
    assert_eq!(edition["language"], "eng");
    assert_eq!(edition["cover_url"], PALAIS_COVER);
    assert_eq!(author_names(&edition), json!(["Sarah J. Maas"]));
    assert_eq!(edition["bnf_retrieved_on"], today.to_string());
    assert_eq!(requests_to(&w.app, "/books/").await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn what_the_bnf_record_lacks_comes_from_open_library(pool: PgPool) {
    let w = users(pool).await;
    let record = palais_record()
        .replace("1 vol. (322 p.)", "1 vol. (non paginé)")
        .replace("20110919d2011", "20110919d    ")
        .replace(">fre</mxc:subfield>", "></mxc:subfield>");

    let edition = scan_palais(&w, &record).await;

    assert_eq!(edition["title"], "Harry Potter à l'école des sorciers");
    assert_eq!(edition["page_count"], 528);
    assert_eq!(edition["publication_year"], 2021);
    assert_eq!(edition["language"], "fre");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_bnf_failure_saves_the_open_library_book_as_before(pool: PgPool) {
    let w = users(pool).await;
    mount_palais_edition(&w.app).await;
    mount_acotar_work(&w.app, json_response(ACOTAR_WORK_FIXTURE)).await;
    mount_bnf(&w.app, PALAIS, ResponseTemplate::new(400)).await;

    let edition = scan(&w, &w.ann, PALAIS).await;

    assert_eq!(edition["title"], "Un palais d'épines et de roses");
    assert_eq!(edition["page_count"], 528);
    assert_eq!(edition["cover_url"], PALAIS_COVER);
    assert_eq!(edition["bnf_retrieved_on"], Value::Null);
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

/// What a record says a contributor did: a role code, or words, or nothing.
const WRITER: &str = "4=070";
const TRANSLATOR: &str = "4=730";
const ILLUSTRATOR: &str = "4=440";
const UNSAID: &str = "";

/// `record` naming these people instead of its own: forename, surname, role.
fn naming(record: &str, people: &[(&str, &str, &str)]) -> String {
    let mut record = record.to_string();
    for tag in ["700", "701", "702"] {
        let open = format!("<mxc:datafield tag=\"{tag}\"");
        let close = "</mxc:datafield>";
        while let Some(start) = record.find(&open) {
            let end = start + record[start..].find(close).unwrap() + close.len();
            record.replace_range(start..end, "");
        }
    }
    let subfield =
        |code: &str, value: &str| format!("<mxc:subfield code=\"{code}\">{value}</mxc:subfield>");
    let fields = people
        .iter()
        .fold(String::new(), |mut fields, (forename, surname, role)| {
            let role = role
                .split_once('=')
                .map_or(String::new(), |(code, value)| subfield(code, value));
            write!(
                fields,
                "<mxc:datafield tag=\"701\">{}{}{role}</mxc:datafield>",
                subfield("a", surname),
                subfield("b", forename),
            )
            .unwrap();
            fields
        });
    record.replace("</mxc:record>", &format!("{fields}</mxc:record>"))
}

/// The Palais as Open Library has it without its Work, so with three Authors,
/// next to a BnF record naming `people`.
async fn palais_authors(pool: PgPool, people: &[(&str, &str, &str)]) -> Value {
    let w = users(pool).await;
    mount_palais_edition(&w.app).await;
    mount_acotar_work(&w.app, ResponseTemplate::new(500)).await;
    let record = naming(&palais_record(), people);
    mount_bnf(&w.app, PALAIS, bnf_response(&record)).await;
    author_names(&scan(&w, &w.ann, PALAIS).await)
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn open_library_authors_who_did_not_write_are_left_out(pool: PgPool) {
    let people = [
        ("Sarah Janet", "Maas", WRITER),
        ("L.", "LEAVITT", TRANSLATOR),
        ("Róbin", "Mellom", "c=Illustratrice"),
    ];
    let authors = palais_authors(pool, &people).await;
    assert_eq!(authors, json!(["Sarah J. Maas"]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_role_not_said_leaves_the_author_in(pool: PgPool) {
    let people = [
        ("Sarah J.", "Maas", WRITER),
        ("Lindsey", "Leavitt", UNSAID),
        ("Robin", "Mellom", "c=romancière"),
    ];
    let authors = palais_authors(pool, &people).await;
    assert_eq!(authors, json!(EDITION_AUTHORS));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn prefaces_postfaces_and_colours_are_not_writing(pool: PgPool) {
    let w = users(pool).await;
    let people = [
        ("A.", "One", "c=Préfacier"),
        ("B.", "Two", "c=préfacière"),
        ("C.", "Three", "c=postface"),
        ("D.", "Four", "c=Postfacier"),
        ("E.", "Five", "c=Auteur de la préface"),
        ("F.", "Six", "c=Autrice de la postface"),
        ("G.", "Seven", "c=Mise en couleurs"),
        ("H.", "Writer", WRITER),
        // Wrote the preface and the text.
        (
            "I.",
            "Both",
            "c=Préfacier</mxc:subfield><mxc:subfield code=\"c\">Auteur du texte",
        ),
    ];

    let edition = scan_bnf_only(&w, POTTER, &naming(POTTER_RECORD, &people)).await;

    assert_eq!(author_names(&edition), json!(["H. Writer", "I. Both"]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_name_that_may_be_a_writers_is_left_in(pool: PgPool) {
    // "Lindsey Leavitt" may be either of these.
    let people = [
        ("L.", "Leavitt", TRANSLATOR),
        ("Lindsey", "Leavitt", WRITER),
    ];
    let authors = palais_authors(pool, &people).await;
    assert_eq!(authors, json!(EDITION_AUTHORS));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn with_no_writer_the_illustrator_stays(pool: PgPool) {
    let people = [
        ("Sarah J.", "Maas", TRANSLATOR),
        ("Lindsey", "Leavitt", ILLUSTRATOR),
        ("Robin", "Mellom", TRANSLATOR),
    ];
    let authors = palais_authors(pool, &people).await;
    assert_eq!(authors, json!(["Lindsey Leavitt"]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_bnfs_writers_replace_authors_who_did_not_write(pool: PgPool) {
    let people = [
        ("Sarah J.", "Maas", TRANSLATOR),
        ("Lindsey", "Leavitt", TRANSLATOR),
        ("Robin", "Mellom", TRANSLATOR),
        ("Joanne", "Rowling", WRITER),
    ];
    let authors = palais_authors(pool, &people).await;
    assert_eq!(authors, json!(["Joanne Rowling"]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_open_library_authors_stay_when_the_bnf_has_none_to_give(pool: PgPool) {
    let people = [
        ("Sarah J.", "Maas", TRANSLATOR),
        ("Lindsey", "Leavitt", TRANSLATOR),
        ("Robin", "Mellom", TRANSLATOR),
    ];
    let authors = palais_authors(pool, &people).await;
    assert_eq!(authors, json!(EDITION_AUTHORS));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_bnfs_writers_are_used_when_open_library_names_none(pool: PgPool) {
    let w = users(pool).await;
    Mock::given(path(format!("/openlibrary/isbn/{PALAIS}.json")))
        .respond_with(json_response(r#"{ "title": "Un palais" }"#))
        .mount(&w.app.mock)
        .await;
    mount_bnf(&w.app, PALAIS, bnf_response(&palais_record())).await;

    let edition = scan(&w, &w.ann, PALAIS).await;

    assert_eq!(edition["source"], "open_library");
    assert_eq!(author_names(&edition), json!(["J. K. Rowling"]));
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

/// Sets the clock back, so what is made next is the oldest, though its id is not.
fn a_day_ago(w: &Users) {
    w.app.clock.set(w.app.clock.now() - time::Duration::DAY);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_name_two_authors_bear_joins_the_oldest(pool: PgPool) {
    let w = users(pool).await;
    known_author(&w, "J. K. Rowling").await;
    a_day_ago(&w);
    let oldest = known_author(&w, "J. K. Rowling").await;

    let edition = scan_bnf_only(&w, POTTER, POTTER_RECORD).await;

    assert_eq!(edition["authors"][0]["id"], oldest);
}

/// Scans a book only the BnF knows, by this one writer.
async fn scan_written_by(w: &Users, forename: &str, surname: &str) -> Value {
    let record = naming(POTTER_RECORD, &[(forename, surname, WRITER)]);
    scan_bnf_only(w, POTTER, &record).await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_bnf_writer_joins_the_author_whose_first_names_are_written_otherwise(pool: PgPool) {
    let w = users(pool).await;
    let known = known_author(&w, "J.R.R. Tolkien").await;

    let edition = scan_written_by(&w, "John Ronald Reuel", "Tolkien").await;

    assert_eq!(edition["authors"][0]["id"], known);
    assert_eq!(edition["authors"][0]["name"], "J.R.R. Tolkien");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_open_library_author_joins_the_one_the_bnf_spelt_in_full(pool: PgPool) {
    let w = users(pool).await;
    let first = scan_written_by(&w, "Sarah Janet", "Maas").await;

    let second = scan_palais(&w, &palais_record()).await;

    assert_eq!(second["authors"][0]["id"], first["authors"][0]["id"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn without_bnf_data_another_spelling_is_another_author(pool: PgPool) {
    let w = users(pool).await;
    let known = known_author(&w, "Sarah Janet Maas").await;
    // A French book the BnF has no record of, and one it is never asked for.
    mount_palais_edition(&w.app).await;
    mount_acotar_work(&w.app, json_response(ACOTAR_WORK_FIXTURE)).await;
    Mock::given(path(format!("/openlibrary/isbn/{FOX}.json")))
        .respond_with(json_response(
            r#"{ "title": "Another", "authors": [{ "key": "/authors/OL1A" }] }"#,
        ))
        .mount(&w.app.mock)
        .await;
    Mock::given(path("/openlibrary/authors/OL1A.json"))
        .respond_with(json_response(r#"{ "name": "S. J. Maas" }"#))
        .mount(&w.app.mock)
        .await;

    for isbn in [PALAIS, FOX] {
        let edition = scan(&w, &w.ann, isbn).await;
        assert_eq!(edition["bnf_retrieved_on"], Value::Null, "{isbn}");
        assert_ne!(edition["authors"][0]["id"], known, "{isbn}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_name_two_authors_may_bear_picks_neither(pool: PgPool) {
    let w = users(pool).await;
    let first = known_author(&w, "Joanne Rowling").await;
    let second = known_author(&w, "John Rowling").await;

    let edition = scan_written_by(&w, "J.", "Rowling").await;

    let id = &edition["authors"][0]["id"];
    assert_ne!(*id, first);
    assert_ne!(*id, second);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_author_of_the_very_name_comes_first(pool: PgPool) {
    let w = users(pool).await;
    known_author(&w, "Joanne Rowling").await;
    let exact = known_author(&w, "J. Rowling").await;

    let edition = scan_written_by(&w, "J.", "Rowling").await;

    assert_eq!(edition["authors"][0]["id"], exact);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn another_first_name_or_surname_is_someone_else(pool: PgPool) {
    let w = users(pool).await;
    let others = [
        known_author(&w, "Jean-Pierre Martin").await,
        known_author(&w, "Jeanne Martin").await,
        known_author(&w, "Martin").await,
        known_author(&w, "Jean Saint-Martin").await,
    ];

    let edition = scan_written_by(&w, "Jean", "Martin").await;

    assert!(!others.contains(&edition["authors"][0]["id"]), "{edition}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_middle_initial_only_one_side_writes_is_left_out(pool: PgPool) {
    let w = users(pool).await;
    // The initial written by Shelf only, by the BnF only, and before a name
    // it is also the initial of.
    for (isbn, known, forenames, surname) in [
        ("9782070643028", "Ursula K. Le Guin", "Ursula", "Le Guin"),
        ("9782070360024", "Philip Dick", "Philip K.", "Dick"),
        ("9782070612758", "John Ronald Roe", "John R. Ronald", "Roe"),
    ] {
        let known = known_author(&w, known).await;
        let record = naming(POTTER_RECORD, &[(forenames, surname, WRITER)])
            .replace("978-2-07-064302-8", isbn)
            .replace(POTTER, isbn);
        let edition = scan_bnf_only(&w, isbn, &record).await;
        assert_eq!(edition["authors"][0]["id"], known, "{surname}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn another_middle_initial_is_someone_else(pool: PgPool) {
    let w = users(pool).await;
    let other = known_author(&w, "Ursula B. Le Guin").await;

    let edition = scan_written_by(&w, "Ursula K.", "Le Guin").await;

    assert_ne!(edition["authors"][0]["id"], other);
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
async fn timing_an_open_library_hit_waits_for_the_bnf_until_only_the_save_is_left(pool: PgPool) {
    let mut w = users(pool).await;
    w.app = w.app.with_lookup_deadline(Duration::from_secs(8));
    // Later than the BnF gets when Google Books may still have to be asked.
    let slow = bnf_response(&palais_record()).set_delay(Duration::from_millis(6500));

    mount_bnf(&w.app, PALAIS, slow).await;
    mount_palais_edition(&w.app).await;
    mount_acotar_work(&w.app, json_response(ACOTAR_WORK_FIXTURE)).await;
    let edition = scan(&w, &w.ann, PALAIS).await;

    assert_eq!(edition["title"], "Harry Potter à l'école des sorciers");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_hanging_bnf_leaves_the_open_library_book_to_be_saved(pool: PgPool) {
    let logs = crate::logs::capture();
    let mut w = users(pool).await;
    w.app = w.app.with_lookup_deadline(Duration::from_secs(4));
    let slow = bnf_response(&palais_record()).set_delay(Duration::from_secs(30));
    mount_bnf(&w.app, PALAIS, slow).await;
    mount_palais_edition(&w.app).await;
    mount_acotar_work(&w.app, json_response(ACOTAR_WORK_FIXTURE)).await;

    let started = Instant::now();
    let edition = scan(&w, &w.ann, PALAIS).await;

    let took = started.elapsed();
    assert!(took >= Duration::from_millis(3500), "{took:?}");
    // The deadline, and a loaded machine's time to save.
    assert!(took < Duration::from_secs(6), "{took:?}");
    assert_eq!(edition["title"], "Un palais d'épines et de roses");
    assert_eq!(edition["bnf_retrieved_on"], Value::Null);
    let logged = logged(&logs);
    assert!(logged.contains("BnF ran out of time"), "{logged}");
}

/// Tome 1 of "The Lord of the Rings", linked to its series and in two
/// collections.
const RING: &str = "9782266282390";
const RING_RECORD: &str = include_str!("../fixtures/bnf/series-link.xml");

/// The Series an Edition is in: name, position and label.
fn placed(edition: &Value) -> Value {
    let series = edition["series"].as_array().unwrap();
    series
        .iter()
        .map(|s| json!([s["name"], s["position"], s["label"]]))
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_bnfs_series_link_places_the_book(pool: PgPool) {
    let w = users(pool).await;

    let edition = scan_bnf_only(&w, RING, RING_RECORD).await;

    let expected = json!([["Le seigneur des anneaux", 1.0, null]]);
    assert_eq!(placed(&edition), expected);
    assert!(edition["bnf_retrieved_on"].is_string(), "{edition}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unnumbered_book_has_no_position_and_a_collection_is_no_series(pool: PgPool) {
    let w = users(pool).await;
    for (isbn, record, expected) in [
        (
            "9782330167660",
            include_str!("../fixtures/bnf/series-unnumbered.xml"),
            json!([["Crocolou", null, null]]),
        ),
        // Sorting marks, and a second title naming the writer.
        (
            "9782012101333",
            include_str!("../fixtures/bnf/series-link-control-chars.xml"),
            json!([["Une aventure d'Astérix", 1.0, null]]),
        ),
        // A trailing full stop.
        (
            RING,
            &RING_RECORD.replace(
                ">Le seigneur des anneaux</mxc:subfield>",
                ">Terre du Milieu.</mxc:subfield>",
            ),
            json!([["Terre du Milieu", 1.0, null]]),
        ),
        // A technical grouping, and a number that is not one.
        (
            "9782070612369",
            &POTTER_RECORD
                .replace("978-2-07-064302-8", "9782070612369")
                .replace(
                    "</mxc:record>",
                    "<mxc:datafield tag=\"461\">\
                 <mxc:subfield code=\"t\">[Recueil. Albums]</mxc:subfield>\
                 </mxc:datafield></mxc:record>",
                ),
            json!([]),
        ),
        (
            "9782070518425",
            &POTTER_RECORD
                .replace("978-2-07-064302-8", "9782070518425")
                .replace(
                    "</mxc:record>",
                    "<mxc:datafield tag=\"461\">\
                 <mxc:subfield code=\"t\">Cycle</mxc:subfield>\
                 <mxc:subfield code=\"v\">1-3</mxc:subfield>\
                 </mxc:datafield></mxc:record>",
                ),
            json!([["Cycle", null, "1-3"]]),
        ),
        (
            "9782070360024",
            include_str!("../fixtures/bnf/collection-no-series-isbn10.xml"),
            json!([]),
        ),
    ] {
        let edition = scan_bnf_only(&w, isbn, record).await;
        assert_eq!(placed(&edition), expected, "{isbn}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_bnfs_series_joins_the_series_of_that_name(pool: PgPool) {
    let w = users(pool).await;
    let known = create_series(&w, &w.ann, "le  SEIGNEUR des Anneaux").await;

    let edition = scan_bnf_only(&w, RING, RING_RECORD).await;

    assert_eq!(edition["series"][0]["series_id"], known);
    assert_eq!(edition["series"][0]["position"], 1.0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_name_two_series_bear_joins_the_oldest(pool: PgPool) {
    let w = users(pool).await;
    // Only a rename gives two Series one name: creating it again answers the first.
    let later = create_series(&w, &w.ann, "Un autre").await;
    a_day_ago(&w);
    let oldest = create_series(&w, &w.ann, "Le seigneur des anneaux").await;
    let path = format!("/series/{later}");
    let body = json!({ "name": "Le seigneur des anneaux" });
    let (status, _) = api(&w.app, "PATCH", &path, Some(&w.ann), Some(body)).await;
    assert_eq!(status, 200);

    let edition = scan_bnf_only(&w, RING, RING_RECORD).await;

    assert_eq!(edition["series"][0]["series_id"], json!(oldest));
}

/// The Palais' record, linked to a series.
fn palais_in_a_series() -> String {
    palais_record().replace(
        "</mxc:record>",
        "<mxc:datafield tag=\"461\">\
         <mxc:subfield code=\"t\">Keleana</mxc:subfield>\
         <mxc:subfield code=\"v\">7</mxc:subfield>\
         </mxc:datafield></mxc:record>",
    )
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_book_both_know_takes_the_bnfs_series_when_open_library_has_none(pool: PgPool) {
    let w = users(pool).await;
    mount_palais_edition(&w.app).await;
    mount_acotar_work(&w.app, ResponseTemplate::new(500)).await;
    mount_bnf(&w.app, PALAIS, bnf_response(&palais_in_a_series())).await;

    let edition = scan(&w, &w.ann, PALAIS).await;

    assert_eq!(edition["source"], "open_library");
    assert_eq!(placed(&edition), json!([["Keleana", 7.0, null]]));
    assert!(edition["bnf_retrieved_on"].is_string(), "{edition}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_series_open_library_gives_wins(pool: PgPool) {
    let w = users(pool).await;
    Mock::given(method("GET"))
        .and(path("/openlibrary/series/OL327003L.json"))
        .respond_with(json_response(include_str!(
            "../fixtures/open_library/series_a_court_of_thorns_and_roses.json"
        )))
        .mount(&w.app.mock)
        .await;

    mount_palais_edition(&w.app).await;
    let mut work: Value = serde_json::from_str(ACOTAR_WORK_FIXTURE).unwrap();
    work["series"] = json!([{ "series": { "key": "/series/OL327003L" }, "position": "1" }]);
    mount_acotar_work(&w.app, json_response(&work.to_string())).await;
    mount_bnf(&w.app, PALAIS, bnf_response(&palais_in_a_series())).await;

    let edition = scan(&w, &w.ann, PALAIS).await;

    let series = edition["series"].as_array().unwrap();
    assert_eq!(series.len(), 1, "{edition}");
    assert_ne!(series[0]["name"], "Keleana");
}

/// The Palais, its Work in a series Open Library fails to name, next to a BnF
/// record linked to another.
async fn scan_palais_in_an_unnamed_series(w: &Users) -> Value {
    mount_palais_edition(&w.app).await;
    let mut work: Value = serde_json::from_str(ACOTAR_WORK_FIXTURE).unwrap();
    work["series"] = json!([{ "series": { "key": "/series/OL327003L" }, "position": "1" }]);
    mount_acotar_work(&w.app, json_response(&work.to_string())).await;
    mount_bnf(&w.app, PALAIS, bnf_response(&palais_in_a_series())).await;
    scan(w, &w.ann, PALAIS).await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_bnfs_series_stands_in_for_one_open_library_cannot_name(pool: PgPool) {
    let w = users(pool).await;

    let edition = scan_palais_in_an_unnamed_series(&w).await;

    assert_eq!(placed(&edition), json!([["Keleana", 7.0, null]]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_series_known_by_its_key_needs_no_name_to_win(pool: PgPool) {
    let w = users(pool.clone()).await;
    super::series::known_series(&pool, "A Court", "OL327003L").await;

    let edition = scan_palais_in_an_unnamed_series(&w).await;

    assert_eq!(placed(&edition), json!([["A Court", 1.0, null]]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_technical_grouping_is_no_reason_to_prefer_a_record(pool: PgPool) {
    let w = users(pool).await;
    // The older of two records, its only series link now a grouping.
    let record = include_str!("../fixtures/bnf/several-records.xml")
        .replace(">Harry Potter</mxc:subfield>", ">[Recueil]</mxc:subfield>");

    let edition = scan_bnf_only(&w, "9782070612369", &record).await;

    assert_eq!(edition["publication_year"], 2007);
    assert_eq!(edition["series"], json!([]));
}
