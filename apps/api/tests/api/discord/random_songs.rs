//! Random Songs: when a Guild's next one is due, and what the timer does then.
//! The clock starts on 10 March 2025, before the Sessions signed in here, which
//! therefore still hold. Paris is then at UTC+1, and at UTC+2 from 30 March.

use serde_json::{Value, json};
use shelf_api::{discord::guild_settings, timer};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339, macros::datetime};
use twilight_model::id::Id;
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{method, path},
};

use super::{
    BOOK_GUILD, TOKEN, change_guild,
    commands::{accepted, connect, discord_hears_back, discord_takes_registrations, runs},
    guilds, hear,
};
use super::{posted_to, run_at};
use crate::support::{TestApp, Users, api, users_with_env};

const CHANNEL: &str = "42";
const MESSAGES: &str = "/discord/api/v10/channels/42/messages";
const START: OffsetDateTime = datetime!(2025-03-10 09:00 UTC);

async fn set(u: &Users, change: Value) -> Value {
    let guild = guilds(u).await[0].clone();
    let (status, body) = change_guild(u, &guild, change).await;
    assert_eq!(status, 200, "{body}");
    body
}

fn time_of(guild: &Value) -> Option<OffsetDateTime> {
    guild["next_song_at"]
        .as_str()
        .map(|at| OffsetDateTime::parse(at, &Rfc3339).unwrap())
}

async fn next_song(u: &Users) -> Option<OffsetDateTime> {
    time_of(&guilds(u).await[0])
}

/// The bot in the Book Club, Discord taking what it posts, at [`START`].
async fn a_bot(pool: PgPool) -> Users {
    let u = users_with_env(pool, &[TOKEN]).await;
    Mock::given(method("POST"))
        .and(path(MESSAGES))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&u.app.mock)
        .await;
    discord_hears_back(&u, accepted()).await;
    discord_takes_registrations(&u).await;
    u.app.clock.set(START);
    connect(&u).await;
    u
}

async fn a_song(u: &Users) {
    let song = json!({ "name": "Tune", "body": "La la la", "all_guilds": true, "guild_ids": [] });
    let (status, body) = api(&u.app, "POST", "/discord/songs", Some(&u.admin), Some(song)).await;
    assert_eq!(status, 201, "{body}");
}

/// A Song, and random Songs on in the Book Club: when the first is due.
async fn singing(pool: PgPool) -> (Users, OffsetDateTime) {
    let u = a_bot(pool).await;
    a_song(&u).await;
    let guild = set(
        &u,
        json!({ "songs_enabled": true, "post_channel_id": CHANNEL }),
    )
    .await;
    let due = time_of(&guild).expect("a time");
    (u, due)
}

/// What an app posted in the channel.
async fn posted(app: &TestApp) -> Vec<Value> {
    posted_to(app, MESSAGES).await
}

/// 8 to 12 days after `from`, between 12:00 and 20:00 in Paris.
fn assert_picked(at: OffsetDateTime, from: OffsetDateTime) {
    let days = (at.date() - from.date()).whole_days();
    assert!((8..=12).contains(&days), "{at} from {from}");
    let summer = at >= datetime!(2025-03-30 01:00 UTC);
    let in_paris = at.hour() + if summer { 2 } else { 1 };
    assert!((12..20).contains(&in_paris), "{at}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_time_is_picked_when_songs_are_turned_on_and_kept(pool: PgPool) {
    let u = a_bot(pool).await;
    assert_eq!(next_song(&u).await, None);

    let guild = set(&u, json!({ "songs_enabled": true })).await;
    let picked = time_of(&guild).expect("a time");
    assert_picked(picked, START);

    // Saying it again, another setting and a reload keep it.
    set(&u, json!({ "songs_enabled": true })).await;
    set(&u, json!({ "reactions_enabled": true })).await;
    u.app.clock.advance(Duration::minutes(6));
    timer::run_due(&u.app.state).await;
    assert_eq!(next_song(&u).await, Some(picked));

    let off = set(&u, json!({ "songs_enabled": false })).await;
    assert_eq!(off["next_song_at"], Value::Null);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_timer_picks_a_time_that_is_missing(pool: PgPool) {
    let (u, _) = singing(pool).await;
    sqlx::query("UPDATE guilds SET next_song_at = NULL")
        .execute(&u.pool)
        .await
        .unwrap();
    let now = START + Duration::minutes(6);
    let next = run_at(&u, now).await;

    let picked = next_song(&u).await.expect("a time");
    assert_picked(picked, now);
    assert_eq!(next, Some(picked));
    assert_eq!(posted(&u.app).await, [] as [Value; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_due_song_is_posted_once_and_the_next_one_picked(pool: PgPool) {
    let (u, due) = singing(pool).await;

    assert_eq!(run_at(&u, due - Duration::seconds(30)).await, Some(due));
    assert_eq!(posted(&u.app).await, [] as [Value; 0]);

    let next = run_at(&u, due).await;
    let picked = next_song(&u).await.expect("a time");
    assert_picked(picked, due);
    assert_eq!(next, Some(picked));
    assert_eq!(run_at(&u, due).await, Some(picked));

    let posted = posted(&u.app).await;
    assert_eq!(posted.len(), 1, "{posted:?}");
    assert_eq!(
        posted[0],
        json!({
            "content": "La la la",
            "nonce": posted[0]["nonce"],
            "enforce_nonce": true,
            "allowed_mentions": { "parse": [] },
        })
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn two_runs_at_once_post_one_song(pool: PgPool) {
    let (u, due) = singing(pool).await;
    u.app.clock.set(due);
    tokio::join!(timer::run_due(&u.app.state), timer::run_due(&u.app.state));
    assert_eq!(posted(&u.app).await.len(), 1);
}

/// Another process still holding the old time, as during a deploy, must not move
/// the new one, whether the Song was posted or skipped.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_process_behind_leaves_the_next_time_alone(pool: PgPool) {
    let (u, mut due) = singing(pool).await;
    let behind = TestApp::with_env(u.pool.clone(), &[TOKEN]).await;
    let guild = Id::new(BOOK_GUILD.parse().unwrap());
    for (case, late, silenced) in [
        ("posted", Duration::ZERO, false),
        ("late", Duration::hours(3), false),
        ("silenced", Duration::ZERO, true),
    ] {
        let now = due + late;
        behind.clock.set(now);
        // Not yet read again: it holds the time the other run is about to take.
        sqlx::query("UPDATE guilds SET silenced_until = $1")
            .bind(silenced.then(|| now + Duration::hours(1)))
            .execute(&u.pool)
            .await
            .unwrap();
        let held = guild_settings(&behind.state, guild).await.unwrap().unwrap();
        assert_eq!(held.next_song_at, Some(due), "{case}");

        run_at(&u, now).await;
        let picked = next_song(&u).await.expect("a time");
        assert_ne!(picked, due, "{case}");
        timer::run_due(&behind.state).await;

        assert_eq!(next_song(&u).await, Some(picked), "{case}");
        assert_eq!(posted(&behind).await, [] as [Value; 0], "{case}");
        due = picked;
    }
    assert_eq!(posted(&u.app).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_second_song_the_same_day_is_a_message_of_its_own(pool: PgPool) {
    let (u, due) = singing(pool.clone()).await;
    run_at(&u, due).await;
    // Past what is held, so that the time written here is read.
    let again = due + Duration::minutes(10);
    sqlx::query("UPDATE guilds SET next_song_at = $1")
        .bind(again)
        .execute(&pool)
        .await
        .unwrap();
    run_at(&u, again).await;

    let posted = posted(&u.app).await;
    assert_eq!(posted.len(), 2, "{posted:?}");
    assert_ne!(posted[0]["nonce"], posted[1]["nonce"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_song_more_than_two_hours_late_is_skipped(pool: PgPool) {
    let (u, due) = singing(pool).await;
    run_at(&u, due + Duration::hours(2) - Duration::seconds(30)).await;
    assert_eq!(posted(&u.app).await.len(), 1);

    let due = next_song(&u).await.expect("a time");
    let now = due + Duration::hours(2) + Duration::seconds(30);
    let next = run_at(&u, now).await;
    assert_eq!(posted(&u.app).await.len(), 1);
    let picked = next_song(&u).await.expect("a time");
    assert_picked(picked, now);
    assert_eq!(next, Some(picked));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn shh_skips_a_song_and_never_a_birthday(pool: PgPool) {
    let (u, due) = singing(pool).await;
    let guild = set(&u, json!({ "birthdays_enabled": true })).await;
    let birthday = json!({
        "name": "Plum", "month": u8::from(due.month()), "day": due.day(),
        "body": "Cake", "guild_ids": [guild["id"]],
    });

    u.app.clock.set(due - Duration::hours(1));
    hear(&u, runs("shh", "en-US")).await;
    // The silence alone moves nothing.
    assert_eq!(next_song(&u).await, Some(due));

    let path = "/discord/birthdays";
    let (status, body) = api(&u.app, "POST", path, Some(&u.admin), Some(birthday)).await;
    assert_eq!(status, 201, "{body}");
    run_at(&u, due).await;

    let texts: Vec<Value> = posted(&u.app).await;
    assert_eq!(texts.len(), 1, "{texts:?}");
    assert_eq!(texts[0]["content"], "Cake");
    assert_picked(next_song(&u).await.expect("a time"), due);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_song_due_during_a_silence_is_skipped_however_late_it_is_processed(pool: PgPool) {
    let (u, due) = singing(pool).await;
    sqlx::query("UPDATE guilds SET silenced_until = $1")
        .bind(due + Duration::minutes(1))
        .execute(&u.app.db)
        .await
        .unwrap();

    run_at(&u, due + Duration::minutes(30)).await;

    assert_eq!(posted(&u.app).await.len(), 0);
    assert_picked(next_song(&u).await.expect("a time"), due);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn with_no_channel_or_no_song_the_time_still_moves_on(pool: PgPool) {
    let u = a_bot(pool).await;
    let guild = set(&u, json!({ "songs_enabled": true })).await;
    let mut due = time_of(&guild).expect("a time");

    // No channel.
    a_song(&u).await;
    run_at(&u, due).await;
    let picked = next_song(&u).await.expect("a time");
    assert_picked(picked, due);
    due = picked;

    // No Song: not even the confused GIF.
    set(&u, json!({ "post_channel_id": CHANNEL })).await;
    sqlx::query("DELETE FROM songs")
        .execute(&u.pool)
        .await
        .unwrap();
    u.app.clock.set(due);
    u.app.clock.advance(Duration::minutes(6));
    timer::run_due(&u.app.state).await;
    assert_picked(next_song(&u).await.expect("a time"), due);
    assert_eq!(posted(&u.app).await, [] as [Value; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_picks_another_time(pool: PgPool) {
    let (u, due) = singing(pool).await;
    let id = guilds(&u).await[0]["id"].as_str().unwrap().to_owned();
    let path = format!("/discord/guilds/{id}/next-song");
    let reset =
        async |token: Option<&str>, path: &str| api(&u.app, "POST", path, token, None).await;

    assert_eq!(reset(None, &path).await.0, 401);
    assert_eq!(reset(Some(&u.ann), &path).await.0, 403);
    assert_eq!(next_song(&u).await, Some(due));

    // Far enough on that the new time cannot be the old one.
    let now = START + Duration::days(30);
    u.app.clock.set(now);
    let (status, guild) = reset(Some(&u.admin), &path).await;
    assert_eq!(status, 200, "{guild}");
    let picked = time_of(&guild).expect("a time");
    assert_picked(picked, now);
    assert_eq!(next_song(&u).await, Some(picked));
    // The timer has it at once.
    assert_eq!(timer::run_due(&u.app.state).await, Some(picked));

    set(&u, json!({ "songs_enabled": false })).await;
    let (status, guild) = reset(Some(&u.admin), &path).await;
    assert_eq!((status, &guild["next_song_at"]), (200, &Value::Null));

    let unknown = "/discord/guilds/01936f7e-0000-7000-8000-000000000999/next-song";
    let (status, body) = reset(Some(&u.admin), unknown).await;
    assert_eq!((status, &body["code"]), (404, &json!("not_found")));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_song_surely_not_posted_keeps_its_time(pool: PgPool) {
    let (u, due) = singing(pool).await;
    u.app.mock.reset().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({ "message": "" })))
        .mount(&u.app.mock)
        .await;

    run_at(&u, due).await;

    assert_eq!(posted(&u.app).await.len(), 1);
    assert_eq!(next_song(&u).await, Some(due));
}
