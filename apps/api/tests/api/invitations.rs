//! Invitations, their redemption at first Google login, and choosing a
//! display name, over the real HTTP surface.

use crate::support::*;
use axum::response::Response;
use serde_json::{Value, json};
use sqlx::PgPool;

const ADMIN: &str = "admin@example.com";

async fn setup(pool: PgPool) -> (TestApp, FakeGoogle, String) {
    let app = TestApp::new(pool).await;
    let google = FakeGoogle::mount(&app).await;
    let admin = bearer_for(&app, "sub-admin", ADMIN, "admin").await;
    (app, google, admin)
}

use crate::support::api_raw as call;

async fn invite(app: &TestApp, admin: &str, email: &str) -> Response {
    call(
        app,
        "POST",
        "/invitations",
        Some(admin),
        Some(json!({ "email": email })),
    )
    .await
}

async fn invitation_status(app: &TestApp, email: &str) -> Vec<String> {
    sqlx::query_scalar("SELECT status FROM invitations WHERE email = $1 ORDER BY invited_at")
        .bind(email)
        .fetch_all(&app.db)
        .await
        .unwrap()
}

async fn user_count(app: &TestApp) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&app.db)
        .await
        .unwrap()
}

// ---- POST /invitations ---------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_invites_an_email(pool: PgPool) {
    let (app, _g, admin) = setup(pool).await;
    let res = invite(&app, &admin, " New.Person@Example.com ").await;
    assert_eq!(res.status(), 201);
    let inv = json_body(res).await;
    assert_eq!(inv["email"], "new.person@example.com");
    assert_eq!(inv["status"], "pending");
    assert!(inv["id"].is_string() && inv["invited_at"].is_string());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn inviting_requires_login_and_an_admin(pool: PgPool) {
    let (app, _g, _admin) = setup(pool).await;
    let body = Some(json!({ "email": "x@example.com" }));
    let res = call(&app, "POST", "/invitations", None, body.clone()).await;
    assert_eq!(res.status(), 401);
    let member = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let res = call(&app, "POST", "/invitations", Some(&member), body).await;
    assert_eq!(res.status(), 403);
    assert_eq!(
        invitation_status(&app, "x@example.com").await,
        [] as [std::string::String; 0]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn at_most_one_live_invitation_per_email(pool: PgPool) {
    let (app, _g, admin) = setup(pool).await;
    assert_eq!(invite(&app, &admin, "a@example.com").await.status(), 201);
    let res = invite(&app, &admin, "A@EXAMPLE.com").await;
    assert_eq!(res.status(), 409);
    assert_eq!(json_body(res).await["code"], "conflict");
    // Someone who already joined cannot be invited again.
    let res = invite(&app, &admin, ADMIN).await;
    assert_eq!(res.status(), 409);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn malformed_emails_are_rejected(pool: PgPool) {
    let (app, _g, admin) = setup(pool).await;
    for bad in ["", "nope", "a@", "@b.com", "a b@c.com", "a@b@c.com"] {
        assert_eq!(invite(&app, &admin, bad).await.status(), 422, "{bad:?}");
    }
}

// ---- GET /invitations ----------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_lists_invitations(pool: PgPool) {
    let (app, _g, admin) = setup(pool).await;
    invite(&app, &admin, "one@example.com").await;
    invite(&app, &admin, "two@example.com").await;
    let res = call(&app, "GET", "/invitations", Some(&admin), None).await;
    assert_eq!(res.status(), 200);
    let list = json_body(res).await;
    let emails: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["email"].as_str().unwrap())
        .collect();
    assert_eq!(emails, ["two@example.com", "one@example.com"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn listing_requires_login_and_an_admin(pool: PgPool) {
    let (app, _g, admin) = setup(pool).await;
    invite(&app, &admin, "one@example.com").await;
    assert_eq!(
        call(&app, "GET", "/invitations", None, None).await.status(),
        401
    );
    let member = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let res = call(&app, "GET", "/invitations", Some(&member), None).await;
    assert_eq!(res.status(), 403);
}

// ---- DELETE /invitations/{id} -------------------------------------------

async fn invitation_id(app: &TestApp, admin: &str, email: &str) -> String {
    let res = invite(app, admin, email).await;
    assert_eq!(res.status(), 201);
    json_body(res).await["id"].as_str().unwrap().to_string()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn revoking_then_reinviting_works(pool: PgPool) {
    let (app, _g, admin) = setup(pool).await;
    let id = invitation_id(&app, &admin, "a@example.com").await;
    let res = call(
        &app,
        "DELETE",
        &format!("/invitations/{id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(res.status(), 204);
    assert_eq!(invitation_status(&app, "a@example.com").await, ["revoked"]);
    // Revoking twice is a 404: there is no pending Invitation any more.
    let res = call(
        &app,
        "DELETE",
        &format!("/invitations/{id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(res.status(), 404);
    assert_eq!(invite(&app, &admin, "a@example.com").await.status(), 201);
    assert_eq!(
        invitation_status(&app, "a@example.com").await,
        ["revoked", "pending"]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn revoking_requires_login_and_an_admin(pool: PgPool) {
    let (app, _g, admin) = setup(pool).await;
    let id = invitation_id(&app, &admin, "a@example.com").await;
    let path = format!("/invitations/{id}");
    assert_eq!(call(&app, "DELETE", &path, None, None).await.status(), 401);
    let member = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let res = call(&app, "DELETE", &path, Some(&member), None).await;
    assert_eq!(res.status(), 403);
    assert_eq!(invitation_status(&app, "a@example.com").await, ["pending"]);
    let unknown = format!("/invitations/{}", uuid::Uuid::now_v7());
    let res = call(&app, "DELETE", &unknown, Some(&admin), None).await;
    assert_eq!(res.status(), 404);
}

// ---- redeeming at first login -------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn first_login_redeems_the_invitation_case_insensitively(pool: PgPool) {
    let (app, google, admin) = setup(pool).await;
    invite(&app, &admin, "guest@example.com").await;
    let cookie = session_for(&app, &google, "sub-guest", "Guest@Example.COM").await;

    let me = json_body(get_with(&app, "/me", ("cookie", &cookie)).await).await;
    assert_eq!(me["role"], "member");
    assert_eq!(me["email"], "guest@example.com");
    assert_eq!(me["display_name"], Value::Null);
    assert_eq!(me["google_name"], "Test Person");
    assert_eq!(
        invitation_status(&app, "guest@example.com").await,
        ["accepted"]
    );
    let bound: String = sqlx::query_scalar("SELECT google_sub FROM users WHERE email = $1")
        .bind("guest@example.com")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(bound, "sub-guest");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn later_logins_use_the_sub_even_after_a_google_email_change(pool: PgPool) {
    let (app, google, admin) = setup(pool).await;
    invite(&app, &admin, "guest@example.com").await;
    let first = session_for(&app, &google, "sub-guest", "guest@example.com").await;
    let id = json_body(get_with(&app, "/me", ("cookie", &first)).await).await["id"].clone();

    let again = session_for(&app, &google, "sub-guest", "renamed@elsewhere.com").await;
    let me = json_body(get_with(&app, "/me", ("cookie", &again)).await).await;
    assert_eq!(me["id"], id);
    assert_eq!(me["email"], "guest@example.com");
    assert_eq!(user_count(&app).await, 2);
}

fn assert_refused(res: &Response) {
    assert_eq!(res.status(), 303);
    assert_eq!(location(res), "http://localhost:5173/login?error=1");
    assert!(cookie_pair(res, "shelf_session").is_none());
}

async fn describe(res: Response) -> (u16, Vec<(String, String)>, Vec<u8>) {
    let status = res.status().as_u16();
    let mut headers: Vec<(String, String)> = res
        .headers()
        .iter()
        .filter(|(k, _)| !matches!(k.as_str(), "date" | "x-request-id"))
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap().to_string()))
        .collect();
    headers.sort();
    (status, headers, body_bytes(res).await)
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn not_invited_revoked_and_unverified_fail_identically(pool: PgPool) {
    let (app, google, admin) = setup(pool).await;
    let id = invitation_id(&app, &admin, "revoked@example.com").await;
    call(
        &app,
        "DELETE",
        &format!("/invitations/{id}"),
        Some(&admin),
        None,
    )
    .await;
    invite(&app, &admin, "unverified@example.com").await;

    let mut seen = Vec::new();
    for token in [
        IdToken::new("s1", "stranger@example.com"),
        IdToken::new("s2", "revoked@example.com"),
        IdToken::new("s3", "unverified@example.com").unverified(),
    ] {
        let res = web_login(&app, &google, token).await;
        assert_refused(&res);
        seen.push(describe(res).await);
    }
    assert_eq!(seen[0], seen[1]);
    assert_eq!(seen[0], seen[2]);
    // Nothing was created or consumed.
    assert_eq!(user_count(&app).await, 1);
    assert_eq!(
        invitation_status(&app, "unverified@example.com").await,
        ["pending"]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_accepted_invitation_cannot_be_redeemed_by_another_identity(pool: PgPool) {
    let (app, google, admin) = setup(pool).await;
    invite(&app, &admin, "guest@example.com").await;
    session_for(&app, &google, "sub-guest", "guest@example.com").await;
    let res = web_login(
        &app,
        &google,
        IdToken::new("sub-other", "guest@example.com"),
    )
    .await;
    assert_refused(&res);
    assert_eq!(user_count(&app).await, 2);
}

// ---- PATCH /me -------------------------------------------

async fn rename(app: &TestApp, bearer: Option<&str>, name: &str) -> Response {
    call(
        app,
        "PATCH",
        "/me",
        bearer,
        Some(json!({ "display_name": name })),
    )
    .await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_chooses_and_changes_their_display_name(pool: PgPool) {
    let (app, _g, _admin) = setup(pool).await;
    let me = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let res = rename(&app, Some(&me), "  Mia  ").await;
    assert_eq!(res.status(), 200);
    assert_eq!(json_body(res).await["display_name"], "Mia");
    // Changing only the case of one's own name is not a collision.
    assert_eq!(rename(&app, Some(&me), "MIA").await.status(), 200);
    let res = call(&app, "GET", "/me", Some(&me), None).await;
    assert_eq!(json_body(res).await["display_name"], "MIA");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn display_names_are_unique_case_insensitively(pool: PgPool) {
    let (app, _g, _admin) = setup(pool).await;
    let a = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    let b = bearer_for(&app, "sub-b", "b@example.com", "member").await;
    assert_eq!(rename(&app, Some(&a), "Mia").await.status(), 200);
    let res = rename(&app, Some(&b), "mIA").await;
    assert_eq!(res.status(), 409);
    assert_eq!(json_body(res).await["code"], "conflict");
    // The loser keeps no name; the winner is untouched.
    let b_me = json_body(call(&app, "GET", "/me", Some(&b), None).await).await;
    assert_eq!(b_me["display_name"], Value::Null);
    let a_me = json_body(call(&app, "GET", "/me", Some(&a), None).await).await;
    assert_eq!(a_me["display_name"], "Mia");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn renaming_requires_login_and_a_valid_name(pool: PgPool) {
    let (app, _g, _admin) = setup(pool).await;
    assert_eq!(rename(&app, None, "Mia").await.status(), 401);
    let me = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let too_long = "x".repeat(41);
    for bad in ["", "   ", too_long.as_str(), "line\nbreak"] {
        assert_eq!(rename(&app, Some(&me), bad).await.status(), 422, "{bad:?}");
    }
}

async fn my_profile(app: &TestApp, bearer: &str) -> Value {
    json_body(call(app, "GET", "/me", Some(bearer), None).await).await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_new_user_reads_french_and_changes_name_and_language(pool: PgPool) {
    let (app, _g, _admin) = setup(pool).await;
    let me = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let other = bearer_for(&app, "sub-o", "o@example.com", "member").await;
    assert_eq!(my_profile(&app, &me).await["language"], "fr");

    // Only the language: no name has to be sent, or chosen yet.
    let body = json!({ "language": "en" });
    let res = call(&app, "PATCH", "/me", Some(&me), Some(body)).await;
    assert_eq!(res.status(), 200);
    let changed = json_body(res).await;
    assert_eq!(changed["language"], "en");
    assert_eq!(changed["display_name"], Value::Null);

    // Only the name: the language stays.
    assert_eq!(rename(&app, Some(&me), "Mia").await.status(), 200);
    assert_eq!(my_profile(&app, &me).await["language"], "en");

    let body = json!({ "display_name": "Maya", "language": "fr" });
    let res = call(&app, "PATCH", "/me", Some(&me), Some(body)).await;
    assert_eq!(res.status(), 200);
    let changed = my_profile(&app, &me).await;
    assert_eq!(changed["display_name"], "Maya");
    assert_eq!(changed["language"], "fr");

    let body = json!({ "language": "en" });
    assert_eq!(
        call(&app, "PATCH", "/me", Some(&me), Some(body))
            .await
            .status(),
        200
    );
    assert_eq!(my_profile(&app, &other).await["language"], "fr");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_refused_profile_change_changes_nothing(pool: PgPool) {
    let (app, _g, _admin) = setup(pool).await;
    let body = json!({ "language": "en" });
    let res = call(&app, "PATCH", "/me", None, Some(body)).await;
    assert_eq!(res.status(), 401);

    let me = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    let other = bearer_for(&app, "sub-o", "o@example.com", "member").await;
    assert_eq!(rename(&app, Some(&other), "Mia").await.status(), 200);
    for bad in [
        json!({}),
        json!({ "language": "de" }),
        json!({ "language": null }),
        json!({ "display_name": null, "language": "en" }),
        json!({ "display_name": "", "language": "en" }),
    ] {
        let res = call(&app, "PATCH", "/me", Some(&me), Some(bad.clone())).await;
        assert_eq!(res.status(), 422, "{bad}");
    }
    // A taken name takes the language sent with it down too.
    let body = json!({ "display_name": "mia", "language": "en" });
    let res = call(&app, "PATCH", "/me", Some(&me), Some(body)).await;
    assert_eq!(res.status(), 409);
    let unchanged = my_profile(&app, &me).await;
    assert_eq!(unchanged["language"], "fr");
    assert_eq!(unchanged["display_name"], Value::Null);
}

/// The database counts characters as the app does, so the longest name the
/// app takes fits.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_longest_display_name_fits_the_database_and_no_longer_one(pool: PgPool) {
    let u = users(pool.clone()).await;
    let body = json!({ "display_name": "é".repeat(40) });
    let (status, me) = api(&u.app, "PATCH", "/me", Some(&u.ann), Some(body)).await;
    assert_eq!(status, 200, "{me}");
    let sql = "UPDATE users SET display_name = $1 WHERE display_name IS NOT NULL";
    assert_eq!(
        refused_by(&pool, sql, &"é".repeat(41)).await.as_deref(),
        Some("users_display_name_length")
    );
}
