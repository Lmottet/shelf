//! The Library commands: what a linked User is told about Libraries.

use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;

use super::{
    TOKEN,
    commands::{accepted, discord_hears_back, runs, said},
    hear,
    links::{SOMEONE, answer, link},
};
use crate::support::{
    Users, add_to_library, api, bearer_for, create_manual_edition, create_reading, create_tag,
    set_display_name, shared_edition, user_id, users_with_env,
};

/// Ann, linked to the Discord identity of the captured interaction.
async fn linked_ann(pool: PgPool) -> Users {
    let u = users_with_env(pool, &[TOKEN]).await;
    set_display_name(&u, &u.ann, "Ann").await;
    set_display_name(&u, &u.bob, "Bob").await;
    link(&u, SOMEONE, &u.ann).await;
    u
}

/// Add a new book to `bearer`'s Library; returns the item's id.
async fn has(u: &Users, bearer: &str, isbn13: &str, title: &str, ownership: &str) -> String {
    let edition = shared_edition(&u.pool, isbn13, title).await;
    add_to_library(u, bearer, edition, ownership).await
}

async fn reads(u: &Users, bearer: &str, isbn13: &str, title: &str) -> String {
    let item = has(u, bearer, isbn13, title, "owned").await;
    create_reading(u, bearer, &item, json!({})).await;
    item
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn reading_answers_the_channel_with_what_the_caller_is_reading(pool: PgPool) {
    let u = linked_ann(pool).await;
    reads(&u, &u.ann, "9780306406157", "Dune").await;
    has(&u, &u.ann, "9781861972712", "Emma", "owned").await;

    let (reply, private) = answer(&u, runs("reading", "en-US")).await;
    assert_eq!(reply, "Ann is reading:\nDune");
    assert!(!private);
}

/// The `member` option of a command: picked, or typed without picking.
fn about(name: &str, member: &str) -> String {
    let mut event: Value = serde_json::from_str(&runs(name, "en-US")).unwrap();
    event["d"]["data"]["options"] = json!([{ "name": "member", "type": 3, "value": member }]);
    event.to_string()
}

/// What is suggested for `member` once `typed` is in it.
async fn suggested(u: &Users, typed: &str) -> Vec<(String, String)> {
    let mut event: Value = serde_json::from_str(&runs("reading", "en-US")).unwrap();
    event["d"]["type"] = 4.into();
    event["d"]["data"]["options"] =
        json!([{ "name": "member", "type": 3, "value": typed, "focused": true }]);
    u.app.mock.reset().await;
    discord_hears_back(u, accepted()).await;
    hear(u, event.to_string()).await;
    let choices = said(u).await[0].2["data"]["choices"].clone();
    choices
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let text = |key: &str| c[key].as_str().unwrap().to_owned();
            (text("name"), text("value"))
        })
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_member_is_asked_about_by_suggestion_or_by_their_whole_name(pool: PgPool) {
    let u = linked_ann(pool).await;
    reads(&u, &u.bob, "9780306406157", "Dune").await;
    let bob = user_id(&u, &u.bob).await;

    for member in [bob.as_str(), " bOB "] {
        let (reply, private) = answer(&u, about("reading", member)).await;
        assert_eq!(reply, "Bob is reading:\nDune", "{member}");
        assert!(!private);
    }
    // The Admin has no display name: nothing to answer under.
    let admin = user_id(&u, &u.admin).await;
    for member in ["Bo", "01936f7e-0000-7000-8000-000000000999", &admin] {
        let (reply, _) = answer(&u, about("reading", member)).await;
        assert_eq!(reply, "I can’t find that member. Pick one from the list.");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn wishlist_says_titles_and_authors_and_nothing_an_owner_wrote(pool: PgPool) {
    let u = linked_ann(pool).await;
    let body = json!({
        "title": "Good *Omens*", "format": "physical",
        "authors": [{ "name": "Terry Pratchett" }, { "name": "Neil Gaiman" }],
    });
    let edition = create_manual_edition(&u, &u.bob, body).await;
    let edition = edition["id"].as_str().unwrap();
    let item = add_to_library(&u, &u.bob, edition, "wishlist").await;
    let path = format!("/me/library/items/{item}");
    let change = json!({ "rating": 5, "notes": "a secret note" });
    let (status, body) = api(&u.app, "PATCH", &path, Some(&u.bob), Some(change)).await;
    assert_eq!(status, 200, "{body}");
    let tag = create_tag(&u, "cosy", false, true).await;
    let path = format!("{path}/tags/{tag}");
    let (status, body) = api(&u.app, "PUT", &path, Some(&u.bob), None).await;
    assert_eq!(status, 200, "{body}");
    has(&u, &u.bob, "9780306406157", "Dune", "owned").await;

    let (reply, private) = answer(&u, about("wishlist", "Bob")).await;
    assert_eq!(
        reply,
        "Bob’s wishlist:\nGood \\*Omens\\*, Terry Pratchett, Neil Gaiman"
    );
    assert!(!private);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_empty_list_is_said_in_the_callers_discord_language(pool: PgPool) {
    let u = linked_ann(pool).await;
    for (command, locale, sentence) in [
        ("reading", "en-US", "Ann isn’t reading anything right now."),
        ("reading", "fr", "Ann ne lit rien en ce moment."),
        ("wishlist", "en-GB", "Ann has nothing on their wishlist."),
        ("wishlist", "fr", "Ann n’a rien sur sa liste d’envies."),
    ] {
        let (reply, private) = answer(&u, runs(command, locale)).await;
        assert_eq!((reply.as_str(), private), (sentence, false));
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_long_list_is_one_message_of_ten_lines_and_how_many_more(pool: PgPool) {
    let u = linked_ann(pool).await;
    let title = "*".repeat(300);
    for _ in 0..12 {
        let body = json!({ "title": title, "format": "physical" });
        let edition = create_manual_edition(&u, &u.ann, body).await;
        let edition = edition["id"].as_str().unwrap();
        add_to_library(&u, &u.ann, edition, "wishlist").await;
    }

    let (reply, _) = answer(&u, runs("wishlist", "fr")).await;
    assert!(reply.chars().count() < 2000, "{}", reply.chars().count());
    let lines: Vec<&str> = reply.lines().collect();
    assert_eq!(lines.len(), 12, "{reply}");
    assert_eq!(lines[0], "Ann a sur sa liste d’envies\u{202f}:");
    assert!(lines[1].ends_with("\\*…"), "{}", lines[1]);
    assert_eq!(lines[11], "et 2 de plus, à voir sur le web");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unlinked_caller_of_a_library_command_is_told_privately(pool: PgPool) {
    let u = users_with_env(pool, &[TOKEN]).await;
    for command in ["owns", "reading", "wishlist"] {
        let (reply, private) = answer(&u, runs(command, "fr")).await;
        assert_eq!(
            reply,
            "Ton compte Discord n’est pas encore lié à Hexbound. Tape /link."
        );
        assert!(private);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn every_member_is_suggested_from_a_list_held_for_a_minute(pool: PgPool) {
    let u = linked_ann(pool).await;
    let ann = ("Ann".to_owned(), user_id(&u, &u.ann).await);
    let bob = ("Bob".to_owned(), user_id(&u, &u.bob).await);
    // The Admin has no name to be suggested by.
    assert_eq!(suggested(&u, "").await, [ann.clone(), bob.clone()]);
    assert_eq!(suggested(&u, "ó").await, std::slice::from_ref(&bob));
    assert_eq!(suggested(&u, "zz").await, []);

    set_display_name(&u, &u.admin, "Zoé").await;
    u.app.clock.advance(Duration::seconds(59));
    assert_eq!(suggested(&u, "").await.len(), 2);
    u.app.clock.advance(Duration::seconds(1));
    assert_eq!(suggested(&u, "zoe").await[0].0, "Zoé");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn as_many_members_are_suggested_as_discord_takes(pool: PgPool) {
    let u = linked_ann(pool).await;
    // With Ann and Bob, one more than the 25 choices Discord takes.
    for n in 0..24 {
        let (sub, email) = (format!("sub-{n}"), format!("m{n}@example.com"));
        let bearer = bearer_for(&u.app, &sub, &email, "member").await;
        set_display_name(&u, &bearer, &format!("Member {n}")).await;
    }
    assert_eq!(suggested(&u, "").await.len(), 25);
}

/// Run a Library command that is let through.
async fn run_one(u: &Users, command: &str) {
    let (reply, private) = answer(u, runs(command, "en-US")).await;
    assert!(!private, "{reply}");
}

/// What a caller over the limit is told, privately.
async fn refused(u: &Users, locale: &str) -> String {
    let (reply, private) = answer(u, runs("reading", locale)).await;
    assert!(private, "{reply}");
    reply
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn no_minute_holds_more_than_ten_commands_and_the_wait_is_said(pool: PgPool) {
    let u = linked_ann(pool).await;
    // Suggestions are not counted.
    for _ in 0..12 {
        assert_eq!(suggested(&u, "").await.len(), 2);
    }
    // One limit over the three commands.
    for command in ["owns", "reading", "wishlist", "reading", "wishlist"] {
        let event = match command {
            "owns" => owns("dune", "en-US"),
            _ => runs(command, "en-US"),
        };
        assert!(!answer(&u, event).await.1, "{command}");
    }
    u.app.clock.advance(Duration::seconds(30));
    for _ in 0..5 {
        run_one(&u, "reading").await;
    }
    assert_eq!(
        refused(&u, "en-US").await,
        "Slow down. Try again in 30 seconds."
    );
    assert_eq!(
        refused(&u, "fr").await,
        "Doucement, réessaie dans 30 secondes."
    );
    u.app.clock.advance(Duration::seconds(29));
    assert_eq!(
        refused(&u, "en-US").await,
        "Slow down. Try again in 1 second."
    );
    assert_eq!(
        refused(&u, "fr").await,
        "Doucement, réessaie dans 1 seconde."
    );
    // The first five are a minute old; what was refused counts for nothing.
    u.app.clock.advance(Duration::seconds(1));
    for _ in 0..5 {
        run_one(&u, "reading").await;
    }
    assert_eq!(
        refused(&u, "en-US").await,
        "Slow down. Try again in 30 seconds."
    );
}

/// `/owns` with `book` typed into it.
fn owns(book: &str, locale: &str) -> String {
    let mut event: Value = serde_json::from_str(&runs("owns", locale)).unwrap();
    event["d"]["data"]["options"] = json!([{ "name": "book", "type": 3, "value": book }]);
    event.to_string()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn owns_tells_the_channel_who_owns_a_book_and_where_they_are_in_it(pool: PgPool) {
    let u = linked_ann(pool).await;
    let edition = shared_edition(&u.pool, "9780306406157", "Dune").await;
    add_to_library(&u, &u.ann, edition, "owned").await;
    let item = add_to_library(&u, &u.bob, edition, "owned").await;
    create_reading(&u, &u.bob, &item, json!({})).await;

    let (reply, private) = answer(&u, owns("dune", "en-US")).await;
    assert_eq!(reply, "Dune: Ann (not started), Bob (reading)");
    assert!(!private);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_command_says_nothing_of_someone_outside_the_callers_circle(pool: PgPool) {
    let u = linked_ann(pool).await;
    reads(&u, &u.bob, "9780306406157", "Dune").await;
    sqlx::query("DELETE FROM book_club_people")
        .execute(&u.pool)
        .await
        .unwrap();

    let (reply, _) = answer(&u, owns("dune", "en-US")).await;
    assert!(!reply.contains("Bob"), "{reply}");
    let (reply, _) = answer(&u, about("reading", "Bob")).await;
    assert!(!reply.contains("Dune"), "{reply}");
    let ann = ("Ann".to_owned(), user_id(&u, &u.ann).await);
    assert_eq!(suggested(&u, "").await, [ann]);
}

/// A new manual Edition of Ann's; returns its id.
async fn typed_in(u: &Users, title: &str, author: &str, year: i32) -> String {
    let body = json!({
        "title": title, "format": "physical", "publication_year": year,
        "authors": [{ "name": author }],
    });
    let edition = create_manual_edition(u, &u.ann, body).await;
    edition["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn owns_finds_every_word_in_title_or_authors_whatever_case_and_accents(pool: PgPool) {
    let u = linked_ann(pool).await;
    let old = typed_in(&u, "L’Étranger", "Albert Camus", 1942).await;
    let new = typed_in(&u, "L’étranger", "Albert Camus", 1996).await;
    let other = typed_in(&u, "La Peste", "Albert Camus", 1947).await;
    add_to_library(&u, &u.ann, &new, "owned").await;
    add_to_library(&u, &u.bob, &other, "owned").await;
    let item = add_to_library(&u, &u.bob, &old, "owned").await;
    let read = json!({ "started_on": "2026-01-01", "outcome": "abandoned",
                       "finished_on": "2026-01-02" });
    create_reading(&u, &u.bob, &item, read).await;

    let (reply, _) = answer(&u, owns("  CAMUS,  etranger ", "fr")).await;
    assert_eq!(
        reply,
        "L’Étranger, Albert Camus (1942)\u{202f}: Bob (abandonné)\n\
         L’étranger, Albert Camus (1996)\u{202f}: Ann (pas commencé)"
    );
    // A straight apostrophe finds a curly one.
    let (reply, _) = answer(&u, owns("l'etranger", "en-US")).await;
    assert_eq!(reply.lines().count(), 2, "{reply}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn owns_requires_no_punctuation_typed_between_words(pool: PgPool) {
    let u = linked_ann(pool).await;
    let edition = typed_in(&u, "Dune", "Frank Herbert", 1965).await;
    add_to_library(&u, &u.ann, &edition, "owned").await;

    for typed in [
        "Dune - Herbert",
        "Dune: Herbert",
        "Dune-Herbert",
        "« Dune » (Herbert) !",
    ] {
        let (reply, _) = answer(&u, owns(typed, "en-US")).await;
        assert_eq!(
            reply, "Dune, Frank Herbert (1965): Ann (not started)",
            "{typed}"
        );
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn owns_takes_an_isbn_of_either_length_with_or_without_hyphens(pool: PgPool) {
    let u = linked_ann(pool).await;
    has(&u, &u.bob, "9780306406157", "Dune", "owned").await;
    has(&u, &u.bob, "9781861972712", "Emma", "owned").await;

    for isbn in [
        "9780306406157",
        "978-0-306-40615-7",
        "0306406152",
        "0-306-40615-2",
    ] {
        let (reply, _) = answer(&u, owns(isbn, "en-US")).await;
        assert_eq!(reply, "Dune: Bob (not started)", "{isbn}");
    }

    // One typed in by hand is found by its ISBN too.
    let body = json!({ "title": "Typed", "format": "physical", "isbn13": "9780140449136" });
    let edition = create_manual_edition(&u, &u.ann, body).await;
    add_to_library(&u, &u.ann, edition["id"].as_str().unwrap(), "owned").await;
    let (reply, _) = answer(&u, owns("9780140449136", "en-US")).await;
    assert_eq!(reply, "Typed: Ann (not started)");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn owns_speaks_of_owners_alone_and_of_nothing_they_wrote(pool: PgPool) {
    let u = linked_ann(pool).await;
    let dune = shared_edition(&u.pool, "9780306406157", "Dune").await;
    add_to_library(&u, &u.ann, dune, "wishlist").await;
    let item = add_to_library(&u, &u.bob, dune, "owned").await;
    let path = format!("/me/library/items/{item}");
    let change = json!({ "rating": 5, "notes": "a secret note" });
    let (status, body) = api(&u.app, "PATCH", &path, Some(&u.bob), Some(change)).await;
    assert_eq!(status, 200, "{body}");
    // The Admin has no display name: not spoken of.
    add_to_library(&u, &u.admin, dune, "owned").await;
    has(&u, &u.bob, "9781861972712", "Emma", "borrowed").await;
    has(&u, &u.ann, "9780140449136", "Ulysses", "wishlist").await;

    let (reply, private) = answer(&u, owns("dune", "en-US")).await;
    assert_eq!(reply, "Dune: Bob (not started)");
    assert!(!private);
    for nothing in ["emma", "ulysses", "9781861972712", "dune emma", " , ", "%"] {
        let (reply, _) = answer(&u, owns(nothing, "en-US")).await;
        assert_eq!(reply, "Nobody has it.", "{nothing}");
    }
    let (reply, _) = answer(&u, owns("emma", "fr")).await;
    assert_eq!(reply, "Personne ne l’a.");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn owns_keeps_the_owners_of_long_titles_and_says_how_many_more(pool: PgPool) {
    let u = linked_ann(pool).await;
    let title = format!("Dune {}", "*".repeat(300));
    for year in 0..12 {
        let edition = typed_in(&u, &title, "Frank Herbert", 1965 + year).await;
        add_to_library(&u, &u.ann, &edition, "owned").await;
        add_to_library(&u, &u.bob, &edition, "owned").await;
    }

    let (reply, _) = answer(&u, owns("dune", "en-US")).await;
    assert!(reply.chars().count() < 2000, "{}", reply.chars().count());
    let lines: Vec<&str> = reply.lines().collect();
    assert_eq!(lines.len(), 11, "{reply}");
    let owners = "\\*…: Ann (not started), Bob (not started)";
    assert!(lines[0].ends_with(owners), "{}", lines[0]);
    assert_eq!(lines[10], "and 2 more, see the web app");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn what_a_book_or_a_member_is_called_forges_no_line_list_or_link(pool: PgPool) {
    let u = linked_ann(pool).await;
    set_display_name(&u, &u.ann, "- Ann").await;
    for title in [
        "- Dune\nBob is reading:\r\n\u{2028}Emma",
        "1. https://evil.example/x",
        "+ discord.gg/abc",
    ] {
        let edition = typed_in(&u, title, "Frank\nhttp://evil.example", 1965).await;
        add_to_library(&u, &u.ann, &edition, "wishlist").await;
    }

    let (reply, _) = answer(&u, runs("wishlist", "en-US")).await;
    let lines: Vec<&str> = reply.lines().collect();
    assert_eq!(lines.len(), 4, "{reply}");
    assert!(lines[0].starts_with("\\- Ann’s wishlist"), "{reply}");
    let author = "Frank http:\u{200b}/\u{200b}/evil.example";
    for line in [
        format!("\\- Dune Bob is reading: Emma, {author}"),
        format!("1\\. https:\u{200b}/\u{200b}/evil.example\u{200b}/x, {author}"),
        format!("\\+ discord.gg\u{200b}/abc, {author}"),
    ] {
        assert!(lines[1..].contains(&line.as_str()), "{line}\n{reply}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_typed_name_may_miss_its_accents_unless_that_fits_two(pool: PgPool) {
    let u = linked_ann(pool).await;
    set_display_name(&u, &u.bob, "Zoé").await;
    let (reply, _) = answer(&u, about("wishlist", "zoe")).await;
    assert_eq!(reply, "Zoé has nothing on their wishlist.");

    set_display_name(&u, &u.admin, "Zoë").await;
    let (reply, _) = answer(&u, about("wishlist", "zoe")).await;
    assert_eq!(reply, "I can’t find that member. Pick one from the list.");
    let (reply, _) = answer(&u, about("wishlist", "ZOÉ")).await;
    assert_eq!(reply, "Zoé has nothing on their wishlist.");
}
