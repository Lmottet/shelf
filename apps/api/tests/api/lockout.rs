//! An Admin disabling a User, enabling them again and moving them to another
//! Google account, over the real HTTP surface.

use axum::{body::Body, http::Request, response::Response};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::support::*;

/// The Users of [`users`], with a fake Google to sign in through.
async fn setup(pool: PgPool) -> (Users, FakeGoogle) {
    let u = users(pool).await;
    let google = FakeGoogle::mount(&u.app).await;
    (u, google)
}

async fn id_of(u: &Users, bearer: &str) -> String {
    let (_, me) = api(&u.app, "GET", "/me", Some(bearer), None).await;
    me["id"].as_str().unwrap().to_owned()
}

/// The Admin does `method` on `/users/{id}/{what}`.
async fn admin_does(
    u: &Users,
    method: &str,
    id: &str,
    what: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let path = format!("/users/{id}/{what}");
    api(&u.app, method, &path, Some(&u.admin), body).await
}

async fn disable(u: &Users, id: &str) {
    let (status, problem) = admin_does(u, "PUT", id, "disabled", None).await;
    assert_eq!(status, 204, "{problem}");
}

async fn enable(u: &Users, id: &str) {
    let (status, problem) = admin_does(u, "DELETE", id, "disabled", None).await;
    assert_eq!(status, 204, "{problem}");
}

async fn change_email(u: &Users, id: &str, email: &str) -> (u16, Value) {
    admin_does(u, "PUT", id, "email", Some(json!({ "email": email }))).await
}

/// The User `id` as the Admin's list shows them.
async fn listed(u: &Users, id: &str) -> Value {
    let (status, list) = api(&u.app, "GET", "/users", Some(&u.admin), None).await;
    assert_eq!(status, 200, "{list}");
    list.as_array()
        .unwrap()
        .iter()
        .find(|user| user["id"] == id)
        .expect("the User is listed")
        .clone()
}

async fn mobile_sign_in(u: &Users, sub: &str, email: &str) -> Response {
    let token = IdToken::new(sub, email).aud("test-mobile-aud").sign();
    let body = json!({ "id_token": token }).to_string();
    let request = Request::post("/auth/google/mobile")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();
    send(u.app.router.clone(), request).await
}

/// The status, and the Problem's `code` or the Session's token.
async fn signed(u: &Users, sub: &str, email: &str) -> (u16, String) {
    let res = mobile_sign_in(u, sub, email).await;
    let status = res.status().as_u16();
    let body: Value = serde_json::from_slice(&body_bytes(res).await).unwrap();
    let field = if status == 200 { "token" } else { "code" };
    (status, body[field].as_str().unwrap().to_owned())
}

async fn status_of_me(u: &Users, bearer: &str) -> u16 {
    api(&u.app, "GET", "/me", Some(bearer), None).await.0
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn disabling_ends_every_session_and_enabling_lets_the_user_back_in(pool: PgPool) {
    let (u, google) = setup(pool).await;
    let ann = id_of(&u, &u.ann).await;
    let cookie = session_for(&u.app, &google, "sub-ann", "ann@example.com").await;

    disable(&u, &ann).await;

    assert_eq!(status_of_me(&u, &u.ann).await, 401);
    let res = get_with(&u.app, "/me", ("cookie", &cookie)).await;
    assert_eq!(res.status(), 401);
    assert_eq!(listed(&u, &ann).await["disabled"], true);
    // Others are untouched.
    assert_eq!(status_of_me(&u, &u.bob).await, 200);

    let res = web_login(&u.app, &google, IdToken::new("sub-ann", "ann@example.com")).await;
    assert_eq!(location(&res), "http://localhost:5173/login?error=disabled");
    assert!(cookie_pair(&res, "shelf_session").is_none());
    let refused = signed(&u, "sub-ann", "ann@example.com").await;
    assert_eq!(refused, (403, "user_disabled".to_owned()));

    enable(&u, &ann).await;

    assert_eq!(listed(&u, &ann).await["disabled"], false);
    // The old Sessions stay gone.
    assert_eq!(status_of_me(&u, &u.ann).await, 401);
    let (status, token) = signed(&u, "sub-ann", "ann@example.com").await;
    assert_eq!(status, 200);
    assert_eq!(id_of(&u, &token).await, ann);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_disabled_users_session_that_slipped_through_is_refused(pool: PgPool) {
    let (u, _google) = setup(pool).await;
    // As the release before this one would leave it: disabled, Session kept.
    sqlx::query("UPDATE users SET disabled_at = now() WHERE email = 'ann@example.com'")
        .execute(&u.pool)
        .await
        .unwrap();

    assert_eq!(status_of_me(&u, &u.ann).await, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_changed_email_moves_the_user_to_the_new_google_account(pool: PgPool) {
    let (u, google) = setup(pool).await;
    let ann = id_of(&u, &u.ann).await;
    sqlx::query(
        "INSERT INTO discord_links (user_id, discord_id, discord_name, created_at)
         SELECT id, 1, 'someone', now() FROM users WHERE email = 'ann@example.com'",
    )
    .execute(&u.pool)
    .await
    .unwrap();

    let (status, problem) = change_email(&u, &ann, "  Ann.New@Example.com ").await;
    assert_eq!(status, 204, "{problem}");

    assert_eq!(status_of_me(&u, &u.ann).await, 401);
    let links: i64 = sqlx::query_scalar("SELECT count(*) FROM discord_links")
        .fetch_one(&u.pool)
        .await
        .unwrap();
    assert_eq!(links, 0);
    let seen = listed(&u, &ann).await;
    assert_eq!(seen["email"], "ann.new@example.com");
    assert_eq!(seen["awaiting_sign_in"], true);
    assert_eq!(seen["disabled"], false);

    // The old account is now a stranger.
    let res = web_login(&u.app, &google, IdToken::new("sub-ann", "ann@example.com")).await;
    assert_sign_in_refused(&res);

    let (status, token) = signed(&u, "sub-new", "ann.new@example.com").await;
    assert_eq!(status, 200, "{token}");
    assert_eq!(id_of(&u, &token).await, ann);
    assert_eq!(listed(&u, &ann).await["awaiting_sign_in"], false);
    // Bound to that account, not to the address.
    let other = signed(&u, "sub-other", "ann.new@example.com").await;
    assert_eq!(other.0, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_disabled_user_takes_no_new_account_until_enabled(pool: PgPool) {
    let (u, _google) = setup(pool).await;
    let ann = id_of(&u, &u.ann).await;
    disable(&u, &ann).await;
    assert_eq!(change_email(&u, &ann, "new@example.com").await.0, 204);
    assert_eq!(listed(&u, &ann).await["disabled"], true);

    let refused = signed(&u, "sub-new", "new@example.com").await;
    assert_eq!(refused, (403, "user_disabled".to_owned()));
    assert_eq!(listed(&u, &ann).await["awaiting_sign_in"], true);

    enable(&u, &ann).await;
    assert_eq!(signed(&u, "sub-new", "new@example.com").await.0, 200);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_new_email_must_be_free_unless_it_is_their_own(pool: PgPool) {
    let (u, _google) = setup(pool).await;
    let ann = id_of(&u, &u.ann).await;
    let body = json!({ "email": "invited@example.com" });
    let (status, _) = api(&u.app, "POST", "/invitations", Some(&u.admin), Some(body)).await;
    assert_eq!(status, 201);

    for (email, status, code) in [
        ("Bob@example.com", 409, "email_of_user"),
        ("admin@example.com", 409, "email_of_admin"),
        ("invited@example.com", 409, "email_invited"),
        ("not an address", 422, "validation"),
    ] {
        let (got, problem) = change_email(&u, &ann, email).await;
        assert_eq!((got, &problem["code"]), (status, &json!(code)), "{email}");
    }
    assert_eq!(status_of_me(&u, &u.ann).await, 200, "nothing changed");

    // A Google account deleted and made again under the same address.
    assert_eq!(change_email(&u, &ann, "ann@example.com").await.0, 204);
    let (status, token) = signed(&u, "sub-again", "ann@example.com").await;
    assert_eq!(status, 200, "{token}");
    assert_eq!(id_of(&u, &token).await, ann);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_admin_locks_out_and_never_an_admin(pool: PgPool) {
    let (u, _google) = setup(pool).await;
    let admin = id_of(&u, &u.admin).await;
    let ann = id_of(&u, &u.ann).await;
    let nobody = uuid::Uuid::now_v7().to_string();
    let email = Some(json!({ "email": "new@example.com" }));

    for (method, what, body) in [
        ("PUT", "disabled", None),
        ("DELETE", "disabled", None),
        ("PUT", "email", email),
    ] {
        let (status, _) = admin_does(&u, method, &admin, what, body.clone()).await;
        assert_eq!(status, 403, "{method} {what} on an Admin");
        let (status, _) = admin_does(&u, method, &nobody, what, body.clone()).await;
        assert_eq!(status, 404, "{method} {what} on no one");
        let path = format!("/users/{ann}/{what}");
        let (status, _) = api(&u.app, method, &path, Some(&u.bob), body).await;
        assert_eq!(status, 403, "{method} {what} by a User");
    }
    assert_eq!(status_of_me(&u, &u.ann).await, 200);
    assert_eq!(status_of_me(&u, &u.admin).await, 200);
}
