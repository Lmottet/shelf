//! Listing and revoking Sessions, logging out everywhere, and the rename
//! freeing the old display name, expiry and logout, over the real HTTP surface.

use crate::auth::{ADMIN_EMAIL, count, setup};
use crate::support::*;
use axum::{body::Body, http::Request, response::Response};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

async fn call(app: &TestApp, method: &str, path: &str, bearer: Option<&str>) -> Response {
    api_raw(app, method, path, bearer, None).await
}

async fn status_of(app: &TestApp, bearer: &str) -> u16 {
    call(app, "GET", "/me", Some(bearer))
        .await
        .status()
        .as_u16()
}

/// A second Session for the User behind `bearer`.
async fn extra_session(app: &TestApp, email: &str) -> String {
    let id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_one(&app.db)
        .await
        .unwrap();
    shelf_api::auth::sessions::create(&app.state, id.into(), shelf_api::auth::sessions::Kind::Web)
        .await
        .unwrap()
        .token
}

async fn sessions(app: &TestApp, bearer: &str) -> Vec<Value> {
    let res = call(app, "GET", "/me/sessions", Some(bearer)).await;
    assert_eq!(res.status(), 200);
    json_body(res).await.as_array().unwrap().clone()
}

// ---- GET /me/sessions ----------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_lists_their_own_sessions(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    let _a2 = extra_session(&app, "a@example.com").await;
    let _b = bearer_for(&app, "sub-b", "b@example.com", "member").await;
    let list = sessions(&app, &a).await;
    assert_eq!(list.len(), 2);
    assert_eq!(list.iter().filter(|s| s["current"] == true).count(), 1);
    let kinds: Vec<&str> = list.iter().map(|s| s["kind"].as_str().unwrap()).collect();
    assert!(kinds.contains(&"mobile") && kinds.contains(&"web"));
    for s in &list {
        assert!(
            s["id"].is_string() && s["created_at"].is_string() && s["last_used_at"].is_string()
        );
        // Never any token material.
        let keys: Vec<&String> = s.as_object().unwrap().keys().collect();
        assert!(
            keys.iter()
                .all(|k| !k.contains("token") && !k.contains("hash")),
            "{keys:?}"
        );
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn listing_sessions_requires_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    assert_eq!(call(&app, "GET", "/me/sessions", None).await.status(), 401);
}

// ---- DELETE /me/sessions/{id} --------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn revoking_a_session_ends_it_and_leaves_the_others(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    let a2 = extra_session(&app, "a@example.com").await;
    let a3 = extra_session(&app, "a@example.com").await;
    let other = sessions(&app, &a2)
        .await
        .into_iter()
        .find(|s| s["current"] == true)
        .unwrap();
    let path = format!("/me/sessions/{}", other["id"].as_str().unwrap());
    assert_eq!(call(&app, "DELETE", &path, Some(&a)).await.status(), 204);
    assert_eq!(status_of(&app, &a2).await, 401);
    assert_eq!(status_of(&app, &a).await, 200);
    assert_eq!(status_of(&app, &a3).await, 200);
    // Already gone.
    assert_eq!(call(&app, "DELETE", &path, Some(&a)).await.status(), 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn revoking_requires_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let path = format!("/me/sessions/{}", uuid::Uuid::now_v7());
    assert_eq!(call(&app, "DELETE", &path, None).await.status(), 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn another_users_session_is_not_found_and_untouched(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    let b = bearer_for(&app, "sub-b", "b@example.com", "member").await;
    let a_id = sessions(&app, &a).await[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let path = format!("/me/sessions/{a_id}");
    let res = call(&app, "DELETE", &path, Some(&b)).await;
    assert_eq!(res.status(), 404);
    assert_eq!(status_of(&app, &a).await, 200);
    assert_eq!(status_of(&app, &b).await, 200);
}

// ---- POST /auth/logout-all -----------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn logging_out_everywhere_deletes_all_of_the_users_sessions(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    let a2 = extra_session(&app, "a@example.com").await;
    let b = bearer_for(&app, "sub-b", "b@example.com", "member").await;
    let res = call(&app, "POST", "/auth/logout-all", Some(&a)).await;
    assert_eq!(res.status(), 204);
    assert_eq!(status_of(&app, &a).await, 401);
    assert_eq!(status_of(&app, &a2).await, 401);
    assert_eq!(status_of(&app, &b).await, 200);
    assert_eq!(sessions(&app, &b).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn logging_out_everywhere_requires_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let b = bearer_for(&app, "sub-b", "b@example.com", "member").await;
    assert_eq!(
        call(&app, "POST", "/auth/logout-all", None).await.status(),
        401
    );
    assert_eq!(status_of(&app, &b).await, 200);
}

// ---- PATCH /me: the old name is freed --------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn renaming_frees_the_old_name(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    let b = bearer_for(&app, "sub-b", "b@example.com", "member").await;
    let rename = async |t: &str, n: &str| {
        let body = json!({ "display_name": n });
        api(&app, "PATCH", "/me", Some(t), Some(body)).await.0
    };
    assert_eq!(rename(&a, "Mia").await, 200);
    assert_eq!(rename(&b, "mia").await, 409);
    assert_eq!(rename(&a, "Zoe").await, 200);
    assert_eq!(rename(&b, "mia").await, 200);
}

// ---- last use and expiry ----------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn last_use_is_recorded_at_most_once_an_hour(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    let last_used = async || sessions(&app, &a).await[0]["last_used_at"].clone();
    let at_sign_in = last_used().await;

    app.clock.advance(time::Duration::minutes(50));
    assert_eq!(last_used().await, at_sign_in);
    app.clock.advance(time::Duration::minutes(20));
    assert_ne!(last_used().await, at_sign_in);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn expired_sessions_are_not_listed(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    app.clock.advance(time::Duration::days(20));
    let idle = extra_session(&app, "a@example.com").await;
    assert_eq!(sessions(&app, &a).await.len(), 2);

    app.clock.advance(time::Duration::days(20));
    assert_eq!(status_of(&app, &a).await, 200);
    app.clock.advance(time::Duration::days(15)); // `idle` is 35 days unused
    assert_eq!(sessions(&app, &a).await.len(), 1);
    assert_eq!(status_of(&app, &idle).await, 401);
}

// ---- expiry, logout and what is stored ------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_the_hash_of_the_session_token_is_stored(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let cookie = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let token = cookie.strip_prefix("shelf_session=").unwrap();
    let stored: Vec<u8> = sqlx::query_scalar("SELECT token_hash FROM sessions")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(stored, Sha256::digest(token.as_bytes()).to_vec());
    assert_ne!(stored, token.as_bytes());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn sessions_expire_after_30_days_idle_and_slide_while_used(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let cookie = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let me = |c: String| {
        let app = &app;
        async move { get_with(app, "/me", ("cookie", &c)).await.status() }
    };
    app.clock.advance(time::Duration::days(29));
    assert_eq!(me(cookie.clone()).await, 200);
    app.clock.advance(time::Duration::days(29)); // 58 days in, but used 29 days ago
    assert_eq!(me(cookie.clone()).await, 200);
    app.clock.advance(time::Duration::days(31)); // idle for 31 days
    assert_eq!(me(cookie.clone()).await, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn sessions_expire_180_days_after_login_however_active(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let cookie = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    for _ in 0..8 {
        app.clock.advance(time::Duration::days(20));
        assert_eq!(
            get_with(&app, "/me", ("cookie", &cookie)).await.status(),
            200
        );
    }
    app.clock.advance(time::Duration::days(20)); // day 180
    app.clock.advance(time::Duration::hours(1));
    assert_eq!(
        get_with(&app, "/me", ("cookie", &cookie)).await.status(),
        401
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn logout_revokes_the_session_and_clears_the_cookie(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let cookie = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let res = post_with(
        &app,
        "/auth/logout",
        &[("cookie", &cookie), ("origin", WEB_ORIGIN)],
    )
    .await;
    assert_eq!(res.status(), 204);
    let cleared = set_cookies(&res)
        .into_iter()
        .find(|c| c.starts_with("shelf_session="))
        .unwrap();
    assert!(cleared.contains("Max-Age=0"), "{cleared}");
    assert_eq!(
        get_with(&app, "/me", ("cookie", &cookie)).await.status(),
        401
    );
    assert_eq!(count(&app, "sessions").await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn logout_works_for_bearer_tokens_without_an_origin(pool: PgPool) {
    let (app, _g) = setup(pool).await;
    let token = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let auth = format!("Bearer {token}");
    assert_eq!(
        post_with(&app, "/auth/logout", &[("authorization", &auth)])
            .await
            .status(),
        204
    );
    assert_eq!(
        get_with(&app, "/me", ("authorization", &auth))
            .await
            .status(),
        401
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn removing_a_user_deletes_their_sessions(pool: PgPool) {
    let (app, _g) = setup(pool).await;
    let token = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    sqlx::query("DELETE FROM users WHERE google_sub = 'sub-m'")
        .execute(&app.db)
        .await
        .unwrap();
    assert_eq!(count(&app, "sessions").await, 0);
    let res = get_with(&app, "/me", ("authorization", &format!("Bearer {token}"))).await;
    assert_eq!(res.status(), 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_bearer_header_is_not_mixed_with_a_cookie(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let cookie = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let req = Request::get("/me")
        .header("cookie", cookie)
        .header("authorization", "Bearer wrong")
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(app.router.clone(), req).await.status(), 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn logout_requires_login(pool: PgPool) {
    let (app, _g) = setup(pool).await;
    let res = post_with(&app, "/auth/logout", &[("origin", WEB_ORIGIN)]).await;
    assert_eq!(res.status(), 401);
    let res = post_with(
        &app,
        "/auth/logout",
        &[("origin", WEB_ORIGIN), ("cookie", "shelf_session=forged")],
    )
    .await;
    assert_eq!(res.status(), 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn logout_only_ends_the_callers_own_session(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let admin = session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    let member = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let member_auth = format!("Bearer {member}");

    let res = post_with(
        &app,
        "/auth/logout",
        &[("cookie", &admin), ("origin", WEB_ORIGIN)],
    )
    .await;
    assert_eq!(res.status(), 204);
    assert_eq!(
        get_with(&app, "/me", ("authorization", &member_auth))
            .await
            .status(),
        200
    );
    assert_eq!(count(&app, "sessions").await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_idle_limit_is_thirty_days_to_the_minute(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let minute = time::Duration::minutes(1);
    let inside = bearer_for(&app, "sub-in", "in@example.com", "member").await;
    app.clock.advance(time::Duration::days(30) - minute);
    assert_eq!(status_of(&app, &inside).await, 200);

    let outside = bearer_for(&app, "sub-out", "out@example.com", "member").await;
    app.clock.advance(time::Duration::days(30) + minute);
    assert_eq!(status_of(&app, &outside).await, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_absolute_limit_is_180_days_to_the_minute(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let token = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    // Used every 25 days, so only the absolute limit can end it.
    for _ in 0..7 {
        app.clock.advance(time::Duration::days(25));
        assert_eq!(status_of(&app, &token).await, 200);
    }
    app.clock
        .advance(time::Duration::days(5) - time::Duration::minutes(1));
    assert_eq!(status_of(&app, &token).await, 200);
    app.clock.advance(time::Duration::minutes(2));
    assert_eq!(status_of(&app, &token).await, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn signing_in_purges_expired_sessions_and_login_attempts(pool: PgPool) {
    let (app, google) = setup(pool).await;
    // Made 31 days ago: past the idle limit and the Login attempt's ten minutes.
    app.clock.advance(-time::Duration::days(31));
    bearer_for(&app, "sub-old", "old@example.com", "member").await;
    start(&app, None).await;
    app.clock.advance(time::Duration::days(31));
    bearer_for(&app, "sub-live", "live@example.com", "member").await;
    assert_eq!(count(&app, "sessions").await, 2);
    assert_eq!(count(&app, "login_attempts").await, 1);

    session_for(&app, &google, "sub-admin", ADMIN_EMAIL).await;
    assert_eq!(
        count(&app, "sessions").await,
        2,
        "the live one and the new one"
    );
    assert_eq!(count(&app, "login_attempts").await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_revoking_the_current_session_clears_the_cookie(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let token = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let current = sessions(&app, &token).await[0]["id"].clone();
    extra_session(&app, "m@example.com").await;
    let other = sessions(&app, &token)
        .await
        .into_iter()
        .map(|s| s["id"].clone())
        .find(|id| *id != current)
        .unwrap();
    let revoke = |id: &Value| format!("/me/sessions/{}", id.as_str().unwrap());

    let res = call(&app, "DELETE", &revoke(&other), Some(&token)).await;
    assert_eq!(res.status(), 204);
    assert_eq!(set_cookies(&res), Vec::<String>::new());

    let res = call(&app, "DELETE", &revoke(&current), Some(&token)).await;
    assert_eq!(res.status(), 204);
    let cookies = set_cookies(&res);
    assert!(
        cookies
            .iter()
            .any(|c| c.starts_with("shelf_session=;") && c.contains("Max-Age=0")),
        "{cookies:?}"
    );
}
