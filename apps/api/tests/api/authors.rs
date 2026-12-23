//! Authors: shared by every Edition that lists them, matched by name.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{method, path as mock_path},
};

/// Each name as a new Author, the way a manual Edition types them.
fn typed(names: &[&str]) -> Value {
    names.iter().map(|name| json!({ "name": name })).collect()
}

/// An existing Author, the way a manual Edition picks them.
fn picked(author: &Value) -> Value {
    json!({ "id": author["id"] })
}

/// Ann's manual Edition listing these new Authors.
async fn manual(u: &Users, names: &[&str]) -> Value {
    manual_by(u, typed(names)).await
}

/// Ann's manual Edition listing these Authors.
async fn manual_by(u: &Users, authors: Value) -> Value {
    let body = json!({ "title": "T", "format": "ebook", "authors": authors });
    let (status, ed) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(body)).await;
    assert_eq!(status, 201, "{ed}");
    ed
}

fn id_of(value: &Value) -> Uuid {
    value["id"].as_str().unwrap().parse().unwrap()
}

async fn author_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM authors")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Scans a book Open Library has, by the Author it records under `key`, and
/// returns the shared Edition.
async fn scan(u: &Users, isbn: &str, key: &str, name: &str) -> Value {
    let book = json!({ "title": "Book", "authors": [{ "key": format!("/authors/{key}") }] });
    for (document, body) in [
        (format!("isbn/{isbn}"), book),
        (format!("authors/{key}"), json!({ "name": name })),
    ] {
        Mock::given(method("GET"))
            .and(mock_path(format!("/openlibrary/{document}.json")))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&u.app.mock)
            .await;
    }
    let body = json!({ "isbn": isbn });
    let (status, found) = api(&u.app, "POST", "/editions/lookup", Some(&u.ann), Some(body)).await;
    assert_eq!(
        (status, &found["status"]),
        (200, &json!("found")),
        "{found}"
    );
    found["edition"].clone()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edition_lists_its_authors_in_order_each_once(pool: PgPool) {
    let u = users(pool.clone()).await;
    let first = manual(&u, &["  Zoé Second ", "Adam First"]).await;
    assert_eq!(author_names(&first), json!(["Zoé Second", "Adam First"]));
    assert_eq!(id_of(&first["authors"][0]).get_version_num(), 7);
    let [zoe, adam] = [&first["authors"][0], &first["authors"][1]];

    let ed = manual_by(&u, json!([picked(adam), picked(zoe), picked(adam)])).await;
    assert_eq!(ed["authors"], json!([adam, zoe]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn picked_and_typed_authors_keep_the_order_given(pool: PgPool) {
    let u = users(pool.clone()).await;
    let known = manual(&u, &["Known Writer"]).await["authors"][0].clone();

    let authors = json!([{ "name": "First" }, picked(&known), { "name": "known writer" }]);
    let ed = manual_by(&u, authors).await;

    assert_eq!(
        author_names(&ed),
        json!(["First", "Known Writer", "known writer"])
    );
    assert_eq!(ed["authors"][1], known);
    // A typed name is a new Author, whoever else has it.
    assert_ne!(ed["authors"][2]["id"], known["id"]);
    assert_eq!(author_count(&pool).await, 3);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_name_typed_twice_is_one_new_author(pool: PgPool) {
    let u = users(pool.clone()).await;

    let authors = json!([{ "name": "Twice" }, { "name": "Other" }, { "name": " Twice " }]);
    let ed = manual_by(&u, authors).await;

    assert_eq!(author_names(&ed), json!(["Twice", "Other"]));
    assert_eq!(author_count(&pool).await, 2);
}

/// Authors lists no write may accept: each answers 422.
fn refused_authors() -> [Value; 6] {
    let unknown = json!({ "id": Uuid::now_v7() });
    [
        json!([{ "name": "New" }, unknown]),
        json!([{ "name": " \u{a0}\t" }]),
        json!([{}]),
        json!([{ "id": Uuid::now_v7(), "name": "Both" }]),
        json!([{ "name": "X", "ol_author_id": "OL1A" }]),
        json!(["A bare string"]),
    ]
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_manual_edition_with_refused_authors_is_not_created(pool: PgPool) {
    let u = users(pool.clone()).await;
    for authors in refused_authors() {
        let body = json!({ "title": "T", "format": "ebook", "authors": authors });
        let (status, refused) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(body)).await;
        assert_eq!(
            (status, &refused["code"]),
            (422, &json!("validation")),
            "{authors} -> {refused}"
        );
    }
    let editions: i64 = sqlx::query_scalar("SELECT count(*) FROM editions")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!((editions, author_count(&pool).await), (0, 0));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_name_finds_its_author_whatever_the_case_accents_or_spaces(pool: PgPool) {
    let u = users(pool.clone()).await;
    let first = manual(&u, &["Christelle Dabos"]).await;
    let name = "\u{a0}CHRISTÉLLE \u{2003} dabos\n";
    let found = scan(&u, "9780140328721", "OL1A", name).await;
    assert_eq!(found["authors"], first["authors"]);
    assert_eq!(author_count(&pool).await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn books_of_a_new_author_scanned_at_once_make_one_author(pool: PgPool) {
    let u = users(pool.clone()).await;
    let books = [
        "9780140328721",
        "9782070360024",
        "9780306406157",
        "9781861972712",
    ];
    let scans = books.map(|isbn| scan(&u, isbn, "OL1A", "New Writer"));
    futures_util::future::join_all(scans).await;
    assert_eq!(author_count(&pool).await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_correction_replaces_clears_or_keeps_the_authors(pool: PgPool) {
    let u = users(pool.clone()).await;
    let known = manual(&u, &["Known Writer"]).await["authors"][0].clone();
    let shared = shared_edition(&pool, "9780140328721", "T").await;
    let path = format!("/editions/{shared}");
    let correct = async |body: Value| {
        let (status, ed) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(body)).await;
        assert_eq!(status, 200, "{ed}");
        ed
    };

    let authors = json!([{ "name": "New Writer" }, picked(&known), picked(&known)]);
    let ed = correct(json!({ "authors": authors })).await;
    assert_eq!(author_names(&ed), json!(["New Writer", "Known Writer"]));
    assert_eq!(ed["authors"][1], known);

    let kept = correct(json!({ "title": "Other" })).await;
    assert_eq!(kept["authors"], ed["authors"]);

    for authors in refused_authors() {
        let body = json!({ "title": "Refused", "authors": authors });
        let (status, refused) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(body)).await;
        assert_eq!(status, 422, "{authors} -> {refused}");
    }
    let (_, after) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
    assert_eq!(after, kept);
    assert_eq!(author_count(&pool).await, 2);

    let cleared = correct(json!({ "authors": [] })).await;
    assert_eq!(cleared["authors"], json!([]));
}

// ---- PUT /editions/{id}/authors ----------------------------------------------

async fn put_authors(u: &Users, bearer: Option<&str>, id: Uuid, body: Value) -> (u16, Value) {
    let path = format!("/editions/{id}/authors");
    api(&u.app, "PUT", &path, bearer, Some(body)).await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn you_replace_the_authors_of_your_own_manual_edition(pool: PgPool) {
    let u = users(pool.clone()).await;
    let ed = manual(&u, &["Typo Writer", "Kept Writer"]).await;
    let (id, kept) = (id_of(&ed), &ed["authors"][1]);

    let body = json!({ "authors": [picked(kept), { "name": "Typo Writer" }, picked(kept)] });
    let (status, after) = put_authors(&u, Some(&u.ann), id, body).await;

    assert_eq!(status, 200, "{after}");
    assert_eq!(author_names(&after), json!(["Kept Writer", "Typo Writer"]));
    assert_eq!(after["authors"][0], *kept);
    assert_ne!(after["authors"][1]["id"], ed["authors"][0]["id"]);
    let (_, got) = api(
        &u.app,
        "GET",
        &format!("/editions/{id}"),
        Some(&u.ann),
        None,
    )
    .await;
    assert_eq!(got, after);

    let (status, cleared) = put_authors(&u, Some(&u.ann), id, json!({ "authors": [] })).await;
    assert_eq!(status, 200, "{cleared}");
    assert_eq!(cleared["authors"], json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn refused_authors_leave_your_manual_edition_as_it_was(pool: PgPool) {
    let u = users(pool.clone()).await;
    let ed = manual(&u, &["Kept Writer"]).await;
    let id = id_of(&ed);
    let lists = refused_authors().map(|authors| json!({ "authors": authors }));
    // The list itself is required: nothing clears it by omission.
    for body in lists.into_iter().chain([json!({})]) {
        let (status, refused) = put_authors(&u, Some(&u.ann), id, body.clone()).await;
        assert_eq!(status, 422, "{body} -> {refused}");
    }
    let (_, got) = api(
        &u.app,
        "GET",
        &format!("/editions/{id}"),
        Some(&u.ann),
        None,
    )
    .await;
    assert_eq!(got, ed);
    assert_eq!(author_count(&pool).await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_your_own_manual_edition_takes_new_authors_from_you(pool: PgPool) {
    let u = users(pool.clone()).await;
    let anns = manual(&u, &["Ann's Writer"]).await;
    let before = anns["authors"].clone();
    let anns = id_of(&anns);
    let shared = shared_edition(&pool, "9780140328721", "T").await;
    let body = json!({ "authors": [{ "name": "Intruder" }] });

    let (status, _) = put_authors(&u, None, anns, body.clone()).await;
    assert_eq!(status, 401);
    for (bearer, id) in [
        (&u.bob, anns),
        (&u.admin, anns),
        (&u.ann, shared),
        (&u.admin, shared),
        (&u.ann, Uuid::now_v7()),
    ] {
        let (status, refused) = put_authors(&u, Some(bearer), id, body.clone()).await;
        assert_eq!(
            (status, &refused["code"]),
            (404, &json!("not_found")),
            "{refused}"
        );
    }
    for (id, authors) in [(anns, before), (shared, json!([]))] {
        let path = format!("/editions/{id}");
        let (_, got) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
        assert_eq!(got["authors"], authors);
    }
    assert_eq!(author_count(&pool).await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn every_read_of_an_edition_carries_its_authors(pool: PgPool) {
    let u = users(pool).await;
    let ed = manual(&u, &["One", "Two"]).await;
    let authors = &ed["authors"];
    let item = json!({ "edition_id": ed["id"], "ownership": "owned" });
    let (status, item) = api(
        &u.app,
        "POST",
        "/me/library/items",
        Some(&u.ann),
        Some(item),
    )
    .await;
    assert_eq!(status, 201, "{item}");
    assert_eq!(item["edition"]["authors"], *authors);

    let path = format!("/editions/{}", id_of(&ed));
    let (_, got) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
    assert_eq!(got["authors"], *authors);
    let (_, own) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(own[0]["edition"]["authors"], *authors, "{own}");

    let (_, library) = api(&u.app, "GET", "/me/library", Some(&u.ann), None).await;
    let visible = json!({ "visibility": "visible" });
    api(&u.app, "PATCH", "/me/library", Some(&u.ann), Some(visible)).await;
    let path = format!("/libraries/{}", id_of(&library));
    let (_, view) = api(&u.app, "GET", &path, Some(&u.bob), None).await;
    assert_eq!(view["items"][0]["edition"]["authors"], *authors, "{view}");
}

/// Editions written before Authors existed get theirs from their strings.
#[sqlx::test(migrations = false)]
async fn the_migration_turns_author_strings_into_shared_authors(pool: PgPool) {
    migrations::before(&pool, "authors").await;
    let seed = async |title: &str, days_ago: i32, authors: &[&str]| -> Uuid {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO editions (id, title, authors, source, created_at)
             VALUES ($1, $2, $3, 'open_library', now() - make_interval(days => $4))",
        )
        .bind(id)
        .bind(title)
        .bind(authors)
        .bind(days_ago)
        .execute(&pool)
        .await
        .unwrap();
        id
    };
    let older = seed("A", 2, &["\u{a0}Christelle Dabos ", "Victor Hugo"]).await;
    let newer = seed("B", 1, &["VICTOR HÜGO", "christelle  dabos", "Victor Hugo"]).await;
    seed("C", 0, &[]).await;
    let blank = seed("D", 0, &["\t", "Last"]).await;
    // Longer than an Author name may be: cut, then matched as cut. The first
    // two share their first 500 characters, the third has a space at the cut.
    let long = "é".repeat(500);
    let cut_at_space = "z".repeat(499);
    let (first, second) = (format!("{long}a"), format!(" {long}b"));
    let spaced = format!("{cut_at_space} tail");
    let oldest_long = seed("E", -1, &[&first, &second]).await;
    let newest_long = seed("F", -2, &[&second, &spaced]).await;
    migrations::rest(&pool).await;

    let links: Vec<(Uuid, i32, String, Uuid)> = sqlx::query_as(
        "SELECT l.edition_id, l.position, a.name, a.id
         FROM edition_authors l JOIN authors a ON a.id = l.author_id
         JOIN editions e ON e.id = l.edition_id
         ORDER BY e.created_at, l.position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let listed: Vec<(Uuid, i32, &str)> = links
        .iter()
        .map(|(e, p, n, _)| (*e, *p, n.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            (older, 1, "Christelle Dabos"),
            (older, 2, "Victor Hugo"),
            (newer, 1, "Victor Hugo"),
            (newer, 2, "Christelle Dabos"),
            (blank, 1, "Last"),
            (oldest_long, 1, long.as_str()),
            (newest_long, 1, long.as_str()),
            (newest_long, 2, cut_at_space.as_str()),
        ]
    );
    assert!(links.iter().all(|(.., a)| a.get_version_num() == 7));
    assert_eq!(author_count(&pool).await, 5);
}

/// Editions the previous release wrote while the one that added Authors was
/// being deployed have strings and no links: the catch-up links them.
#[sqlx::test(migrations = false)]
async fn the_catch_up_links_the_editions_that_have_strings_and_no_authors(pool: PgPool) {
    migrations::before(&pool, "authors_catch_up").await;
    let author = async |name: &str, days_ago: i32| -> Uuid {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO authors (id, name, created_at, updated_at)
             VALUES ($1, $2, now() - make_interval(days => $3), now())",
        )
        .bind(id)
        .bind(name)
        .bind(days_ago)
        .execute(&pool)
        .await
        .unwrap();
        id
    };
    let seed = async |title: &str, days_ago: i32, authors: &[&str]| -> Uuid {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO editions (id, title, authors, source, created_at)
             VALUES ($1, $2, $3, 'open_library', now() - make_interval(days => $4))",
        )
        .bind(id)
        .bind(title)
        .bind(authors)
        .bind(days_ago)
        .execute(&pool)
        .await
        .unwrap();
        id
    };
    // Two people by one name: a string means the one known first.
    let hugo = author("Victor Hugo", 9).await;
    author("Victor Hugo", 8).await;
    // An Author's name may not pass 500 characters, a string could.
    let long = "é".repeat(500);
    let cut = "z".repeat(499);
    let (long_author, cut_author) = (author(&long, 7).await, author(&cut, 7).await);
    // Already linked, so left alone, whatever its strings say.
    let linked = seed("Linked", 6, &["Someone Else"]).await;
    sqlx::query("INSERT INTO edition_authors (edition_id, author_id, position) VALUES ($1, $2, 1)")
        .bind(linked)
        .bind(hugo)
        .execute(&pool)
        .await
        .unwrap();
    let strings = [
        "\u{a0}Christelle Dabos ",
        "\t",
        "VICTOR HÜGO",
        "christelle  dabos",
    ];
    let older = seed("A", 2, &strings).await;
    let (longer, spaced) = (format!(" {long}a"), format!("{cut} tail"));
    let newer = seed("B", 1, &[&longer, "CHRISTELLE DABOS", &spaced]).await;
    let none = seed("C", 0, &[]).await;
    migrations::rest(&pool).await;

    let links = async |edition: Uuid| -> Vec<(i32, Uuid, String)> {
        sqlx::query_as(
            "SELECT l.position, a.id, a.name
             FROM edition_authors l JOIN authors a ON a.id = l.author_id
             WHERE l.edition_id = $1 ORDER BY l.position",
        )
        .bind(edition)
        .fetch_all(&pool)
        .await
        .unwrap()
    };
    let of_older = links(older).await;
    let dabos = of_older[0].1;
    assert_eq!(dabos.get_version_num(), 7);
    // One new Author for both Editions, named as on the older one.
    let name = || "Christelle Dabos".to_string();
    assert_eq!(
        of_older,
        [(1, dabos, name()), (2, hugo, "Victor Hugo".to_string())]
    );
    assert_eq!(
        links(newer).await,
        [
            (1, long_author, long),
            (2, dabos, name()),
            (3, cut_author, cut),
        ]
    );
    assert_eq!(links(linked).await, [(1, hugo, "Victor Hugo".to_string())]);
    assert_eq!(links(none).await, []);
    assert_eq!(author_count(&pool).await, 5);
}

// ---- GET /authors ------------------------------------------------------------

/// The names suggested for `q`, percent-encoded as a client sends it.
async fn suggested(u: &Users, q: &str) -> Value {
    let q: String = url::form_urlencoded::byte_serialize(q.as_bytes()).collect();
    let (status, found) = api(
        &u.app,
        "GET",
        &format!("/authors?q={q}"),
        Some(&u.bob),
        None,
    )
    .await;
    assert_eq!(status, 200, "{found}");
    found
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["name"].clone())
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn typing_a_name_suggests_authors_prefix_matches_first(pool: PgPool) {
    let u = users(pool).await;
    let ed = manual(&u, &["Zoé Martin", "Anne Zoe", "Émile Zola", "Victor Hugo"]).await;

    let zo = json!(["Zoé Martin", "Anne Zoe", "Émile Zola"]);
    assert_eq!(suggested(&u, "zo").await, zo);
    assert_eq!(suggested(&u, "  ZÓ ").await, zo);
    assert_eq!(suggested(&u, "emile  zo").await, json!(["Émile Zola"]));
    assert_eq!(suggested(&u, "nobody").await, json!([]));
    // Not patterns: they match themselves only.
    assert_eq!(suggested(&u, "%").await, json!([]));
    assert_eq!(suggested(&u, "_").await, json!([]));

    // Another User's manual Edition shows nothing but the name they share.
    let (_, found) = api(&u.app, "GET", "/authors?q=hugo", Some(&u.bob), None).await;
    assert_eq!(found, json!([ed["authors"][3]]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn at_most_twenty_authors_are_suggested(pool: PgPool) {
    let u = users(pool).await;
    let names: Vec<String> = (0..21).map(|n| format!("Writer {n:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    manual(&u, &names).await;
    assert_eq!(suggested(&u, "writer").await, json!(names[..20]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_blank_query_is_refused_and_signing_in_is_required(pool: PgPool) {
    let u = users(pool).await;
    for q in ["", "%20%09%C2%A0"] {
        let path = format!("/authors?q={q}");
        let (status, body) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
        assert_eq!(
            (status, &body["code"]),
            (422, &json!("validation")),
            "{body}"
        );
    }
    let (status, _) = api(&u.app, "GET", "/authors", Some(&u.ann), None).await;
    assert_eq!(status, 400);
    let (status, _) = api(&u.app, "GET", "/authors?q=a", None, None).await;
    assert_eq!(status, 401);
}

// ---- GET /authors/{id} -------------------------------------------------------

/// A manual Edition by this Author.
async fn by(u: &Users, bearer: &str, author: &Value, title: &str, year: Option<i32>) -> Value {
    let body = json!({ "title": title, "format": "ebook", "publication_year": year,
        "authors": [picked(author)], "isbn13": "9780306406157" });
    let (status, ed) = api(&u.app, "POST", "/editions", Some(bearer), Some(body)).await;
    assert_eq!(status, 201, "{ed}");
    ed
}

/// A shared Edition by this Author.
async fn shared_by(u: &Users, author: &Value, isbn13: &str, title: &str, year: i32) -> Value {
    let id = shared_edition(&u.pool, isbn13, title).await;
    let body = json!({ "authors": [picked(author)], "publication_year": year });
    let path = format!("/editions/{id}");
    let (status, ed) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(body)).await;
    assert_eq!(status, 200, "{ed}");
    ed
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_author_page_lists_shared_and_own_manual_editions_by_year_then_title(pool: PgPool) {
    let u = users(pool).await;
    let author = &manual(&u, &["Kept Writer"]).await["authors"][0].clone();
    // The Edition that introduced them is not part of the page below.
    sqlx::query("DELETE FROM editions")
        .execute(&u.pool)
        .await
        .unwrap();
    let undated = by(&u, &u.ann, author, "Aardvark", None).await;
    let late = shared_by(&u, author, "9780140328721", "A", 2001).await;
    let second = shared_by(&u, author, "9782070360024", "zebra", 1990).await;
    let first = by(&u, &u.ann, author, "Étude", Some(1990)).await;
    let bobs = by(&u, &u.bob, author, "Hidden", Some(1980)).await;
    let path = format!("/authors/{}", id_of(author));
    let page = async |bearer: &str| {
        let (status, page) = api(&u.app, "GET", &path, Some(bearer), None).await;
        assert_eq!(status, 200, "{page}");
        page
    };

    let anns = page(&u.ann).await;
    assert_eq!(
        anns,
        json!({
            "id": author["id"], "name": "Kept Writer",
            "ol_author_id": null, "wikidata_id": null,
            "editions": [first, second, late, undated],
        })
    );
    assert_eq!(page(&u.bob).await["editions"], json!([bobs, second, late]));
    assert_eq!(page(&u.admin).await["editions"], json!([second, late]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_author_page_shows_the_ids_shelf_knows(pool: PgPool) {
    let u = users(pool.clone()).await;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO authors (id, name, ol_author_id, wikidata_id, created_at, updated_at)
         VALUES ($1, 'Lonely Writer', 'OL23919A', 'Q34660', now(), now())",
    )
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    let path = format!("/authors/{id}");
    let (status, page) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
    assert_eq!(status, 200, "{page}");
    assert_eq!(page["ol_author_id"], "OL23919A");
    assert_eq!(page["wikidata_id"], "Q34660");
    assert_eq!(page["editions"], json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unknown_author_is_not_found_and_signing_in_is_required(pool: PgPool) {
    let u = users(pool).await;
    let path = format!("/authors/{}", Uuid::now_v7());
    let (status, body) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
    assert_eq!(
        (status, &body["code"]),
        (404, &json!("not_found")),
        "{body}"
    );
    let (status, _) = api(&u.app, "GET", &path, None, None).await;
    assert_eq!(status, 401);
}

// ---- Admin care --------------------------------------------------------------

/// A manual Edition's Authors as `bearer` reads them.
async fn authors_of(u: &Users, bearer: &str, edition: &Value) -> Value {
    let path = format!("/editions/{}", id_of(edition));
    let (status, ed) = api(&u.app, "GET", &path, Some(bearer), None).await;
    assert_eq!(status, 200, "{ed}");
    ed["authors"].clone()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn renaming_an_author_shows_on_every_edition_of_theirs(pool: PgPool) {
    let u = users(pool.clone()).await;
    let anns = manual(&u, &["Christele Dabos", "Other Writer"]).await;
    let shared = shared_edition(&pool, "9780140328721", "T").await;
    let body = json!({ "authors": [picked(&anns["authors"][0])] });
    let path_of_shared = format!("/editions/{shared}");
    api(&u.app, "PATCH", &path_of_shared, Some(&u.admin), Some(body)).await;

    let author = id_of(&anns["authors"][0]);
    let body = json!({ "name": "  Christelle Dabos " });
    let path = format!("/authors/{author}");
    let (status, renamed) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(body)).await;
    assert_eq!(status, 200, "{renamed}");
    assert_eq!(renamed, json!({ "id": author, "name": "Christelle Dabos" }));

    assert_eq!(
        author_names(&json!({ "authors": authors_of(&u, &u.ann, &anns).await })),
        json!(["Christelle Dabos", "Other Writer"])
    );
    let (_, got) = api(&u.app, "GET", &path_of_shared, Some(&u.ann), None).await;
    assert_eq!(author_names(&got), json!(["Christelle Dabos"]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn merging_keeps_each_edition_listing_the_survivor_once_in_the_earlier_place(pool: PgPool) {
    let u = users(pool.clone()).await;
    let seed = manual(&u, &["Dabos", "Dablos"]).await;
    let (into, from) = (&seed["authors"][0], &seed["authors"][1]);
    let (dabos, dablos) = (picked(into), picked(from));
    let [x, y, z] = ["X", "Y", "Z"].map(|name| json!({ "name": name }));
    let merged_first = manual_by(&u, json!([x, dablos, y, dabos, z])).await;
    let survivor_first = manual_by(&u, json!([dabos, y, dablos])).await;
    let body = json!({ "title": "B", "format": "ebook", "authors": [dablos, x] });
    let (_, bobs) = api(&u.app, "POST", "/editions", Some(&u.bob), Some(body)).await;

    let path = format!("/authors/{}/merge", id_of(from));
    let body = json!({ "into": into["id"] });
    let (status, survivor) = api(&u.app, "POST", &path, Some(&u.admin), Some(body)).await;
    assert_eq!(status, 200, "{survivor}");
    assert_eq!(survivor, *into);

    for (bearer, edition, names) in [
        (&u.ann, &seed, &["Dabos"][..]),
        (&u.ann, &merged_first, &["X", "Dabos", "Y", "Z"]),
        (&u.ann, &survivor_first, &["Dabos", "Y"]),
        (&u.bob, &bobs, &["Dabos", "X"]),
    ] {
        let authors = authors_of(&u, bearer, edition).await;
        assert_eq!(author_names(&json!({ "authors": authors })), json!(names));
    }
    // Places are renumbered without gaps.
    let places: Vec<i32> = sqlx::query_scalar(
        "SELECT position FROM edition_authors WHERE edition_id = $1 ORDER BY position",
    )
    .bind(id_of(&merged_first))
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(places, [1, 2, 3, 4]);

    let gone = format!("/authors/{}", id_of(from));
    let (status, _) = api(&u.app, "GET", &gone, Some(&u.ann), None).await;
    assert_eq!(status, 404);
}

/// An Author only the database could give these ids.
async fn identified(pool: &PgPool, name: &str, ol: Option<&str>, wikidata: Option<&str>) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO authors (id, name, ol_author_id, wikidata_id, created_at, updated_at)
         VALUES ($1, $2, $3, $4, now(), now())",
    )
    .bind(id)
    .bind(name)
    .bind(ol)
    .bind(wikidata)
    .execute(pool)
    .await
    .unwrap();
    id
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn merging_hands_the_survivor_only_the_ids_it_lacks(pool: PgPool) {
    let u = users(pool.clone()).await;
    let into = identified(&pool, "Kept", Some("OL1A"), None).await;
    let from = identified(&pool, "Merged", Some("OL2A"), Some("Q2")).await;
    let path = format!("/authors/{from}/merge");
    let body = json!({ "into": into });
    let (status, survivor) = api(&u.app, "POST", &path, Some(&u.admin), Some(body)).await;
    assert_eq!(status, 200, "{survivor}");
    let path = format!("/authors/{into}");
    let (_, page) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
    assert_eq!(
        (&page["name"], &page["ol_author_id"], &page["wikidata_id"]),
        (&json!("Kept"), &json!("OL1A"), &json!("Q2"))
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_author_is_deleted_only_once_no_edition_lists_them(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "T").await;
    let edition = format!("/editions/{shared}");
    let body = json!({ "authors": typed(&["Junk"]) });
    let (_, ed) = api(&u.app, "PATCH", &edition, Some(&u.admin), Some(body)).await;
    let path = format!("/authors/{}", id_of(&ed["authors"][0]));

    let (status, body) = api(&u.app, "DELETE", &path, Some(&u.admin), None).await;
    assert_eq!(
        (status, &body["code"]),
        (409, &json!("author_listed")),
        "{body}"
    );
    let (status, _) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
    assert_eq!(status, 200);

    // Listed by nothing, they stay until an Admin removes them.
    let body = json!({ "authors": [] });
    api(&u.app, "PATCH", &edition, Some(&u.admin), Some(body)).await;
    assert_eq!(author_count(&pool).await, 1);
    let (status, _) = api(&u.app, "DELETE", &path, Some(&u.admin), None).await;
    assert_eq!(status, 204);
    assert_eq!(author_count(&pool).await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn admin_care_refuses_blank_names_self_merges_and_unknown_authors(pool: PgPool) {
    let u = users(pool.clone()).await;
    let known = identified(&pool, "Known", Some("OL1A"), None).await;
    let unknown = Uuid::now_v7();
    let one = |id: Uuid| format!("/authors/{id}");
    let merge = |id: Uuid| format!("/authors/{id}/merge");
    for (method, path, body, expected) in [
        (
            "PATCH",
            one(known),
            Some(json!({ "name": " \u{a0}\t" })),
            422,
        ),
        ("PATCH", one(unknown), Some(json!({ "name": "N" })), 404),
        ("POST", merge(known), Some(json!({ "into": known })), 422),
        ("POST", merge(known), Some(json!({ "into": unknown })), 404),
        ("POST", merge(unknown), Some(json!({ "into": known })), 404),
        ("DELETE", one(unknown), None, 404),
    ] {
        let (status, answer) = api(&u.app, method, &path, Some(&u.admin), body).await;
        assert_eq!(status, expected, "{method} {path} {answer}");
    }
    let (_, page) = api(&u.app, "GET", &one(known), Some(&u.ann), None).await;
    assert_eq!(
        (&page["name"], &page["ol_author_id"]),
        (&json!("Known"), &json!("OL1A"))
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_admin_renames_merges_or_deletes_authors(pool: PgPool) {
    let u = users(pool.clone()).await;
    let ed = manual(&u, &["One", "Two"]).await;
    let (one, two) = (id_of(&ed["authors"][0]), id_of(&ed["authors"][1]));
    for (method, path, body) in [
        (
            "PATCH",
            format!("/authors/{one}"),
            Some(json!({ "name": "N" })),
        ),
        (
            "POST",
            format!("/authors/{one}/merge"),
            Some(json!({ "into": two })),
        ),
        ("DELETE", format!("/authors/{one}"), None),
    ] {
        let (status, _) = api(&u.app, method, &path, None, body.clone()).await;
        assert_eq!(status, 401, "{method} {path}");
        // Ann's own Edition lists them; that does not make them hers.
        let (status, _) = api(&u.app, method, &path, Some(&u.ann), body).await;
        assert_eq!(status, 403, "{method} {path}");
    }
    assert_eq!(authors_of(&u, &u.ann, &ed).await, ed["authors"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_author_name_is_at_most_500_characters(pool: PgPool) {
    let u = users(pool.clone()).await;
    let fits = "é".repeat(500);
    let long = "é".repeat(501);
    let ed = manual(&u, &[&format!("  {fits} ")]).await;
    assert_eq!(author_names(&ed), json!([fits]));
    let edition = format!("/editions/{}", id_of(&ed));
    let author = format!("/authors/{}", id_of(&ed["authors"][0]));
    let authors = typed(&[&long]);
    for (method, path, token, body) in [
        (
            "POST",
            "/editions".to_string(),
            &u.ann,
            json!({ "title": "T", "format": "ebook", "authors": authors }),
        ),
        (
            "PUT",
            format!("{edition}/authors"),
            &u.ann,
            json!({ "authors": authors }),
        ),
        ("PATCH", author, &u.admin, json!({ "name": long })),
    ] {
        let (status, answer) = api(&u.app, method, &path, Some(token), Some(body)).await;
        assert_eq!(status, 422, "{method} {path} {answer}");
    }
    let insert = "INSERT INTO authors (id, name, created_at, updated_at)
                  VALUES (gen_random_uuid(), $1, now(), now())";
    assert_eq!(
        refused_by(&pool, insert, &long).await.as_deref(),
        Some("authors_name_length")
    );
}
