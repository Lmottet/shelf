//! Libraries, over the real HTTP surface.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::support::api_raw as call;

async fn get_json(app: &TestApp, path: &str, bearer: &str) -> (u16, Value) {
    let res = call(app, "GET", path, Some(bearer), None).await;
    (res.status().as_u16(), json_body(res).await)
}

// ---- A Library exists from first login ------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_has_a_library_after_first_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let google = FakeGoogle::mount(&app).await;
    let res = web_login(
        &app,
        &google,
        IdToken::new("sub-admin", "admin@example.com"),
    )
    .await;
    let cookie = cookie_pair(&res, "shelf_session").unwrap();
    let res = get_with(&app, "/me/library", ("cookie", &cookie)).await;
    assert_eq!(res.status(), 200);
    let lib = json_body(res).await;
    assert!(lib["id"].is_string() && lib["created_at"].is_string());
    assert!(lib["owner"]["id"].is_string());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_invited_user_has_a_library_after_first_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let google = FakeGoogle::mount(&app).await;
    let admin = bearer_for(&app, "sub-admin", "admin@example.com", "admin").await;
    let res = call(
        &app,
        "POST",
        "/invitations",
        Some(&admin),
        Some(json!({ "email": "new@example.com" })),
    )
    .await;
    assert_eq!(res.status(), 201);
    let cookie = session_for(&app, &google, "sub-new", "new@example.com").await;
    let res = get_with(&app, "/me/library", ("cookie", &cookie)).await;
    assert_eq!(res.status(), 200);
    assert!(json_body(res).await["id"].is_string());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn reading_your_library_requires_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let res = call(&app, "GET", "/me/library", None, None).await;
    assert_eq!(res.status(), 401);
}

// ---- Every Library is readable by every User -------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_directory_lists_every_library_and_marks_your_own(pool: PgPool) {
    let u = users(pool).await;
    let ann_lib = library_id(&u, &u.ann).await;
    let (status, directory) = get_json(&u.app, "/libraries", &u.ann).await;
    assert_eq!(status, 200);
    let libraries = directory.as_array().unwrap();
    assert_eq!(libraries.len(), 3);
    for library in libraries {
        assert_eq!(library["is_own"], library["id"] == ann_lib.as_str());
    }
    assert_eq!(
        call(&u.app, "GET", "/libraries", None, None).await.status(),
        401
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_views_another_users_library(pool: PgPool) {
    let u = users(pool).await;
    let ann_lib = library_id(&u, &u.ann).await;
    for viewer in [&u.bob, &u.admin] {
        let (status, view) = get_json(&u.app, &format!("/libraries/{ann_lib}"), viewer).await;
        assert_eq!(status, 200);
        assert_eq!(view["library"]["id"], ann_lib.as_str());
        assert_eq!(view["library"]["is_own"], false);
        assert_eq!(view["items"], json!([]));
    }
    let unknown = format!("/libraries/{}", uuid::Uuid::now_v7());
    assert_eq!(get_json(&u.app, &unknown, &u.bob).await.0, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn viewing_a_library_requires_login(pool: PgPool) {
    let u = users(pool).await;
    let ann_lib = library_id(&u, &u.ann).await;
    let res = call(&u.app, "GET", &format!("/libraries/{ann_lib}"), None, None).await;
    assert_eq!(res.status(), 401);
}

// ---- Migration backfill ------------------------------------------------------

/// Users who joined before Libraries existed get a private one when the
/// migration runs: seeded on the schema the previous release left behind.
#[sqlx::test(migrations = false)]
async fn the_migration_backfills_a_private_library_for_existing_users(pool: PgPool) {
    migrations::before(&pool, "libraries").await;
    for (email, sub) in [("a@example.com", "sub-a"), ("b@example.com", "sub-b")] {
        sqlx::query(
            "INSERT INTO users (id, email, google_sub, role, created_at)
             VALUES ($1, $2, $3, 'member', now())",
        )
        .bind(uuid::Uuid::now_v7())
        .bind(email)
        .bind(sub)
        .execute(&pool)
        .await
        .unwrap();
    }
    migrations::rest(&pool).await;
    let rows: Vec<(uuid::Uuid, String)> = sqlx::query_as(
        "SELECT l.id, l.visibility FROM users u JOIN libraries l ON l.user_id = u.id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 2, "every existing User got a Library");
    for (id, visibility) in rows {
        assert_eq!(visibility, "private");
        assert_eq!(id.get_version_num(), 7, "{id} is not a UUID v7");
    }
}

// ---- Library Items in a viewed Library ----------------------------------------

const SECRET: &str = "my private thoughts";
/// The ISBN Ann gave her manual Edition, hers alone.
const MANUAL_ISBN: &str = "9781861972712";

/// Give Ann three items, each with notes: owned, Wishlist and manual.
async fn add_items_with_notes(u: &Users, pool: &PgPool) {
    let shared = shared_edition(pool, "9780140328721", "Shared Book").await;
    let authors = json!({ "authors": [{ "name": "Some Author" }] });
    correct_edition(u, shared, authors).await;
    let wanted = shared_edition(pool, "9780306406157", "Wanted Book").await;
    let body = json!({ "title": "Manual Audio", "format": "audio", "isbn13": MANUAL_ISBN });
    let manual = create_manual_edition(u, &u.ann, body).await;
    for (edition, ownership) in [
        (shared.to_string(), "owned"),
        (wanted.to_string(), "wishlist"),
        (manual["id"].as_str().unwrap().to_string(), "owned"),
    ] {
        let item = add_to_library(u, &u.ann, edition, ownership).await;
        let path = format!("/me/library/items/{item}");
        let (status, _) = api(
            &u.app,
            "PATCH",
            &path,
            Some(&u.ann),
            Some(json!({ "notes": SECRET, "rating": 5 })),
        )
        .await;
        assert_eq!(status, 200);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_viewer_sees_edition_metadata_ownership_rating_and_notes(pool: PgPool) {
    let u = users(pool.clone()).await;
    add_items_with_notes(&u, &pool).await;
    let ann_lib = library_id(&u, &u.ann).await;
    let (status, view) = get_json(&u.app, &format!("/libraries/{ann_lib}"), &u.bob).await;
    assert_eq!(status, 200);
    let items = view["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(items[0]["edition"]["title"], "Shared Book");
    assert_eq!(author_names(&items[0]["edition"]), json!(["Some Author"]));
    assert_eq!(items[0]["ownership"], "owned");
    assert_eq!(items[0]["rating"], 5);
    assert_eq!(items[0]["notes"], SECRET);
    assert_eq!(items[0]["tags"], json!([]));
    assert_eq!(items[1]["ownership"], "wishlist");
    assert_eq!(items[2]["edition"]["title"], "Manual Audio");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_viewer_sees_a_manual_edition_but_never_its_isbn(pool: PgPool) {
    let u = users(pool.clone()).await;
    add_items_with_notes(&u, &pool).await;
    let ann_lib = library_id(&u, &u.ann).await;
    let (_, view) = get_json(&u.app, &format!("/libraries/{ann_lib}"), &u.bob).await;
    let manual = &view["items"][2]["edition"];
    assert_eq!(manual["title"], "Manual Audio");
    assert_eq!(manual["is_manual"], true);
    assert!(manual["isbn13"].is_null(), "{manual}");
    // Shared Editions keep their ISBN for viewers.
    assert_eq!(view["items"][0]["edition"]["isbn13"], "9780140328721");
    // Ann still sees it on her own items, and Bob cannot fetch the Edition itself.
    let (_, own) = get_json(&u.app, "/me/library/items", &u.ann).await;
    assert!(own.to_string().contains(MANUAL_ISBN));
    let id = manual["id"].as_str().unwrap();
    assert_eq!(
        get_json(&u.app, &format!("/editions/{id}"), &u.bob).await.0,
        404
    );
}
