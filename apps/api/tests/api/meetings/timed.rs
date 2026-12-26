//! Answer requests and Reminders: the pushes a Meeting's date plans, at 20:00
//! Europe/Paris, to Users chosen by their Answer when they are sent.

use serde_json::{Value, json};
use shelf_api::timer;
use sqlx::PgPool;
use time::{Duration, OffsetDateTime, macros::datetime};

use super::{
    create, edit, path,
    pushes::{Accepting, NOW, cancel, club, expo, phone, run_at},
};
use crate::support::*;

/// The timed pushes of a run, as who got which kind.
async fn timed_at(u: &Users, at: OffsetDateTime) -> Vec<(String, String)> {
    let mut got = Vec::new();
    for message in run_at(u, at).await {
        let kind = message["data"]["kind"].as_str().unwrap();
        if kind == "answer_request" || kind == "reminder" {
            let to = message["to"].as_str().unwrap();
            got.push((to.to_owned(), kind.to_owned()));
        }
    }
    got
}

fn got(pushes: &[(&str, &str)]) -> Vec<(String, String)> {
    pushes
        .iter()
        .map(|(name, kind)| (phone(name), (*kind).to_owned()))
        .collect()
}

fn requests_to_all() -> Vec<(String, String)> {
    got(&[
        ("admin", "answer_request"),
        ("ann", "answer_request"),
        ("bob", "answer_request"),
    ])
}

/// A Meeting created at `at`, its announcement gone out.
async fn planned(u: &Users, at: OffsetDateTime, starts_at: &str) -> Value {
    u.app.clock.set(at);
    let meeting = create(u, json!({ "starts_at": starts_at })).await;
    run_at(u, at).await;
    meeting
}

/// Thursday 14 March at 19:00 Paris, announced at [`NOW`].
async fn march(u: &Users) -> Value {
    expo(&u.app.mock, Accepting).await;
    planned(u, NOW, "2030-03-14T18:00:00Z").await
}

async fn answer(u: &Users, token: &str, meeting: &Value, going: bool) {
    let url = format!("{}/answer", path(meeting));
    let body = json!({ "going": going });
    let (status, _) = api(&u.app, "PUT", &url, Some(token), Some(body)).await;
    assert_eq!(status, 200);
}

const J7: OffsetDateTime = datetime!(2030-03-07 19:00 UTC);
const J3: OffsetDateTime = datetime!(2030-03-11 19:00 UTC);
const J1: OffsetDateTime = datetime!(2030-03-13 19:00 UTC);

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn those_yet_to_answer_are_asked_and_those_going_reminded(pool: PgPool) {
    let u = club(pool).await;
    let meeting = march(&u).await;

    u.app.clock.set(J7 - Duration::hours(1));
    assert_eq!(timer::run_due(&u.app.state).await, Some(J7));
    let sent = run_at(&u, J7).await;
    assert_eq!(
        sent[2],
        json!({
            "to": phone("bob"),
            "title": "Are you going to the Meeting?",
            "body": "Thursday 14 March at 19:00",
            "channelId": "answer-requests",
            "priority": "normal",
            "data": { "meeting_id": meeting["id"], "kind": "answer_request" },
        })
    );
    assert_eq!(sent.len(), 3, "the Admin who created it is asked too");

    answer(&u, &u.ann, &meeting, true).await;
    answer(&u, &u.bob, &meeting, false).await;
    assert_eq!(timed_at(&u, J3).await, got(&[("admin", "answer_request")]));

    u.app.clock.set(J1);
    let sent = run_at(&u, J1).await;
    assert_eq!(sent.len(), 2, "not going gets nothing");
    assert_eq!(sent[0]["data"]["kind"], "answer_request");
    assert_eq!(
        sent[1],
        json!({
            "to": phone("ann"),
            "title": "Rappel de rencontre",
            "body": "Jeudi 14 mars à 19:00",
            "channelId": "reminders",
            "priority": "normal",
            "data": { "meeting_id": meeting["id"], "kind": "reminder" },
        })
    );
    assert_eq!(timed_at(&u, J1 + Duration::hours(1)).await, got(&[]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn twenty_hundred_paris_holds_through_the_week_of_a_dst_change(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    // Wednesday 3 April; the clocks go forward on 31 March.
    let announced = datetime!(2030-03-20 12:00 UTC);
    // A Session idle since [`NOW`] would have expired by April.
    u.app.clock.set(announced);
    for token in [&u.ann, &u.bob] {
        api(&u.app, "GET", "/me", Some(token), None).await;
    }
    planned(&u, announced, "2030-04-03T17:00:00Z").await;

    for instant in [
        datetime!(2030-03-27 19:00 UTC),
        datetime!(2030-03-31 18:00 UTC),
        datetime!(2030-04-02 18:00 UTC),
    ] {
        u.app.clock.set(instant - Duration::minutes(10));
        assert_eq!(timer::run_due(&u.app.state).await, Some(instant));
        assert_eq!(timed_at(&u, instant).await, requests_to_all());
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_meeting_two_days_ahead_is_not_asked_about_for_days_gone_by(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    planned(&u, datetime!(2030-03-12 12:00 UTC), "2030-03-14T18:00:00Z").await;

    // J-7 and J-3 were past; J-1 is more than 24 hours after the announcement.
    assert_eq!(timed_at(&u, J1 - Duration::minutes(10)).await, got(&[]));
    assert_eq!(timed_at(&u, J1).await, requests_to_all());
    // The announcement, the eve's request and the Reminder, to no one yet.
    assert_eq!(push_claims(&u).await, 3, "nothing skipped is claimed");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn no_answer_request_within_a_day_of_the_announcement(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    // 30 hours ahead: the eve's 20:00 is 7 hours after the announcement.
    let meeting = planned(&u, datetime!(2030-03-13 12:00 UTC), "2030-03-14T18:00:00Z").await;
    answer(&u, &u.ann, &meeting, true).await;

    assert_eq!(timed_at(&u, J1).await, got(&[("ann", "reminder")]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reschedule_plans_them_again_on_the_new_date(pool: PgPool) {
    let u = club(pool).await;
    let meeting = march(&u).await;
    assert_eq!(timed_at(&u, J7).await, requests_to_all());

    // Moved to Friday 22 March: J-7 is the 15th.
    let moved = J7 + Duration::hours(1);
    u.app.clock.set(moved);
    edit(&u, &meeting, json!({ "starts_at": "2030-03-22T18:00:00Z" })).await;
    run_at(&u, moved).await;
    assert_eq!(timed_at(&u, J3).await, got(&[]), "not on the old date");
    assert_eq!(
        timed_at(&u, datetime!(2030-03-15 19:00 UTC)).await,
        requests_to_all()
    );

    // Moved closer: its J-7 and J-3 are already past, the announcement is old.
    let moved = datetime!(2030-03-16 19:30 UTC);
    u.app.clock.set(moved);
    edit(&u, &meeting, json!({ "starts_at": "2030-03-18T18:00:00Z" })).await;
    run_at(&u, moved).await;
    assert_eq!(timed_at(&u, moved + Duration::minutes(1)).await, got(&[]));
    assert_eq!(
        timed_at(&u, datetime!(2030-03-17 19:00 UTC)).await,
        requests_to_all()
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn after_an_outage_only_the_latest_answer_request_is_sent(pool: PgPool) {
    let u = club(pool).await;
    march(&u).await;
    let claimed = push_claims(&u).await;

    assert_eq!(timed_at(&u, J3).await, requests_to_all());
    assert_eq!(push_claims(&u).await, claimed + 2, "J-7 is claimed too");
    assert_eq!(timed_at(&u, J3 + Duration::hours(1)).await, got(&[]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_cancelled_meeting_asks_and_reminds_no_one(pool: PgPool) {
    let u = club(pool).await;
    let meeting = march(&u).await;
    answer(&u, &u.ann, &meeting, true).await;
    u.app.clock.set(NOW + Duration::hours(1));
    cancel(&u, &meeting).await;

    for at in [J7, J3, J1] {
        assert_eq!(timed_at(&u, at).await, got(&[]));
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_push_that_comes_due_after_the_start_is_dropped(pool: PgPool) {
    let u = club(pool).await;
    let meeting = march(&u).await;
    answer(&u, &u.ann, &meeting, true).await;

    let after = datetime!(2030-03-14 18:05 UTC);
    assert_eq!(timed_at(&u, after).await, got(&[]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_timed_push_with_no_phone_to_reach_is_not_sent_later(pool: PgPool) {
    let u = club(pool).await;
    march(&u).await;
    let claimed = push_claims(&u).await;
    sqlx::query("DELETE FROM push_tokens")
        .execute(&u.pool)
        .await
        .unwrap();

    assert_eq!(timed_at(&u, J7).await, got(&[]));

    assert_eq!(push_claims(&u).await, claimed + 1);
}

/// The planner reads every Meeting before it sends the first push. The trigger
/// stands in for an Admin who moves the second one in between.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_meeting_moved_while_the_run_sends_is_not_asked_about_for_its_old_date(pool: PgPool) {
    let u = club(pool).await;
    expo(&u.app.mock, Accepting).await;
    let first = planned(&u, NOW, "2030-03-14T17:00:00Z").await;
    let second = planned(&u, NOW, "2030-03-14T18:00:00Z").await;
    let sql = format!(
        "CREATE FUNCTION move_it() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
             UPDATE meetings
             SET starts_at = '2030-03-22T18:00:00Z', schedule_set_at = NEW.claimed_at
             WHERE id = '{}';
             RETURN NEW;
         END $$;
         CREATE TRIGGER move_it BEFORE INSERT ON meeting_push_claims
             FOR EACH ROW WHEN (NEW.meeting_id = '{}')
             EXECUTE FUNCTION move_it();",
        second["id"].as_str().unwrap(),
        first["id"].as_str().unwrap(),
    );
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(&u.pool)
        .await
        .unwrap();

    u.app.clock.set(J7);
    let sent = run_at(&u, J7).await;

    assert_ne!(sent, Vec::<Value>::new());
    for message in sent {
        assert_eq!(message["data"]["meeting_id"], first["id"]);
    }
}
