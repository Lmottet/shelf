//! Tags: the global Admin-owned list, applying them to your own items.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn call(
    u: &Users,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (u16, Value) {
    api(&u.app, method, path, bearer, body).await
}

// ---- POST /tags ----------------------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_creates_a_tag(pool: PgPool) {
    let u = users(pool).await;
    let (status, tag) = call(
        &u,
        "POST",
        "/tags",
        Some(&u.admin),
        Some(json!({ "name": "Cozy", "is_spoiler": false, "color": "#AA00ff" })),
    )
    .await;
    assert_eq!(status, 201, "{tag}");
    assert_eq!(tag["name"], "Cozy");
    assert_eq!(tag["is_spoiler"], false);
    assert_eq!(tag["color"], "#aa00ff");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn creating_a_tag_needs_a_login(pool: PgPool) {
    let u = users(pool).await;
    let (status, _) = call(
        &u,
        "POST",
        "/tags",
        None,
        Some(json!({ "name": "Cozy", "is_spoiler": false, "color": "#aa00ff" })),
    )
    .await;
    assert_eq!(status, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_member_cannot_create_a_tag(pool: PgPool) {
    let u = users(pool).await;
    let (status, _) = call(
        &u,
        "POST",
        "/tags",
        Some(&u.ann),
        Some(json!({ "name": "Cozy", "is_spoiler": false, "color": "#aa00ff" })),
    )
    .await;
    assert_eq!(status, 403);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn tag_names_are_unique_ignoring_case_and_validated(pool: PgPool) {
    let u = users(pool).await;
    create_tag(&u, "Cozy", false, false).await;
    let (status, problem) = call(
        &u,
        "POST",
        "/tags",
        Some(&u.admin),
        Some(json!({ "name": "cOzY", "is_spoiler": true, "color": "#000000" })),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(problem["code"], "conflict");
    for body in [
        json!({ "name": "  ", "is_spoiler": false, "color": "#000000" }),
        json!({ "name": "Ok", "is_spoiler": false, "color": "red" }),
    ] {
        let (status, _) = call(&u, "POST", "/tags", Some(&u.admin), Some(body)).await;
        assert_eq!(status, 422);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_marks_a_new_tag_as_a_mood(pool: PgPool) {
    let u = users(pool).await;
    let body = json!({ "name": "Cozy", "is_spoiler": false, "color": "#aa00ff", "is_mood": true });
    let (status, tag) = call(&u, "POST", "/tags", Some(&u.admin), Some(body)).await;
    assert_eq!(status, 201, "{tag}");
    assert_eq!(tag["is_mood"], true);
    assert_eq!(tag["is_spoiler"], false);
    create_tag(&u, "Twist", true, false).await;
    let (_, list) = call(&u, "GET", "/tags", Some(&u.ann), None).await;
    assert_eq!(list[0]["is_mood"], true);
    assert_eq!(list[1]["is_mood"], false);
    assert_eq!(list[1]["is_spoiler"], true);
}

// ---- GET /tags -----------------------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn any_user_lists_tags_by_name(pool: PgPool) {
    let u = users(pool).await;
    create_tag(&u, "Zen", false, false).await;
    create_tag(&u, "Angst", true, false).await;
    let (status, list) = call(&u, "GET", "/tags", Some(&u.ann), None).await;
    assert_eq!(status, 200);
    let names: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Angst", "Zen"]);
    assert_eq!(list[0]["is_spoiler"], true);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn listing_tags_needs_a_login(pool: PgPool) {
    let u = users(pool).await;
    let (status, _) = call(&u, "GET", "/tags", None, None).await;
    assert_eq!(status, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_list_says_whether_a_tag_is_on_any_library_item(pool: PgPool) {
    let u = users(pool.clone()).await;
    let angst = create_tag(&u, "Angst", false, false).await;
    create_tag(&u, "Zen", false, false).await;
    let edition = shared_edition(&pool, "9780140328721", "Book").await;
    // Someone else's item, on the Wishlist: it counts too.
    let item = add_to_library(&u, &u.bob, edition, "wishlist").await;
    let path = format!("/me/library/items/{item}/tags/{angst}");
    let in_use = async || {
        let (status, list) = call(&u, "GET", "/tags", Some(&u.admin), None).await;
        assert_eq!(status, 200, "{list}");
        [list[0]["in_use"].clone(), list[1]["in_use"].clone()]
    };
    assert_eq!(in_use().await, [json!(false), json!(false)]);
    assert_eq!(call(&u, "PUT", &path, Some(&u.bob), None).await.0, 200);
    assert_eq!(in_use().await, [json!(true), json!(false)]);
    assert_eq!(call(&u, "DELETE", &path, Some(&u.bob), None).await.0, 204);
    assert_eq!(in_use().await, [json!(false), json!(false)]);
}

// ---- PATCH /tags/{id} ----------------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_edits_a_tag(pool: PgPool) {
    let u = users(pool).await;
    let id = create_tag(&u, "Cozy", false, false).await;
    create_tag(&u, "Other", false, false).await;
    let (status, tag) = call(
        &u,
        "PATCH",
        &format!("/tags/{id}"),
        Some(&u.admin),
        Some(json!({ "name": "Comfy", "is_spoiler": true })),
    )
    .await;
    assert_eq!(status, 200, "{tag}");
    assert_eq!(tag["name"], "Comfy");
    assert_eq!(tag["is_spoiler"], true);
    assert_eq!(tag["color"], "#aa00ff");
    let (status, _) = call(
        &u,
        "PATCH",
        &format!("/tags/{id}"),
        Some(&u.admin),
        Some(json!({ "name": "other" })),
    )
    .await;
    assert_eq!(status, 409);
    let (status, _) = call(
        &u,
        "PATCH",
        &format!("/tags/{}", uuid::Uuid::now_v7()),
        Some(&u.admin),
        Some(json!({ "name": "x" })),
    )
    .await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn editing_a_tag_needs_a_login_and_the_admin_role(pool: PgPool) {
    let u = users(pool).await;
    let id = create_tag(&u, "Cozy", false, false).await;
    let path = format!("/tags/{id}");
    let body = || Some(json!({ "name": "Hacked", "is_mood": true }));
    assert_eq!(call(&u, "PATCH", &path, None, body()).await.0, 401);
    assert_eq!(call(&u, "PATCH", &path, Some(&u.ann), body()).await.0, 403);
    let (_, list) = call(&u, "GET", "/tags", Some(&u.ann), None).await;
    assert_eq!(list[0]["name"], "Cozy");
    assert_eq!(list[0]["is_mood"], false);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn turning_a_mood_on_and_off_keeps_the_tag_on_the_item(pool: PgPool) {
    let u = users(pool).await;
    let (item, tag) = item_with_tag_setup(&u).await;
    let apply = format!("/me/library/items/{item}/tags/{tag}");
    call(&u, "PUT", &apply, Some(&u.ann), None).await;
    let path = format!("/tags/{tag}");
    for (change, is_mood) in [
        (json!({ "is_mood": true }), true),
        // Left alone by a change that does not name it.
        (json!({ "name": "Dread" }), true),
        (json!({ "is_mood": false }), false),
    ] {
        let (status, updated) = call(&u, "PATCH", &path, Some(&u.admin), Some(change)).await;
        assert_eq!(status, 200, "{updated}");
        assert_eq!(updated["is_mood"], is_mood);
        assert_eq!(updated["is_spoiler"], true);
        let (_, items) = call(&u, "GET", "/me/library/items", Some(&u.ann), None).await;
        assert_eq!(items[0]["tags"][0]["id"], tag.as_str());
        assert_eq!(items[0]["tags"][0]["is_mood"], is_mood);
    }
}

// ---- DELETE /tags/{id} ---------------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_deletes_a_tag_and_it_leaves_every_item(pool: PgPool) {
    let u = users(pool.clone()).await;
    let id = create_tag(&u, "Cozy", false, false).await;
    let edition = shared_edition(&pool, "9780140328721", "Book").await;
    let item = add_to_library(&u, &u.ann, edition, "owned").await;
    let (status, _) = call(
        &u,
        "PUT",
        &format!("/me/library/items/{item}/tags/{id}"),
        Some(&u.ann),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(&u, "DELETE", &format!("/tags/{id}"), Some(&u.admin), None).await;
    assert_eq!(status, 204);
    let (_, list) = call(&u, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(list[0]["tags"], json!([]));
    let (status, _) = call(&u, "DELETE", &format!("/tags/{id}"), Some(&u.admin), None).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn deleting_a_tag_needs_a_login_and_the_admin_role(pool: PgPool) {
    let u = users(pool).await;
    let id = create_tag(&u, "Cozy", false, false).await;
    let path = format!("/tags/{id}");
    assert_eq!(call(&u, "DELETE", &path, None, None).await.0, 401);
    assert_eq!(call(&u, "DELETE", &path, Some(&u.ann), None).await.0, 403);
    let (_, list) = call(&u, "GET", "/tags", Some(&u.ann), None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
}

// ---- PUT / DELETE /me/library/items/{id}/tags/{tag_id} ---------------------------

async fn item_with_tag_setup(u: &Users) -> (String, String) {
    let edition = shared_edition(&u.pool, "9780140328721", "Book").await;
    let item = add_to_library(u, &u.ann, edition, "owned").await;
    let tag = create_tag(u, "Angst", true, false).await;
    (item, tag)
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_applies_and_removes_a_tag_on_their_item(pool: PgPool) {
    let u = users(pool).await;
    let (item, tag) = item_with_tag_setup(&u).await;
    let path = format!("/me/library/items/{item}/tags/{tag}");
    let (status, body) = call(&u, "PUT", &path, Some(&u.ann), None).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body["tags"],
        json!([{ "id": tag, "name": "Angst", "is_spoiler": true, "is_mood": false, "color": "#aa00ff" }])
    );
    // Applying twice changes nothing.
    let (status, body) = call(&u, "PUT", &path, Some(&u.ann), None).await;
    assert_eq!(status, 200);
    assert_eq!(body["tags"].as_array().unwrap().len(), 1);
    let (_, list) = call(&u, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(list[0]["tags"][0]["name"], "Angst");
    let (status, _) = call(&u, "DELETE", &path, Some(&u.ann), None).await;
    assert_eq!(status, 204);
    let (_, list) = call(&u, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(list[0]["tags"], json!([]));
    // Already removed.
    let (status, _) = call(&u, "DELETE", &path, Some(&u.ann), None).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn applying_a_tag_needs_a_login(pool: PgPool) {
    let u = users(pool).await;
    let (item, tag) = item_with_tag_setup(&u).await;
    let path = format!("/me/library/items/{item}/tags/{tag}");
    assert_eq!(call(&u, "PUT", &path, None, None).await.0, 401);
    assert_eq!(call(&u, "DELETE", &path, None, None).await.0, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn another_users_item_is_a_404_for_tagging(pool: PgPool) {
    let u = users(pool).await;
    let (item, tag) = item_with_tag_setup(&u).await;
    let path = format!("/me/library/items/{item}/tags/{tag}");
    let (status, bob_put) = call(&u, "PUT", &path, Some(&u.bob), None).await;
    assert_eq!(status, 404);
    let missing = format!("/me/library/items/{}/tags/{tag}", uuid::Uuid::now_v7());
    let (status, missing_put) = call(&u, "PUT", &missing, Some(&u.ann), None).await;
    assert_eq!(status, 404);
    assert_eq!(bob_put["code"], missing_put["code"]);
    assert_eq!(bob_put["detail"], missing_put["detail"]);
    // Bob cannot untag Ann's item either, and nothing changed for her.
    call(&u, "PUT", &path, Some(&u.ann), None).await;
    assert_eq!(call(&u, "DELETE", &path, Some(&u.bob), None).await.0, 404);
    let (_, list) = call(&u, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(list[0]["tags"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn applying_an_unknown_tag_is_a_404(pool: PgPool) {
    let u = users(pool).await;
    let (item, _) = item_with_tag_setup(&u).await;
    let path = format!("/me/library/items/{item}/tags/{}", uuid::Uuid::now_v7());
    assert_eq!(call(&u, "PUT", &path, Some(&u.ann), None).await.0, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn viewers_see_a_spoiler_mood_with_both_markers(pool: PgPool) {
    let u = users(pool).await;
    let (item, tag) = item_with_tag_setup(&u).await;
    let mood = Some(json!({ "is_mood": true }));
    call(&u, "PATCH", &format!("/tags/{tag}"), Some(&u.admin), mood).await;
    call(
        &u,
        "PUT",
        &format!("/me/library/items/{item}/tags/{tag}"),
        Some(&u.ann),
        None,
    )
    .await;
    let lib = library_id(&u, &u.ann).await;
    let (status, view) = call(&u, "GET", &format!("/libraries/{lib}"), Some(&u.bob), None).await;
    assert_eq!(status, 200, "{view}");
    let tags = &view["items"][0]["tags"];
    assert_eq!(tags[0]["name"], "Angst");
    assert_eq!(tags[0]["is_spoiler"], true);
    assert_eq!(tags[0]["is_mood"], true);
}

// ---- Tag Suggestions -----------------------------------------------------------

async fn suggest(u: &Users, bearer: &str, name: &str, note: Option<&str>) -> String {
    let (status, s) = call(
        u,
        "POST",
        "/tag-suggestions",
        Some(bearer),
        Some(json!({ "name": name, "note": note })),
    )
    .await;
    assert_eq!(status, 201, "{s}");
    s["id"].as_str().unwrap().to_string()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_suggests_a_tag_with_an_optional_note(pool: PgPool) {
    let u = users(pool).await;
    let (status, s) = call(
        &u,
        "POST",
        "/tag-suggestions",
        Some(&u.ann),
        Some(json!({ "name": " Found family ", "note": "for the cozy ones" })),
    )
    .await;
    assert_eq!(status, 201, "{s}");
    assert_eq!(s["name"], "Found family");
    assert_eq!(s["note"], "for the cozy ones");
    assert_eq!(s["status"], "pending");
    let (status, s) = call(
        &u,
        "POST",
        "/tag-suggestions",
        Some(&u.ann),
        Some(json!({ "name": "No note" })),
    )
    .await;
    assert_eq!(status, 201);
    assert_eq!(s["note"], json!(null));
    let (status, _) = call(
        &u,
        "POST",
        "/tag-suggestions",
        Some(&u.ann),
        Some(json!({ "name": "   " })),
    )
    .await;
    assert_eq!(status, 422);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn suggesting_a_tag_needs_a_login(pool: PgPool) {
    let u = users(pool).await;
    let (status, _) = call(
        &u,
        "POST",
        "/tag-suggestions",
        None,
        Some(json!({ "name": "Cozy" })),
    )
    .await;
    assert_eq!(status, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_lists_only_their_own_suggestions_with_status(pool: PgPool) {
    let u = users(pool).await;
    let mine = suggest(&u, &u.ann, "Mine", None).await;
    suggest(&u, &u.bob, "Bobs", None).await;
    let (status, list) = call(&u, "GET", "/me/tag-suggestions", Some(&u.ann), None).await;
    assert_eq!(status, 200);
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["id"], mine);
    assert_eq!(list[0]["status"], "pending");
    call(
        &u,
        "POST",
        &format!("/tag-suggestions/{mine}/reject"),
        Some(&u.admin),
        None,
    )
    .await;
    let (_, list) = call(&u, "GET", "/me/tag-suggestions", Some(&u.ann), None).await;
    assert_eq!(list[0]["status"], "rejected");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn listing_own_suggestions_needs_a_login(pool: PgPool) {
    let u = users(pool).await;
    let (status, _) = call(&u, "GET", "/me/tag-suggestions", None, None).await;
    assert_eq!(status, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_lists_pending_suggestions_only(pool: PgPool) {
    let u = users(pool).await;
    let first = suggest(&u, &u.ann, "First", Some("why")).await;
    let second = suggest(&u, &u.bob, "Second", None).await;
    let decided = suggest(&u, &u.bob, "Decided", None).await;
    call(
        &u,
        "POST",
        &format!("/tag-suggestions/{decided}/reject"),
        Some(&u.admin),
        None,
    )
    .await;
    let (status, list) = call(&u, "GET", "/tag-suggestions", Some(&u.admin), None).await;
    assert_eq!(status, 200);
    let ids: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [first.as_str(), second.as_str()]);
    assert_eq!(list[0]["note"], "why");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_pending_list_needs_a_login_and_the_admin_role(pool: PgPool) {
    let u = users(pool).await;
    suggest(&u, &u.ann, "First", None).await;
    assert_eq!(call(&u, "GET", "/tag-suggestions", None, None).await.0, 401);
    assert_eq!(
        call(&u, "GET", "/tag-suggestions", Some(&u.ann), None)
            .await
            .0,
        403
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn accepting_creates_the_tag_without_applying_it(pool: PgPool) {
    let u = users(pool.clone()).await;
    let edition = shared_edition(&pool, "9780140328721", "Book").await;
    add_to_library(&u, &u.ann, edition, "owned").await;
    let id = suggest(&u, &u.ann, "found family", None).await;
    let (status, tag) = call(
        &u,
        "POST",
        &format!("/tag-suggestions/{id}/accept"),
        Some(&u.admin),
        Some(json!({ "name": "Found Family" })),
    )
    .await;
    assert_eq!(status, 201, "{tag}");
    assert_eq!(tag["name"], "Found Family");
    assert_eq!(tag["is_spoiler"], false);
    let (_, tags) = call(&u, "GET", "/tags", Some(&u.bob), None).await;
    assert_eq!(tags.as_array().unwrap().len(), 1);
    // No auto-apply.
    let (_, items) = call(&u, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(items[0]["tags"], json!([]));
    // The suggester sees the outcome; the pending list is empty.
    let (_, mine) = call(&u, "GET", "/me/tag-suggestions", Some(&u.ann), None).await;
    assert_eq!(mine[0]["status"], "accepted");
    let (_, pending) = call(&u, "GET", "/tag-suggestions", Some(&u.admin), None).await;
    assert_eq!(pending, json!([]));
    // Deciding twice is refused, and says why.
    let path = format!("/tag-suggestions/{id}/accept");
    let (status, problem) = call(&u, "POST", &path, Some(&u.admin), None).await;
    assert_eq!(status, 409);
    assert_eq!(problem["code"], "already_decided");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn accepting_without_a_body_keeps_the_suggested_name(pool: PgPool) {
    let u = users(pool).await;
    let id = suggest(&u, &u.ann, "Cozy", None).await;
    let (status, tag) = call(
        &u,
        "POST",
        &format!("/tag-suggestions/{id}/accept"),
        Some(&u.admin),
        None,
    )
    .await;
    assert_eq!(status, 201, "{tag}");
    assert_eq!(tag["name"], "Cozy");
    assert_eq!(tag["is_mood"], false);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_accepts_a_suggestion_as_a_mood(pool: PgPool) {
    let u = users(pool).await;
    let id = suggest(&u, &u.ann, "Cozy", None).await;
    let path = format!("/tag-suggestions/{id}/accept");
    let body = Some(json!({ "is_mood": true }));
    let (status, tag) = call(&u, "POST", &path, Some(&u.admin), body).await;
    assert_eq!(status, 201, "{tag}");
    assert_eq!(tag["is_mood"], true);
    assert_eq!(tag["is_spoiler"], false);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn accepting_a_name_that_exists_is_a_conflict_and_stays_pending(pool: PgPool) {
    let u = users(pool).await;
    create_tag(&u, "Cozy", false, false).await;
    let id = suggest(&u, &u.ann, "cozy", None).await;
    let path = format!("/tag-suggestions/{id}/accept");
    let (status, problem) = call(&u, "POST", &path, Some(&u.admin), None).await;
    assert_eq!(status, 409);
    assert_eq!(problem["code"], "conflict");
    let (_, pending) = call(&u, "GET", "/tag-suggestions", Some(&u.admin), None).await;
    assert_eq!(pending.as_array().unwrap().len(), 1);
    // Editing the name first resolves it.
    let (status, _) = call(
        &u,
        "POST",
        &path,
        Some(&u.admin),
        Some(json!({ "name": "Cosy" })),
    )
    .await;
    assert_eq!(status, 201);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn accepting_needs_a_login_and_the_admin_role(pool: PgPool) {
    let u = users(pool).await;
    let id = suggest(&u, &u.ann, "Cozy", None).await;
    let path = format!("/tag-suggestions/{id}/accept");
    let body = || Some(json!({ "is_mood": true }));
    assert_eq!(call(&u, "POST", &path, None, body()).await.0, 401);
    // Not even the suggester can accept their own.
    assert_eq!(call(&u, "POST", &path, Some(&u.ann), body()).await.0, 403);
    let (_, tags) = call(&u, "GET", "/tags", Some(&u.ann), None).await;
    assert_eq!(tags, json!([]));
    let missing = format!("/tag-suggestions/{}/accept", uuid::Uuid::now_v7());
    assert_eq!(
        call(&u, "POST", &missing, Some(&u.admin), None).await.0,
        404
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_rejects_a_suggestion(pool: PgPool) {
    let u = users(pool).await;
    let id = suggest(&u, &u.ann, "Nope", None).await;
    let path = format!("/tag-suggestions/{id}/reject");
    let (status, s) = call(&u, "POST", &path, Some(&u.admin), None).await;
    assert_eq!(status, 200, "{s}");
    assert_eq!(s["status"], "rejected");
    let (_, tags) = call(&u, "GET", "/tags", Some(&u.ann), None).await;
    assert_eq!(tags, json!([]));
    let (status, problem) = call(&u, "POST", &path, Some(&u.admin), None).await;
    assert_eq!(status, 409);
    assert_eq!(problem["code"], "already_decided");
    let missing = format!("/tag-suggestions/{}/reject", uuid::Uuid::now_v7());
    assert_eq!(
        call(&u, "POST", &missing, Some(&u.admin), None).await.0,
        404
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn rejecting_needs_a_login_and_the_admin_role(pool: PgPool) {
    let u = users(pool).await;
    let id = suggest(&u, &u.ann, "Nope", None).await;
    let path = format!("/tag-suggestions/{id}/reject");
    assert_eq!(call(&u, "POST", &path, None, None).await.0, 401);
    assert_eq!(call(&u, "POST", &path, Some(&u.bob), None).await.0, 403);
    let (_, mine) = call(&u, "GET", "/me/tag-suggestions", Some(&u.ann), None).await;
    assert_eq!(mine[0]["status"], "pending");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_longest_tag_suggestion_fits_the_database_and_no_longer_one(pool: PgPool) {
    let u = users(pool.clone()).await;
    suggest(&u, &u.ann, &"é".repeat(50), Some(&"é".repeat(1000))).await;
    let name = "UPDATE tag_suggestions SET name = $1";
    assert_eq!(
        refused_by(&pool, name, &"é".repeat(51)).await.as_deref(),
        Some("tag_suggestions_name_length")
    );
    let note = "UPDATE tag_suggestions SET note = $1";
    assert_eq!(
        refused_by(&pool, note, &"é".repeat(1001)).await.as_deref(),
        Some("tag_suggestions_note_length")
    );
}
