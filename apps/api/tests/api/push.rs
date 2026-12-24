//! Push tokens: a mobile Session registers its phone's token, and the token
//! goes when the Session ends.

use std::time::Duration;

use serde_json::{Value, json};
use shelf_api::auth::sessions::{self, Kind};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::count;
use crate::support::*;

const PHONE: &str = "ExponentPushToken[aaaaaaaaaaaaaaaaaaaaaa]";
const OTHER_PHONE: &str = "ExpoPushToken[bbbbbbbbbbbbbbbbbbbbbb]";

async fn register(app: &TestApp, bearer: &str, token: &str) -> (u16, Value) {
    let body = json!({ "token": token });
    let res = api_raw(app, "PUT", "/me/push-token", Some(bearer), Some(body)).await;
    let status = res.status().as_u16();
    if status == 204 {
        return (status, Value::Null);
    }
    (status, json_body(res).await)
}

async fn user_id(app: &TestApp, bearer: &str) -> Uuid {
    let (status, me) = api(app, "GET", "/me", Some(bearer), None).await;
    assert_eq!(status, 200);
    me["id"].as_str().unwrap().parse().unwrap()
}

/// What the push slices would send to, for these Users.
async fn read_tokens(app: &TestApp, users: &[Uuid]) -> Vec<String> {
    let ids: Vec<_> = users.iter().map(|&id| id.into()).collect();
    let mut tokens: Vec<String> = shelf_api::push::recipients(&app.state, &ids)
        .await
        .unwrap()
        .into_iter()
        .map(|r| r.token)
        .collect();
    tokens.sort();
    tokens
}

/// The same, for the Users behind these bearer tokens.
async fn tokens_of(app: &TestApp, bearers: &[&str]) -> Vec<String> {
    let mut ids = Vec::new();
    for bearer in bearers {
        ids.push(user_id(app, bearer).await);
    }
    read_tokens(app, &ids).await
}

/// Another Session of the User behind `bearer`.
async fn another_session(app: &TestApp, bearer: &str, kind: Kind) -> String {
    let id = user_id(app, bearer).await;
    sessions::create(&app.state, id.into(), kind)
        .await
        .unwrap()
        .token
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_mobile_session_registers_its_token_and_replaces_it(pool: PgPool) {
    let u = users(pool).await;
    assert_eq!(register(&u.app, &u.ann, PHONE).await.0, 204);
    assert_eq!(tokens_of(&u.app, &[&u.ann]).await, [PHONE]);
    // Every app start registers again.
    assert_eq!(register(&u.app, &u.ann, PHONE).await.0, 204);
    assert_eq!(register(&u.app, &u.ann, OTHER_PHONE).await.0, 204);
    assert_eq!(tokens_of(&u.app, &[&u.ann]).await, [OTHER_PHONE]);
    assert_eq!(count(&u.app, "push_tokens").await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn registering_requires_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let body = json!({ "token": PHONE });
    let res = api_raw(&app, "PUT", "/me/push-token", None, Some(body)).await;
    assert_eq!(res.status(), 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_web_session_cannot_register_nor_take_a_token(pool: PgPool) {
    let u = users(pool).await;
    assert_eq!(register(&u.app, &u.ann, PHONE).await.0, 204);
    let web = another_session(&u.app, &u.bob, Kind::Web).await;
    let (status, problem) = register(&u.app, &web, PHONE).await;
    assert_eq!(status, 403, "{problem}");
    assert_eq!(problem["code"], "mobile_session_required");
    assert_eq!(tokens_of(&u.app, &[&u.ann, &u.bob]).await, [PHONE]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_expo_push_token_is_taken(pool: PgPool) {
    let u = users(pool).await;
    let longest = format!("ExpoPushToken[{}]", "a".repeat(255 - 15));
    assert_eq!(register(&u.app, &u.ann, &longest).await.0, 204);
    let too_long = format!("ExpoPushToken[{}]", "a".repeat(255 - 14));
    for bad in [
        "",
        "abc",
        "ExponentPushToken[]",
        "ExponentPushToken[abc",
        "PushToken[abc]",
        " ExponentPushToken[abc]",
        "ExponentPushToken[a b]",
        &too_long,
    ] {
        let (status, problem) = register(&u.app, &u.ann, bad).await;
        assert_eq!(status, 422, "{bad:?}: {problem}");
        assert_eq!(problem["code"], "validation");
        let detail = problem["detail"].as_str().unwrap();
        assert!(detail.contains("token"), "{bad:?}: {detail}");
    }
    assert_eq!(tokens_of(&u.app, &[&u.ann]).await, [longest]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_token_moves_to_the_session_that_registers_it(pool: PgPool) {
    let u = users(pool).await;
    // The same User signs in again on the same phone.
    let again = another_session(&u.app, &u.ann, Kind::Mobile).await;
    assert_eq!(register(&u.app, &u.ann, PHONE).await.0, 204);
    assert_eq!(register(&u.app, &again, PHONE).await.0, 204);
    assert_eq!(tokens_of(&u.app, &[&u.ann]).await, [PHONE]);
    assert_eq!(count(&u.app, "push_tokens").await, 1);
    // Then someone else does.
    assert_eq!(register(&u.app, &u.bob, PHONE).await.0, 204);
    assert_eq!(tokens_of(&u.app, &[&u.ann]).await, [""; 0]);
    assert_eq!(tokens_of(&u.app, &[&u.bob]).await, [PHONE]);
    assert_eq!(count(&u.app, "push_tokens").await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_token_taken_while_registering_answers_409(pool: PgPool) {
    let u = users(pool).await;
    let bob = user_id(&u.app, &u.bob).await;
    let db = &u.app.db;
    // Bob's registration, not committed yet.
    let mut other = db.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO push_tokens (session_id, token, created_at, updated_at)
         SELECT id, $2, now(), now() FROM sessions WHERE user_id = $1",
    )
    .bind(bob)
    .bind(PHONE)
    .execute(&mut *other)
    .await
    .unwrap();
    let carry_on = async {
        let waiting = "SELECT count(*) FROM pg_stat_activity
                       WHERE datname = current_database() AND wait_event_type = 'Lock'";
        for tries in 0.. {
            let blocked: i64 = sqlx::query_scalar(waiting).fetch_one(db).await.unwrap();
            if blocked > 0 {
                break;
            }
            assert!(tries < 500, "the registration never waited");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        other.commit().await.unwrap();
    };
    let ((status, problem), ()) = tokio::join!(register(&u.app, &u.ann, PHONE), carry_on);
    assert_eq!(status, 409, "{problem}");
    assert_eq!(tokens_of(&u.app, &[&u.ann]).await, [""; 0]);
    assert_eq!(tokens_of(&u.app, &[&u.bob]).await, [PHONE]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn ending_a_session_removes_its_token(pool: PgPool) {
    let u = users(pool).await;
    assert_eq!(register(&u.app, &u.bob, "ExpoPushToken[bob]").await.0, 204);

    // Logout.
    let phone = another_session(&u.app, &u.ann, Kind::Mobile).await;
    assert_eq!(register(&u.app, &phone, PHONE).await.0, 204);
    let res = api_raw(&u.app, "POST", "/auth/logout", Some(&phone), None).await;
    assert_eq!(res.status(), 204);
    assert_eq!(count(&u.app, "push_tokens").await, 1);

    // Revoked from another Session.
    let phone = another_session(&u.app, &u.ann, Kind::Mobile).await;
    assert_eq!(register(&u.app, &phone, PHONE).await.0, 204);
    let (_, list) = api(&u.app, "GET", "/me/sessions", Some(&phone), None).await;
    let own = list.as_array().unwrap();
    let id = own.iter().find(|s| s["current"] == true).unwrap()["id"]
        .as_str()
        .unwrap();
    let path = format!("/me/sessions/{id}");
    let res = api_raw(&u.app, "DELETE", &path, Some(&u.ann), None).await;
    assert_eq!(res.status(), 204);
    assert_eq!(count(&u.app, "push_tokens").await, 1);

    // Logout everywhere.
    assert_eq!(register(&u.app, &u.ann, PHONE).await.0, 204);
    let res = api_raw(&u.app, "POST", "/auth/logout-all", Some(&u.ann), None).await;
    assert_eq!(res.status(), 204);
    assert_eq!(count(&u.app, "push_tokens").await, 1);
    assert_eq!(tokens_of(&u.app, &[&u.bob]).await, ["ExpoPushToken[bob]"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_expired_sessions_token_is_no_recipient(pool: PgPool) {
    let u = users(pool).await;
    let ann = user_id(&u.app, &u.ann).await;
    let bob = user_id(&u.app, &u.bob).await;
    assert_eq!(register(&u.app, &u.ann, PHONE).await.0, 204);
    assert_eq!(register(&u.app, &u.bob, OTHER_PHONE).await.0, 204);

    // Ann's phone stays unused; Bob's is used every 25 days.
    u.app.clock.advance(time::Duration::days(25));
    user_id(&u.app, &u.bob).await;
    assert_eq!(read_tokens(&u.app, &[ann, bob]).await, [OTHER_PHONE, PHONE]);
    u.app.clock.advance(time::Duration::days(10));
    assert_eq!(read_tokens(&u.app, &[ann, bob]).await, [OTHER_PHONE]);
    // Still there, waiting to be swept.
    assert_eq!(count(&u.app, "push_tokens").await, 2);

    // However used, a Session ends 180 days after sign-in.
    for _ in 0..7 {
        user_id(&u.app, &u.bob).await;
        u.app.clock.advance(time::Duration::days(24));
    }
    assert_eq!(read_tokens(&u.app, &[bob]).await, [""; 0]);
}
