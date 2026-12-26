//! Creating, reading, editing and deleting Posts.

use super::*;

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_creates_a_draft_and_reads_it_back(pool: PgPool) {
    let b = blog(pool).await;
    set_display_name(&b.u, &b.u.admin, "Lio").await;
    let post = b
        .create(json!({
            "title": "  Élévation  ",
            "language": "fr",
            "body": "Un **grand** livre.",
            "rating": 4,
        }))
        .await;
    for (field, expected) in [
        ("status", json!("draft")),
        ("slug", json!("elevation")),
        ("slug_frozen", json!(false)),
        ("title", json!("Élévation")),
        ("excerpt", json!(null)),
        ("list_excerpt", json!("Un grand livre.")),
        ("body", json!("Un **grand** livre.")),
        ("language", json!("fr")),
        ("rating", json!(4)),
        ("author_name", json!("Lio")),
        ("published_at", json!(null)),
        ("updated_at", json!(null)),
    ] {
        assert_eq!(post[field], expected, "{field}");
    }

    let (status, got) = b.call("GET", &path_of(&post), Some(&b.other), None).await;
    assert_eq!(status, 200);
    assert_eq!(got, post);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn every_post_is_listed_last_edited_first(pool: PgPool) {
    let b = blog(pool).await;
    let first = b.draft("One").await;
    b.draft("Two").await;
    let body = json!({ "title": "One, again" });
    let (status, _) = b
        .call("PATCH", &path_of(&first), Some(&b.other), Some(body))
        .await;
    assert_eq!(status, 200);

    let (status, list) = b.call("GET", POSTS, Some(&b.u.admin), None).await;
    assert_eq!(status, 200);
    let titles: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["title"])
        .collect();
    assert_eq!(titles, ["One, again", "Two"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_patch_changes_what_it_names_and_null_clears(pool: PgPool) {
    let b = blog(pool).await;
    let post = b
        .create(json!({
            "title": "T", "language": "fr", "body": "Le corps.",
            "excerpt": "  Le résumé. ", "rating": 5,
        }))
        .await;
    assert_eq!(post["excerpt"], "Le résumé.");
    assert_eq!(post["list_excerpt"], "Le résumé.");
    let path = path_of(&post);

    // The second Admin edits the first one's Post.
    let body = json!({ "title": "U", "language": "en" });
    let (status, patched) = b.call("PATCH", &path, Some(&b.other), Some(body)).await;
    assert_eq!(status, 200, "{patched}");
    assert_eq!(patched["title"], "U");
    assert_eq!(patched["language"], "en");
    // A new title leaves the slug.
    assert_eq!(patched["slug"], "t");
    assert_eq!(patched["excerpt"], "Le résumé.");
    assert_eq!(patched["rating"], 5);

    let body = json!({ "excerpt": null, "rating": null });
    let (_, cleared) = b.call("PATCH", &path, Some(&b.u.admin), Some(body)).await;
    assert_eq!(cleared["excerpt"], json!(null));
    assert_eq!(cleared["rating"], json!(null));
    assert_eq!(cleared["list_excerpt"], "Le corps.");

    let body = json!({ "body": null });
    let (_, emptied) = b.call("PATCH", &path, Some(&b.u.admin), Some(body)).await;
    assert_eq!(emptied["body"], "");
    assert_eq!(emptied["list_excerpt"], "");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn what_does_not_fit_is_refused(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    let path = path_of(&post);
    for (field, value) in [
        ("title", json!(" ")),
        ("title", json!("a".repeat(201))),
        ("title", json!(null)),
        ("language", json!("de")),
        ("language", json!(null)),
        ("slug", json!("Not A Slug")),
        ("slug", json!("a".repeat(81))),
        ("slug", json!(null)),
        ("excerpt", json!("a".repeat(301))),
        ("body", json!("a".repeat(100_001))),
        ("rating", json!(0)),
        ("rating", json!(6)),
    ] {
        let body = json!({ field: value });
        let (status, problem) = b.call("PATCH", &path, Some(&b.u.admin), Some(body)).await;
        assert_eq!(status, 422, "PATCH {field}: {problem}");

        let mut body = json!({ "title": "T", "language": "fr" });
        body[field] = value;
        // Creating takes null for an optional field as absent.
        if !body[field].is_null() || matches!(field, "title" | "language") {
            let (status, problem) = b.call("POST", POSTS, Some(&b.u.admin), Some(body)).await;
            assert_eq!(status, 422, "POST {field}: {problem}");
        }
    }
    let (_, unchanged) = b.call("GET", &path, Some(&b.u.admin), None).await;
    assert_eq!(unchanged, post);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_deleted_post_is_gone(pool: PgPool) {
    let b = blog(pool).await;
    let path = path_of(&b.draft("T").await);
    let (status, _) = b.call("DELETE", &path, Some(&b.other), None).await;
    assert_eq!(status, 204);
    let (status, _) = b.call("GET", &path, Some(&b.u.admin), None).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unknown_post_is_not_found(pool: PgPool) {
    let b = blog(pool).await;
    let path = format!("{POSTS}/{}", uuid::Uuid::now_v7());
    for (method, path, body) in [
        ("GET", path.clone(), None),
        ("PATCH", path.clone(), Some(json!({ "title": "x" }))),
        ("DELETE", path.clone(), None),
        ("POST", format!("{path}/publish"), None),
        ("POST", format!("{path}/unpublish"), None),
        ("PUT", format!("{path}/references"), Some(json!([]))),
    ] {
        let (status, _) = b.call(method, &path, Some(&b.u.admin), body).await;
        assert_eq!(status, 404, "{method} {path}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_admins_reach_the_blog_admin(pool: PgPool) {
    let b = blog(pool).await;
    let path = path_of(&b.draft("T").await);
    let new = json!({ "title": "x", "language": "fr" });
    for (method, path, body) in [
        ("GET", POSTS.to_string(), None),
        ("POST", POSTS.to_string(), Some(new)),
        ("GET", path.clone(), None),
        ("PATCH", path.clone(), Some(json!({ "title": "x" }))),
        ("DELETE", path.clone(), None),
        ("POST", format!("{path}/publish"), None),
        ("POST", format!("{path}/unpublish"), None),
        ("PUT", format!("{path}/references"), Some(json!([]))),
    ] {
        let (status, _) = b.call(method, &path, None, body.clone()).await;
        assert_eq!(status, 401, "{method} {path}");
        let (status, _) = b.call(method, &path, Some(&b.u.ann), body).await;
        assert_eq!(status, 403, "{method} {path}");
    }
}
