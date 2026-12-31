use super::{path, read, starting};
use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;
use uuid::Uuid;

/// A start well after the real time the test Users signed in at.
const AHEAD: &str = "2031-03-05T18:00:00Z";
const BEHIND: &str = "1999-03-05T18:00:00Z";

async fn answer(u: &Users, meeting: &Value, bearer: &str, going: bool) -> (u16, Value) {
    let to = format!("{}/answer", path(meeting));
    let body = json!({ "going": going });
    api(&u.app, "PUT", &to, Some(bearer), Some(body)).await
}

async fn listed(u: &Users, bearer: &str) -> Value {
    let (status, list) = api(&u.app, "GET", "/meetings", Some(bearer), None).await;
    assert_eq!(status, 200, "{list}");
    list
}

fn entry(id: &str, name: Option<&str>, set_by_admin: bool) -> Value {
    json!({ "user": { "id": id, "display_name": name }, "set_by_admin": set_by_admin })
}

fn counts(going: u32, not_going: u32, no_answer: u32) -> Value {
    json!({ "going": going, "not_going": not_going, "no_answer": no_answer })
}

async fn admin_set(
    u: &Users,
    meeting: &Value,
    user: &str,
    bearer: &str,
    going: Option<bool>,
) -> (u16, Value) {
    let to = format!("{}/answers/{user}", path(meeting));
    match going {
        Some(going) => {
            let body = json!({ "going": going });
            api(&u.app, "PUT", &to, Some(bearer), Some(body)).await
        }
        None => api(&u.app, "DELETE", &to, Some(bearer), None).await,
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_answers_and_changes_it_until_the_start(pool: PgPool) {
    let u = users(pool).await;
    let ann = set_display_name(&u, &u.ann, "Ann").await;
    let meeting = starting(&u, AHEAD).await;
    assert_eq!(meeting["my_answer"], Value::Null);
    assert_eq!(meeting["counts"], counts(0, 0, 3));

    let (status, got) = answer(&u, &meeting, &u.ann, true).await;
    assert_eq!(status, 200, "{got}");
    assert_eq!(got["my_answer"], "going");
    assert_eq!(got["counts"], counts(1, 0, 2));
    assert_eq!(got["going"], json!([entry(&ann, Some("Ann"), false)]));
    assert_eq!(got["not_going"], json!([]));

    let (status, got) = answer(&u, &meeting, &u.ann, false).await;
    assert_eq!(status, 200, "{got}");
    assert_eq!(got["my_answer"], "not_going");
    assert_eq!(got["counts"], counts(0, 1, 2));
    assert_eq!(got["going"], json!([]));
    assert_eq!(got["not_going"], json!([entry(&ann, Some("Ann"), false)]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_answer_is_frozen_from_the_start(pool: PgPool) {
    let u = users(pool).await;
    let start = u.app.clock.now() + Duration::hours(1);
    let start = start
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let meeting = starting(&u, &start).await;
    assert_eq!(answer(&u, &meeting, &u.ann, true).await.0, 200);

    u.app.clock.advance(Duration::hours(1));
    let (status, problem) = answer(&u, &meeting, &u.ann, false).await;
    assert_eq!((status, &problem["code"]), (409, &json!("meeting_started")));
    assert_eq!(read(&u, &meeting, &u.ann).await["my_answer"], "going");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_cancelled_meeting_takes_no_answer(pool: PgPool) {
    let u = users(pool).await;
    let ann = user_id(&u, &u.ann).await;
    for start in [AHEAD, BEHIND] {
        let meeting = starting(&u, start).await;
        let cancel = format!("{}/cancel", path(&meeting));
        let (status, _) = api(&u.app, "POST", &cancel, Some(&u.admin), None).await;
        assert_eq!(status, 200);

        for (status, problem) in [
            answer(&u, &meeting, &u.ann, true).await,
            admin_set(&u, &meeting, &ann, &u.admin, Some(true)).await,
            admin_set(&u, &meeting, &ann, &u.admin, None).await,
        ] {
            assert_eq!(
                (status, &problem["code"]),
                (409, &json!("meeting_cancelled"))
            );
        }
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_sets_and_clears_an_answer_after_the_start(pool: PgPool) {
    let u = users(pool).await;
    let ann = set_display_name(&u, &u.ann, "Ann").await;
    let meeting = starting(&u, BEHIND).await;

    let (status, got) = admin_set(&u, &meeting, &ann, &u.admin, Some(true)).await;
    assert_eq!(status, 200, "{got}");
    assert_eq!(got["going"], json!([entry(&ann, Some("Ann"), true)]));
    assert_eq!(got["my_answer"], Value::Null);
    assert_eq!(read(&u, &meeting, &u.ann).await["my_answer"], "going");

    let (status, got) = admin_set(&u, &meeting, &ann, &u.admin, Some(false)).await;
    assert_eq!(status, 200, "{got}");
    assert_eq!(got["not_going"], json!([entry(&ann, Some("Ann"), true)]));

    // Clearing twice is as good as once.
    for _ in 0..2 {
        let (status, got) = admin_set(&u, &meeting, &ann, &u.admin, None).await;
        assert_eq!(status, 200, "{got}");
        assert_eq!(got["counts"], counts(0, 0, 3));
        assert_eq!(got["not_going"], json!([]));
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_users_own_answer_replaces_one_an_admin_set(pool: PgPool) {
    let u = users(pool).await;
    let ann = set_display_name(&u, &u.ann, "Ann").await;
    let meeting = starting(&u, AHEAD).await;
    assert_eq!(
        admin_set(&u, &meeting, &ann, &u.admin, Some(false)).await.0,
        200
    );

    let (status, got) = answer(&u, &meeting, &u.ann, true).await;
    assert_eq!(status, 200, "{got}");
    assert_eq!(got["going"], json!([entry(&ann, Some("Ann"), false)]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_admin_sees_who_has_not_answered(pool: PgPool) {
    let u = users(pool).await;
    let ann = set_display_name(&u, &u.ann, "Ann").await;
    let bob = set_display_name(&u, &u.bob, "bob").await;
    let admin = set_display_name(&u, &u.admin, "Zed").await;
    let meeting = starting(&u, AHEAD).await;
    assert_eq!(answer(&u, &meeting, &u.ann, true).await.0, 200);

    let seen = read(&u, &meeting, &u.admin).await;
    assert_eq!(
        seen["no_answer"],
        json!([
            entry(&bob, Some("bob"), false),
            entry(&admin, Some("Zed"), false)
        ])
    );

    let seen = read(&u, &meeting, &u.bob).await;
    assert_eq!(seen.get("no_answer"), None);
    assert_eq!(seen["going"], json!([entry(&ann, Some("Ann"), false)]));
    assert_eq!(seen["counts"], counts(1, 0, 2));
    assert!(!seen.to_string().contains("@example.com"), "{seen}");

    // Who joins later has not answered either.
    bearer_for(&u.app, "sub-cleo", "cleo@example.com", "member").await;
    assert_eq!(read(&u, &meeting, &u.bob).await["counts"], counts(1, 0, 3));
    assert_eq!(listed(&u, &u.bob).await[0]["counts"], counts(1, 0, 3));
    let seen = read(&u, &meeting, &u.admin).await;
    assert_eq!(seen["no_answer"].as_array().unwrap().len(), 3);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn each_caller_sees_their_own_answer(pool: PgPool) {
    let u = users(pool).await;
    let first = starting(&u, AHEAD).await;
    let second = starting(&u, "2031-04-05T18:00:00Z").await;
    assert_eq!(answer(&u, &first, &u.ann, true).await.0, 200);
    assert_eq!(answer(&u, &first, &u.bob, false).await.0, 200);

    for (bearer, mine) in [
        (&u.ann, json!("going")),
        (&u.bob, json!("not_going")),
        (&u.admin, Value::Null),
    ] {
        let list = listed(&u, bearer).await;
        assert_eq!(list[0]["id"], first["id"]);
        assert_eq!(list[0]["my_answer"], mine);
        assert_eq!(list[0]["counts"], counts(1, 1, 1));
        assert_eq!(list[1]["id"], second["id"]);
        assert_eq!(list[1]["my_answer"], Value::Null);
        assert_eq!(list[1]["counts"], counts(0, 0, 3));
        assert_eq!(read(&u, &first, bearer).await["my_answer"], mine);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn removing_a_user_drops_their_answers(pool: PgPool) {
    let u = users(pool).await;
    let ann = user_id(&u, &u.ann).await;
    let meeting = starting(&u, AHEAD).await;
    assert_eq!(answer(&u, &meeting, &u.ann, true).await.0, 200);

    sqlx::query("DELETE FROM users WHERE id = $1::uuid")
        .bind(&ann)
        .execute(&u.pool)
        .await
        .unwrap();

    let seen = read(&u, &meeting, &u.bob).await;
    assert_eq!(seen["going"], json!([]));
    assert_eq!(seen["counts"], counts(0, 0, 2));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn rescheduling_keeps_the_answers(pool: PgPool) {
    let u = users(pool).await;
    let meeting = starting(&u, AHEAD).await;
    assert_eq!(answer(&u, &meeting, &u.ann, true).await.0, 200);
    assert_eq!(answer(&u, &meeting, &u.bob, false).await.0, 200);
    let before = read(&u, &meeting, &u.ann).await;

    let moved = json!({ "starts_at": "2031-05-01T18:00:00Z" });
    let (status, after) = api(
        &u.app,
        "PATCH",
        &path(&meeting),
        Some(&u.admin),
        Some(moved),
    )
    .await;
    assert_eq!(status, 200, "{after}");

    let after = read(&u, &meeting, &u.ann).await;
    for field in ["going", "not_going", "counts", "my_answer"] {
        assert_eq!(after[field], before[field], "{field}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_answered_meeting_can_be_deleted(pool: PgPool) {
    let u = users(pool).await;
    let meeting = starting(&u, AHEAD).await;
    assert_eq!(answer(&u, &meeting, &u.ann, true).await.0, 200);

    let (status, _) = api(&u.app, "DELETE", &path(&meeting), Some(&u.admin), None).await;
    assert_eq!(status, 204);

    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM meeting_answers")
        .fetch_one(&u.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn answering_needs_a_known_meeting_user_and_caller(pool: PgPool) {
    let u = users(pool).await;
    let ann = user_id(&u, &u.ann).await;
    let meeting = starting(&u, AHEAD).await;
    let unknown = json!({ "id": Uuid::now_v7() });
    let nobody = Uuid::now_v7().to_string();

    assert_eq!(answer(&u, &unknown, &u.ann, true).await.0, 404);
    for going in [Some(true), None] {
        let status = admin_set(&u, &unknown, &ann, &u.admin, going).await.0;
        assert_eq!(status, 404);
        let status = admin_set(&u, &meeting, &nobody, &u.admin, going).await.0;
        assert_eq!(status, 404);
        // Not their own either: the route is the Admins'.
        for user in [&ann, &nobody] {
            let status = admin_set(&u, &meeting, user, &u.ann, going).await.0;
            assert_eq!(status, 403);
        }
    }

    let own = format!("{}/answer", path(&meeting));
    let other = format!("{}/answers/{ann}", path(&meeting));
    for (method, to, body) in [
        ("PUT", &own, Some(json!({ "going": true }))),
        ("PUT", &other, Some(json!({ "going": true }))),
        ("DELETE", &other, None),
    ] {
        assert_eq!(api(&u.app, method, to, None, body).await.0, 401);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_disabled_user_is_not_waited_for_and_keeps_their_answer(pool: PgPool) {
    let u = users(pool).await;
    let ann = set_display_name(&u, &u.ann, "Ann").await;
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    let meeting = starting(&u, AHEAD).await;
    assert_eq!(answer(&u, &meeting, &u.ann, true).await.0, 200);
    for id in [&ann, &bob] {
        let path = format!("/users/{id}/disabled");
        let (status, _) = api(&u.app, "PUT", &path, Some(&u.admin), None).await;
        assert_eq!(status, 204);
    }

    let got = read(&u, &meeting, &u.admin).await;

    // Only the Admin has not answered; Ann said they were going.
    assert_eq!(got["counts"], counts(1, 0, 1));
    assert_eq!(got["going"], json!([entry(&ann, Some("Ann"), false)]));
    assert_eq!(listed(&u, &u.admin).await[0]["counts"], counts(1, 0, 1));
}
