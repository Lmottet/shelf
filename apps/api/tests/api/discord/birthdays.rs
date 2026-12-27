//! Birthdays: what Admins write, and what the bot posts when the timer runs
//! what is due. Dates are in 2024 and 2025, before the Sessions signed in here,
//! which therefore still hold.

use futures_util::FutureExt as _;
use serde_json::{Value, json};
use shelf_api::{discord::guild_settings, timer};
use sqlx::PgPool;
use time::{OffsetDateTime, macros::datetime};
use twilight_model::id::Id;
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{method, path},
};

use super::{BOOK_GUILD, TOKEN, guild_create, guild_delete, guilds, hear};
use super::{create, list, run_at};
use crate::support::{TestApp, Users, api, users, users_with_env};

const BIRTHDAYS: &str = "/discord/birthdays";
const CHESS_GUILD: &str = "100000000000000002";
/// The channel for timed posts chosen in each Guild.
const BOOK_CHANNEL: &str = "42";
const CHESS_CHANNEL: &str = "43";

/// 08:00 in Paris on 10 March 2025.
const EIGHT: OffsetDateTime = datetime!(2025-03-10 07:00 UTC);

fn birthday(name: &str, month: u8, day: u8, guild_ids: &[&Value]) -> Value {
    json!({
        "name": name, "month": month, "day": day,
        "body": format!("Happy birthday {name}!"), "guild_ids": guild_ids,
    })
}

fn one(birthday: &Value) -> String {
    format!("{BIRTHDAYS}/{}", birthday["id"].as_str().unwrap())
}

async fn set(u: &Users, guild: &Value, settings: Value) {
    let path = format!("/discord/guilds/{}", guild.as_str().unwrap());
    let (status, body) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(settings)).await;
    assert_eq!(status, 200, "{body}");
}

/// A Guild the bot is in, with Birthdays on and `channel` for its posts.
async fn a_guild(u: &Users, discord_id: &str, channel: &str) -> Value {
    hear(u, guild_create(discord_id, "A club")).await;
    let guild = guilds(u)
        .await
        .into_iter()
        .find(|guild| guild["discord_id"] == discord_id)
        .unwrap();
    let settings = json!({ "birthdays_enabled": true, "post_channel_id": channel });
    set(u, &guild["id"], settings).await;
    guild["id"].clone()
}

fn messages_route(channel: &str) -> String {
    format!("/discord/api/v10/channels/{channel}/messages")
}

async fn discord_takes(app: &TestApp, channel: &str, status: u16) {
    Mock::given(method("POST"))
        .and(path(messages_route(channel)))
        .respond_with(ResponseTemplate::new(status).set_body_json(json!({})))
        .mount(&app.mock)
        .await;
}

/// An Admin, and a bot in the Book Club with Birthdays on.
async fn a_club(pool: PgPool) -> (Users, Value) {
    let u = users_with_env(pool, &[TOKEN]).await;
    let book = a_guild(&u, BOOK_GUILD, BOOK_CHANNEL).await;
    discord_takes(&u.app, BOOK_CHANNEL, 200).await;
    (u, book)
}

/// What was posted, as (channel, body), in order.
async fn posts(app: &TestApp) -> Vec<(String, Value)> {
    let requests = app.mock.received_requests().await.unwrap();
    requests
        .iter()
        .filter_map(|request| {
            let channel = request
                .url
                .path()
                .strip_prefix("/discord/api/v10/channels/")?
                .strip_suffix("/messages")?;
            Some((channel.to_owned(), request.body_json().unwrap()))
        })
        .collect()
}

async fn texts(app: &TestApp) -> Vec<String> {
    let posts = posts(app).await;
    posts
        .iter()
        .map(|(_, body)| body["content"].as_str().unwrap().to_owned())
        .collect()
}

/// The wire keeps whole seconds here; the zone rules answer no finer.
fn second(at: Option<OffsetDateTime>) -> Option<i64> {
    at.map(OffsetDateTime::unix_timestamp)
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_birthday_is_posted_once_at_eight_in_paris(pool: PgPool) {
    let (u, book) = a_club(pool).await;
    create(&u, BIRTHDAYS, birthday("Plum", 3, 10, &[&book])).await;

    let before = EIGHT - time::Duration::seconds(30);
    assert_eq!(second(run_at(&u, before).await), second(Some(EIGHT)));
    assert_eq!(posts(&u.app).await, []);

    let next_year = datetime!(2026-03-10 07:00 UTC);
    assert_eq!(second(run_at(&u, EIGHT).await), second(Some(next_year)));
    assert_eq!(second(run_at(&u, EIGHT).await), second(Some(next_year)));

    let posted = posts(&u.app).await;
    assert_eq!(posted.len(), 1, "{posted:?}");
    let (channel, body) = &posted[0];
    assert_eq!(channel, BOOK_CHANNEL);
    let nonce = body["nonce"].as_str().expect("a nonce");
    assert!((1..=25).contains(&nonce.len()), "{nonce}");
    assert_eq!(
        *body,
        json!({
            "content": "Happy birthday Plum!",
            "nonce": nonce,
            "enforce_nonce": true,
            "allowed_mentions": { "parse": [] },
        })
    );
    let requests = u.app.mock.received_requests().await.unwrap();
    let sent = requests.last().unwrap();
    assert_eq!(sent.headers["content-type"], "application/json");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn one_written_after_eight_on_its_day_is_posted_at_once(pool: PgPool) {
    let (u, book) = a_club(pool).await;
    u.app.clock.set(EIGHT + time::Duration::hours(3));
    assert_eq!(timer::run_due(&u.app.state).await, None);

    create(&u, BIRTHDAYS, birthday("Plum", 3, 10, &[&book])).await;
    timer::run_due(&u.app.state).await;

    assert_eq!(texts(&u.app).await, ["Happy birthday Plum!"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_late_birthday_is_posted_until_midnight_in_paris_then_skipped(pool: PgPool) {
    let (u, book) = a_club(pool).await;
    create(&u, BIRTHDAYS, birthday("Plum", 3, 10, &[&book])).await;
    create(&u, BIRTHDAYS, birthday("Fig", 7, 10, &[&book])).await;

    // 23:59 on 10 March.
    run_at(&u, datetime!(2025-03-10 22:59 UTC)).await;
    assert_eq!(texts(&u.app).await, ["Happy birthday Plum!"]);

    // Midnight after 10 July, summer time: skipped, and next year is next.
    let next = run_at(&u, datetime!(2025-07-10 22:00 UTC)).await;
    assert_eq!(second(next), second(Some(datetime!(2026-03-10 07:00 UTC))));
    assert_eq!(texts(&u.app).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn summer_time_moves_eight_in_paris(pool: PgPool) {
    let (u, book) = a_club(pool).await;
    create(&u, BIRTHDAYS, birthday("Fig", 7, 10, &[&book])).await;

    let eight = datetime!(2025-07-10 06:00 UTC);
    let next = run_at(&u, eight - time::Duration::minutes(1)).await;
    assert_eq!(second(next), second(Some(eight)));
    run_at(&u, eight).await;
    assert_eq!(texts(&u.app).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_29th_of_february_is_posted_on_the_28th_in_other_years(pool: PgPool) {
    let (u, book) = a_club(pool).await;
    create(&u, BIRTHDAYS, birthday("Leap", 2, 29, &[&book])).await;

    // 2024 has the day: nothing on the 28th, then the post on the 29th.
    let next = run_at(&u, datetime!(2024-02-28 12:00 UTC)).await;
    assert_eq!(second(next), second(Some(datetime!(2024-02-29 07:00 UTC))));
    assert_eq!(posts(&u.app).await, []);
    let next = run_at(&u, datetime!(2024-02-29 07:00 UTC)).await;
    assert_eq!(second(next), second(Some(datetime!(2025-02-28 07:00 UTC))));
    assert_eq!(texts(&u.app).await.len(), 1);

    run_at(&u, datetime!(2025-02-28 07:00 UTC)).await;
    assert_eq!(texts(&u.app).await.len(), 2);
    run_at(&u, datetime!(2025-03-01 07:00 UTC)).await;
    assert_eq!(texts(&u.app).await.len(), 2);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn each_birthday_in_each_guild_is_a_message_of_its_own(pool: PgPool) {
    let (u, book) = a_club(pool.clone()).await;
    let chess = a_guild(&u, CHESS_GUILD, CHESS_CHANNEL).await;
    discord_takes(&u.app, CHESS_CHANNEL, 200).await;
    create(&u, BIRTHDAYS, birthday("Plum", 3, 10, &[&book, &chess])).await;
    create(&u, BIRTHDAYS, birthday("Fig", 3, 10, &[&book])).await;
    // `/shh` never skips Birthdays.
    sqlx::query("UPDATE guilds SET silenced_until = '2100-01-01'")
        .execute(&pool)
        .await
        .unwrap();

    run_at(&u, EIGHT).await;

    let posted: Vec<(String, Value)> = posts(&u.app).await;
    let said: Vec<(&str, &str)> = posted
        .iter()
        .map(|(channel, body)| (channel.as_str(), body["content"].as_str().unwrap()))
        .collect();
    assert_eq!(
        said,
        [
            (BOOK_CHANNEL, "Happy birthday Fig!"),
            (BOOK_CHANNEL, "Happy birthday Plum!"),
            (CHESS_CHANNEL, "Happy birthday Plum!"),
        ]
    );
    let mut nonces: Vec<&str> = posted
        .iter()
        .map(|(_, body)| body["nonce"].as_str().unwrap())
        .collect();
    nonces.sort_unstable();
    nonces.dedup();
    assert_eq!(nonces.len(), 3, "one nonce a message");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_guild_with_birthdays_off_gets_none(pool: PgPool) {
    let (u, book) = a_club(pool).await;
    create(&u, BIRTHDAYS, birthday("Plum", 3, 10, &[&book])).await;
    set(&u, &book, json!({ "birthdays_enabled": false })).await;

    run_at(&u, EIGHT).await;
    assert_eq!(posts(&u.app).await, []);

    // Turned on the same day.
    set(&u, &book, json!({ "birthdays_enabled": true })).await;
    timer::run_due(&u.app.state).await;
    assert_eq!(texts(&u.app).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn with_no_channel_nothing_is_claimed_so_choosing_one_that_day_posts(pool: PgPool) {
    let (u, book) = a_club(pool).await;
    create(&u, BIRTHDAYS, birthday("Plum", 3, 10, &[&book])).await;
    set(&u, &book, json!({ "post_channel_id": null })).await;

    run_at(&u, EIGHT).await;
    assert_eq!(posts(&u.app).await, []);

    set(&u, &book, json!({ "post_channel_id": BOOK_CHANNEL })).await;
    timer::run_due(&u.app.state).await;
    assert_eq!(texts(&u.app).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_left_guild_gets_nothing(pool: PgPool) {
    let (u, book) = a_club(pool).await;
    create(&u, BIRTHDAYS, birthday("Plum", 3, 10, &[&book])).await;
    // The settings are read, and then the bot is removed.
    u.app.clock.set(EIGHT - time::Duration::minutes(1));
    let id = Id::new(BOOK_GUILD.parse().unwrap());
    let read = guild_settings(&u.app.state, id).await.unwrap();
    assert!(read.is_some_and(|guild| guild.birthdays_enabled));
    hear(&u, guild_delete(BOOK_GUILD)).await;

    run_at(&u, EIGHT).await;

    assert_eq!(posts(&u.app).await, []);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_channel_discord_refuses_loses_that_post_and_no_other(pool: PgPool) {
    let u = users_with_env(pool, &[TOKEN]).await;
    let book = a_guild(&u, BOOK_GUILD, BOOK_CHANNEL).await;
    let chess = a_guild(&u, CHESS_GUILD, CHESS_CHANNEL).await;
    discord_takes(&u.app, BOOK_CHANNEL, 403).await;
    discord_takes(&u.app, CHESS_CHANNEL, 200).await;
    create(&u, BIRTHDAYS, birthday("Plum", 3, 10, &[&book, &chess])).await;

    run_at(&u, EIGHT).await;
    timer::run_due(&u.app.state).await;

    let channels: Vec<String> = posts(&u.app).await.into_iter().map(|(c, _)| c).collect();
    assert_eq!(channels, [BOOK_CHANNEL, CHESS_CHANNEL], "tried once each");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn two_processes_running_at_once_post_it_once(pool: PgPool) {
    let (u, book) = a_club(pool.clone()).await;
    let other = TestApp::with_env(pool, &[TOKEN]).await;
    discord_takes(&other, BOOK_CHANNEL, 200).await;
    create(&u, BIRTHDAYS, birthday("Plum", 3, 10, &[&book])).await;
    u.app.clock.set(EIGHT);
    other.clock.set(EIGHT);

    tokio::join!(timer::run_due(&u.app.state), timer::run_due(&other.state));

    let posted = texts(&u.app).await.len() + texts(&other).await.len();
    assert_eq!(posted, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn without_a_bot_nothing_is_due(pool: PgPool) {
    let u = users(pool).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    let book = guilds(&u).await[0]["id"].clone();
    set(
        &u,
        &book,
        json!({ "birthdays_enabled": true, "post_channel_id": "42" }),
    )
    .await;
    create(&u, BIRTHDAYS, birthday("Plum", 3, 10, &[&book])).await;

    assert_eq!(run_at(&u, EIGHT).await, None);
}

/// Whether the timer has been told to look again, since last asked.
fn woken(u: &Users) -> bool {
    u.app.state.timer_wake.notified().now_or_never().is_some()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn what_changes_what_is_due_wakes_the_timer(pool: PgPool) {
    let (u, book) = a_club(pool.clone()).await;
    assert!(woken(&u), "a join and a setting");
    assert!(!woken(&u));

    let plum = create(&u, BIRTHDAYS, birthday("Plum", 3, 10, &[&book])).await;
    assert!(woken(&u), "a new Birthday");
    let next = birthday("Plum", 3, 11, &[&book]);
    let (status, body) = api(&u.app, "PUT", &one(&plum), Some(&u.admin), Some(next)).await;
    assert_eq!(status, 200, "{body}");
    assert!(woken(&u), "an edit");
    set(&u, &book, json!({ "birthdays_enabled": false })).await;
    assert!(woken(&u), "a setting");
    hear(&u, guild_delete(BOOK_GUILD)).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    assert!(woken(&u), "a Guild that comes back");
    let (status, body) = api(&u.app, "DELETE", &one(&plum), Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");
    assert!(woken(&u), "a deletion");

    // A change the API did not make, found when the content is read again.
    create(&u, BIRTHDAYS, birthday("Fig", 3, 10, &[&book])).await;
    assert!(woken(&u));
    sqlx::query("UPDATE birthdays SET day = 12")
        .execute(&pool)
        .await
        .unwrap();
    u.app.clock.advance(time::Duration::minutes(5));
    timer::run_due(&u.app.state).await;
    assert!(woken(&u), "the reload");
}

// ---- The Admin API ------------------------------------------------------------

/// An Admin, two Users and the Book Club.
async fn a_book_club(pool: PgPool) -> (Users, Value) {
    let u = users(pool).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    let book = guilds(&u).await[0]["id"].clone();
    (u, book)
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn birthdays_are_listed_through_the_year_replaced_and_deleted(pool: PgPool) {
    let (u, book) = a_book_club(pool).await;
    let mut typed = birthday("  Plum ", 11, 2, &[&book, &book]);
    typed["body"] = " Cake!\nCake! ".into();
    let plum = create(&u, BIRTHDAYS, typed).await;
    let zoe = create(&u, BIRTHDAYS, birthday("Zoe", 2, 29, &[&book])).await;
    let ann = create(&u, BIRTHDAYS, birthday("ann", 2, 29, &[&book])).await;
    // A name is not unique.
    let twin = create(&u, BIRTHDAYS, birthday("Plum", 12, 31, &[&book])).await;

    assert_eq!(
        plum,
        json!({
            "id": plum["id"], "name": "Plum", "month": 11, "day": 2,
            "body": "Cake!\nCake!", "guild_ids": [book],
        })
    );
    assert_eq!(
        list(&u, BIRTHDAYS).await,
        [ann.clone(), zoe.clone(), plum.clone(), twin.clone()]
    );

    let next = birthday("Pear", 1, 5, &[&book]);
    let (status, body) = api(
        &u.app,
        "PUT",
        &one(&plum),
        Some(&u.admin),
        Some(next.clone()),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        (&body["name"], &body["month"]),
        (&next["name"], &next["month"])
    );
    assert_eq!(list(&u, BIRTHDAYS).await, [body, ann, zoe, twin]);

    let (status, body) = api(&u.app, "DELETE", &one(&plum), Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(list(&u, BIRTHDAYS).await.len(), 3);
    for (method, body) in [("DELETE", None), ("PUT", Some(next))] {
        let (status, answer) = api(&u.app, method, &one(&plum), Some(&u.admin), body).await;
        assert_eq!(status, 404, "{method}: {answer}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_admin_reads_or_writes_birthdays(pool: PgPool) {
    let (u, book) = a_book_club(pool).await;
    let plum = create(&u, BIRTHDAYS, birthday("Plum", 3, 10, &[&book])).await;
    let one = one(&plum);
    let next = birthday("Pear", 1, 5, &[&book]);
    let calls = [
        ("GET", BIRTHDAYS, None),
        ("POST", BIRTHDAYS, Some(next.clone())),
        ("PUT", one.as_str(), Some(next)),
        ("DELETE", one.as_str(), None),
    ];
    for (method, path, body) in calls {
        for (bearer, expected) in [(None, 401), (Some(u.ann.as_str()), 403)] {
            let (status, answer) = api(&u.app, method, path, bearer, body.clone()).await;
            assert_eq!(status, expected, "{method} {path}: {answer}");
        }
    }
    assert_eq!(list(&u, BIRTHDAYS).await, [plum]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_birthday_is_held_to_its_limits(pool: PgPool) {
    let (u, book) = a_book_club(pool.clone()).await;
    let mut longest = birthday(&"é".repeat(50), 4, 30, &[&book]);
    longest["body"] = "🎂".repeat(2000).into();
    create(&u, BIRTHDAYS, longest).await;

    let with = |field: &str, value: Value| {
        let mut birthday = birthday("Plum", 3, 10, &[&book]);
        birthday[field] = value;
        birthday
    };
    let unknown = json!(["01936f7e-0000-7000-8000-000000000999"]);
    for birthday in [
        with("name", "  ".into()),
        with("name", "a".repeat(51).into()),
        with("name", "two\nlines".into()),
        with("body", " \n ".into()),
        with("body", "a".repeat(2001).into()),
        birthday("Plum", 4, 31, &[&book]),
        birthday("Plum", 2, 30, &[&book]),
        birthday("Plum", 0, 1, &[&book]),
        birthday("Plum", 13, 1, &[&book]),
        birthday("Plum", 1, 0, &[&book]),
        birthday("Plum", 3, 10, &[]),
        with("guild_ids", unknown),
        // There is no "all Guilds".
        with("all_guilds", true.into()),
    ] {
        let (status, body) = api(&u.app, "POST", BIRTHDAYS, Some(&u.admin), Some(birthday)).await;
        assert_eq!(
            (status, &body["code"]),
            (422, &json!("validation")),
            "{body}"
        );
    }
    assert_eq!(list(&u, BIRTHDAYS).await.len(), 1);

    // The database says the same.
    for (name, month, day, body) in [
        ("", 1, 1, "x"),
        ("a", 2, 30, "x"),
        ("a", 4, 31, "x"),
        ("a", 13, 1, "x"),
        ("a", 1, 1, ""),
    ] {
        let refused = sqlx::query(
            "INSERT INTO birthdays (id, name, month, day, body, created_at, updated_at)
             VALUES (gen_random_uuid(), $1, $2, $3, $4, now(), now())",
        )
        .bind(name)
        .bind(month)
        .bind(day)
        .bind(body)
        .execute(&pool)
        .await;
        let error = refused.unwrap_err();
        let code = error
            .as_database_error()
            .and_then(sqlx::error::DatabaseError::code);
        assert_eq!(code.as_deref(), Some("23514"), "{error}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_birthday_whose_guilds_were_all_deleted_is_posted_nowhere(pool: PgPool) {
    let (u, book) = a_club(pool).await;
    create(&u, BIRTHDAYS, birthday("Plum", 3, 10, &[&book])).await;
    hear(&u, guild_delete(BOOK_GUILD)).await;
    let path = format!("/discord/guilds/{}", book.as_str().unwrap());
    let (status, body) = api(&u.app, "DELETE", &path, Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");

    assert_eq!(list(&u, BIRTHDAYS).await[0]["guild_ids"], json!([]));
    assert_eq!(run_at(&u, EIGHT).await, None);
    assert_eq!(posts(&u.app).await, []);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn what_another_process_changed_is_what_is_posted(pool: PgPool) {
    let (u, book) = a_club(pool.clone()).await;
    u.app.clock.set(EIGHT - time::Duration::MINUTE);
    create(&u, BIRTHDAYS, birthday("Ann", 3, 10, &[&book])).await;
    create(&u, BIRTHDAYS, birthday("Ben", 3, 10, &[&book])).await;
    // Behind what this process holds, as during a deploy.
    sqlx::query("UPDATE birthdays SET body = 'New words' WHERE name = 'Ann'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE birthdays SET day = 11 WHERE name = 'Ben'")
        .execute(&pool)
        .await
        .unwrap();

    run_at(&u, EIGHT).await;

    assert_eq!(texts(&u.app).await, ["New words"]);
}

/// Discord answers these statuses in turn, then takes what it is sent.
async fn discord_answers(app: &TestApp, channel: &str, statuses: &[u16]) {
    app.mock.reset().await;
    for (priority, &status) in (1..).zip(statuses) {
        Mock::given(method("POST"))
            .and(path(messages_route(channel)))
            .respond_with(ResponseTemplate::new(status).set_body_json(json!({ "message": "" })))
            .up_to_n_times(1)
            .with_priority(priority)
            .mount(&app.mock)
            .await;
    }
    discord_takes(app, channel, 200).await;
}

/// A Birthday due at `EIGHT`, and Discord answering `statuses` first.
async fn a_due_birthday(pool: PgPool, statuses: &[u16]) -> Users {
    let (u, book) = a_club(pool).await;
    u.app.clock.set(EIGHT - time::Duration::MINUTE);
    create(&u, BIRTHDAYS, birthday("Ann", 3, 10, &[&book])).await;
    discord_answers(&u.app, BOOK_CHANNEL, statuses).await;
    u
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_send_in_doubt_is_tried_again_with_the_same_nonce(pool: PgPool) {
    let u = a_due_birthday(pool, &[503]).await;

    run_at(&u, EIGHT).await;

    let sent = posts(&u.app).await;
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(sent[0], sent[1]);
    assert_eq!(sent[0].1["enforce_nonce"], true);
}

/// Discord answers `statuses`, and an hour later nothing more is sent.
async fn is_never_sent_later(pool: PgPool, statuses: &[u16]) {
    let u = a_due_birthday(pool, statuses).await;
    run_at(&u, EIGHT).await;
    assert_eq!(posts(&u.app).await.len(), statuses.len());

    run_at(&u, EIGHT + time::Duration::HOUR).await;

    assert_eq!(posts(&u.app).await.len(), statuses.len());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_birthday_that_may_have_arrived_is_never_sent_later(pool: PgPool) {
    is_never_sent_later(pool, &[503, 503, 503]).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_refusal_after_a_doubt_leaves_the_doubt(pool: PgPool) {
    is_never_sent_later(pool, &[503, 401]).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_birthday_surely_not_posted_gives_its_claim_back(pool: PgPool) {
    // A refused token: the next process, with a good one, posts it.
    let u = a_due_birthday(pool.clone(), &[401]).await;

    run_at(&u, EIGHT).await;

    assert_eq!(posts(&u.app).await.len(), 1);
    let claims: i64 = sqlx::query_scalar("SELECT count(*) FROM timed_posts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(claims, 0);
}
