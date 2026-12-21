//! Libraries and their visibility, over the real HTTP surface.

use crate::support::*;
use axum::{body::Body, http::Request, response::Response};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn call(
    app: &TestApp,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> Response {
    let mut req = Request::builder().method(method).uri(path);
    // Without a bearer token the web Origin is required (CSRF check), so a
    // missing login shows up as 401 rather than 403.
    req = match bearer {
        Some(t) => req.header("authorization", format!("Bearer {t}")),
        None => req.header("origin", WEB_ORIGIN),
    };
    let body = match body {
        Some(b) => {
            req = req.header("content-type", "application/json");
            Body::from(b.to_string())
        }
        None => Body::empty(),
    };
    send(app.router.clone(), req.body(body).unwrap()).await
}

async fn get_json(app: &TestApp, path: &str, bearer: &str) -> (u16, Value) {
    let res = call(app, "GET", path, Some(bearer), None).await;
    (res.status().as_u16(), json_body(res).await)
}

// ---- A Library exists from first login ------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_has_a_private_library_after_first_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let google = FakeGoogle::mount(&app.mock).await;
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
    assert_eq!(lib["visibility"], "private");
    assert!(lib["id"].is_string() && lib["created_at"].is_string());
    assert!(lib["owner"]["id"].is_string());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_invited_user_has_a_private_library_after_first_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let google = FakeGoogle::mount(&app.mock).await;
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
    assert_eq!(json_body(res).await["visibility"], "private");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn reading_your_library_requires_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let res = call(&app, "GET", "/me/library", None, None).await;
    assert_eq!(res.status(), 401);
}

// ---- Helpers for several Users --------------------------------------------

async fn own_id(app: &TestApp, bearer: &str) -> String {
    let (status, lib) = get_json(app, "/me/library", bearer).await;
    assert_eq!(status, 200);
    lib["id"].as_str().unwrap().to_string()
}

async fn set_visibility(app: &TestApp, bearer: &str, visibility: &str) -> Response {
    call(
        app,
        "PATCH",
        "/me/library",
        Some(bearer),
        Some(json!({ "visibility": visibility })),
    )
    .await
}

/// Whether `value` holds a key called `notes` anywhere. Every response a
/// viewer can get is checked with this; later tickets that add Library Items
/// extend the fixtures, not the assertion.
fn mentions_notes(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.contains_key("notes") || map.values().any(mentions_notes),
        Value::Array(items) => items.iter().any(mentions_notes),
        _ => false,
    }
}

// ---- PATCH /me/library -----------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_toggles_their_library_visibility(pool: PgPool) {
    let u = users(pool).await;
    let res = set_visibility(&u.app, &u.ann, "visible").await;
    assert_eq!(res.status(), 200);
    assert_eq!(json_body(res).await["visibility"], "visible");
    assert_eq!(
        get_json(&u.app, "/me/library", &u.ann).await.1["visibility"],
        "visible"
    );
    let res = set_visibility(&u.app, &u.ann, "private").await;
    assert_eq!(json_body(res).await["visibility"], "private");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn toggling_requires_login(pool: PgPool) {
    let u = users(pool).await;
    let body = Some(json!({ "visibility": "visible" }));
    let res = call(&u.app, "PATCH", "/me/library", None, body).await;
    assert_eq!(res.status(), 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn toggling_only_ever_changes_your_own_library(pool: PgPool) {
    let u = users(pool).await;
    set_visibility(&u.app, &u.bob, "visible").await;
    // Bob has no way to name Ann's Library; Ann's stays private.
    assert_eq!(
        get_json(&u.app, "/me/library", &u.ann).await.1["visibility"],
        "private"
    );
    assert_eq!(
        get_json(&u.app, "/me/library", &u.bob).await.1["visibility"],
        "visible"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unknown_visibility_is_rejected(pool: PgPool) {
    let u = users(pool).await;
    let res = set_visibility(&u.app, &u.ann, "friends").await;
    assert!(res.status().is_client_error());
    assert_eq!(
        get_json(&u.app, "/me/library", &u.ann).await.1["visibility"],
        "private"
    );
}

// ---- GET /libraries (directory) --------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_directory_lists_only_visible_libraries(pool: PgPool) {
    let u = users(pool).await;
    let ann_lib = own_id(&u.app, &u.ann).await;
    set_visibility(&u.app, &u.ann, "visible").await;
    // Bob and the Admin stay private.
    let (status, list) = get_json(&u.app, "/libraries", &u.bob).await;
    assert_eq!(status, 200);
    let ids: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [ann_lib.as_str()]);
    assert_eq!(list[0]["is_own"], false);
    assert!(!mentions_notes(&list));
    // Hiding it again removes it.
    set_visibility(&u.app, &u.ann, "private").await;
    let (_, list) = get_json(&u.app, "/libraries", &u.bob).await;
    assert_eq!(list, json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_directory_marks_your_own_visible_library(pool: PgPool) {
    let u = users(pool).await;
    set_visibility(&u.app, &u.ann, "visible").await;
    let (_, list) = get_json(&u.app, "/libraries", &u.ann).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["is_own"], true);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_directory_requires_login_and_hides_private_libraries_from_admins(pool: PgPool) {
    let u = users(pool).await;
    assert_eq!(
        call(&u.app, "GET", "/libraries", None, None).await.status(),
        401
    );
    let (status, list) = get_json(&u.app, "/libraries", &u.admin).await;
    assert_eq!(status, 200);
    // Ann, Bob and the Admin all have private Libraries; the Admin sees none.
    assert_eq!(list, json!([]));
}

// ---- GET /libraries/{id} ---------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_views_another_users_visible_library(pool: PgPool) {
    let u = users(pool).await;
    let ann_lib = own_id(&u.app, &u.ann).await;
    set_visibility(&u.app, &u.ann, "visible").await;
    let (status, view) = get_json(&u.app, &format!("/libraries/{ann_lib}"), &u.bob).await;
    assert_eq!(status, 200);
    assert_eq!(view["library"]["id"], ann_lib.as_str());
    assert_eq!(view["library"]["visibility"], "visible");
    assert_eq!(view["library"]["is_own"], false);
    assert_eq!(view["items"], json!([]));
    // Admins view visible Libraries like anyone else.
    let (status, _) = get_json(&u.app, &format!("/libraries/{ann_lib}"), &u.admin).await;
    assert_eq!(status, 200);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn viewing_a_library_requires_login(pool: PgPool) {
    let u = users(pool).await;
    let ann_lib = own_id(&u.app, &u.ann).await;
    set_visibility(&u.app, &u.ann, "visible").await;
    let res = call(&u.app, "GET", &format!("/libraries/{ann_lib}"), None, None).await;
    assert_eq!(res.status(), 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn another_users_private_library_is_a_404_even_for_admins(pool: PgPool) {
    let u = users(pool).await;
    let ann_lib = own_id(&u.app, &u.ann).await;
    let missing = uuid::Uuid::now_v7();

    let mut seen = Vec::new();
    for (who, path) in [
        (&u.bob, format!("/libraries/{ann_lib}")),
        (&u.admin, format!("/libraries/{ann_lib}")),
        (&u.bob, format!("/libraries/{missing}")),
    ] {
        let res = call(&u.app, "GET", &path, Some(who), None).await;
        let status = res.status().as_u16();
        let mut problem = json_body(res).await;
        problem.as_object_mut().unwrap().remove("request_id");
        seen.push((status, problem));
    }
    assert_eq!(seen[0].0, 404);
    // Indistinguishable from a Library that does not exist.
    assert_eq!(seen[0], seen[2]);
    assert_eq!(seen[1], seen[2]);

    // The owner always sees their own, private or not.
    let (status, view) = get_json(&u.app, &format!("/libraries/{ann_lib}"), &u.ann).await;
    assert_eq!(status, 200);
    assert_eq!(view["library"]["is_own"], true);

    // Hiding a visible Library makes it a 404 again.
    set_visibility(&u.app, &u.ann, "visible").await;
    assert_eq!(
        get_json(&u.app, &format!("/libraries/{ann_lib}"), &u.bob)
            .await
            .0,
        200
    );
    set_visibility(&u.app, &u.ann, "private").await;
    assert_eq!(
        get_json(&u.app, &format!("/libraries/{ann_lib}"), &u.bob)
            .await
            .0,
        404
    );
}

// ---- Viewers never get notes ------------------------------------------------

/// Ann's Library holds items with notes (a shared Edition, a Wishlist item and
/// a manual Edition); no viewer response may mention them.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn viewer_responses_never_include_notes(pool: PgPool) {
    let u = users(pool.clone()).await;
    add_items_with_notes(&u, &pool).await;
    let ann_lib = own_id(&u.app, &u.ann).await;
    set_visibility(&u.app, &u.ann, "visible").await;
    for path in [format!("/libraries/{ann_lib}"), "/libraries".to_string()] {
        for viewer in [&u.bob, &u.admin] {
            let (status, body) = get_json(&u.app, &path, viewer).await;
            assert_eq!(status, 200, "{path}");
            assert!(!mentions_notes(&body), "{path} leaked notes: {body}");
        }
    }
    // Not a vacuous pass: the items are really there, and the secret text is nowhere.
    let (_, view) = get_json(&u.app, &format!("/libraries/{ann_lib}"), &u.bob).await;
    assert_eq!(view["items"].as_array().unwrap().len(), 3);
    assert!(!view.to_string().contains(SECRET));
    // The owner reads the notes through their own endpoint only.
    let (_, own) = get_json(&u.app, "/me/library/items", &u.ann).await;
    assert!(own.to_string().contains(SECRET));
}

// ---- Migration backfill ------------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_migration_backfills_a_private_library_for_existing_users(pool: PgPool) {
    let u = users(pool).await;
    sqlx::query("DELETE FROM libraries")
        .execute(&u.app.db)
        .await
        .unwrap();
    let migration = include_str!("../../migrations/20261220300000_libraries.sql");
    let backfill = &migration[migration.find("INSERT INTO libraries").unwrap()..];
    sqlx::query(backfill).execute(&u.app.db).await.unwrap();
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT id::text, visibility FROM libraries")
        .fetch_all(&u.app.db)
        .await
        .unwrap();
    assert_eq!(rows.len(), 3);
    for (id, visibility) in rows {
        assert_eq!(visibility, "private");
        assert_eq!(&id[14..15], "7", "{id} is not a UUID v7");
    }
    assert_eq!(get_json(&u.app, "/me/library", &u.ann).await.0, 200);
    // Running it again changes nothing.
    sqlx::query(backfill).execute(&u.app.db).await.unwrap();
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM libraries")
        .fetch_one(&u.app.db)
        .await
        .unwrap();
    assert_eq!(n, 3);
}

// ---- Library Items in a viewed Library ----------------------------------------

const SECRET: &str = "my private thoughts";
/// The ISBN Ann gave her manual Edition: hers alone, like her notes.
const MANUAL_ISBN: &str = "9781861972712";

/// Give Ann three items, each with notes: owned, Wishlist and manual.
async fn add_items_with_notes(u: &Users, pool: &PgPool) {
    let shared = shared_edition(pool, "9780140328721", "Shared Book").await;
    let wanted = shared_edition(pool, "9780306406157", "Wanted Book").await;
    let (_, manual) = api(
        &u.app,
        "POST",
        "/editions",
        Some(&u.ann),
        Some(json!({ "title": "Manual Audio", "format": "audio", "isbn13": MANUAL_ISBN })),
    )
    .await;
    for (edition, ownership) in [
        (shared.to_string(), "owned"),
        (wanted.to_string(), "wishlist"),
        (manual["id"].as_str().unwrap().to_string(), "owned"),
    ] {
        let (status, item) = api(
            &u.app,
            "POST",
            "/me/library/items",
            Some(&u.ann),
            Some(json!({ "edition_id": edition, "ownership": ownership })),
        )
        .await;
        assert_eq!(status, 201, "{item}");
        let path = format!("/me/library/items/{}", item["id"].as_str().unwrap());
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
async fn a_viewer_sees_edition_metadata_ownership_and_rating(pool: PgPool) {
    let u = users(pool.clone()).await;
    add_items_with_notes(&u, &pool).await;
    let ann_lib = own_id(&u.app, &u.ann).await;
    set_visibility(&u.app, &u.ann, "visible").await;
    let (status, view) = get_json(&u.app, &format!("/libraries/{ann_lib}"), &u.bob).await;
    assert_eq!(status, 200);
    let items = view["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(items[0]["edition"]["title"], "Shared Book");
    assert_eq!(items[0]["edition"]["authors"], json!(["Some Author"]));
    assert_eq!(items[0]["ownership"], "owned");
    assert_eq!(items[0]["rating"], 5);
    assert_eq!(items[0]["tags"], json!([]));
    assert_eq!(items[1]["ownership"], "wishlist");
    assert_eq!(items[2]["edition"]["title"], "Manual Audio");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_viewer_sees_a_manual_edition_but_never_its_isbn(pool: PgPool) {
    let u = users(pool.clone()).await;
    add_items_with_notes(&u, &pool).await;
    let ann_lib = own_id(&u.app, &u.ann).await;
    set_visibility(&u.app, &u.ann, "visible").await;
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

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn items_of_a_private_library_stay_hidden(pool: PgPool) {
    let u = users(pool.clone()).await;
    add_items_with_notes(&u, &pool).await;
    let ann_lib = own_id(&u.app, &u.ann).await;
    let (status, body) = get_json(&u.app, &format!("/libraries/{ann_lib}"), &u.bob).await;
    assert_eq!(status, 404);
    assert!(!body.to_string().contains("Shared Book"));
    // Even her own view of the Library carries no notes; they come from /me/library/items.
    let (status, own) = get_json(&u.app, &format!("/libraries/{ann_lib}"), &u.ann).await;
    assert_eq!(status, 200);
    assert_eq!(own["items"].as_array().unwrap().len(), 3);
    assert!(!mentions_notes(&own));
}
