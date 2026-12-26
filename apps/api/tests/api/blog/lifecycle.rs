//! Publishing, unpublishing, and what the dates say.

use super::*;

async fn step(b: &Blog, path: &str, step: &str, token: &str) -> (u16, Value) {
    b.call("POST", &format!("{path}/{step}"), Some(token), None)
        .await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn republishing_keeps_the_first_publish_date_and_the_slug(pool: PgPool) {
    let b = blog(pool).await;
    set_display_name(&b.u, &b.u.admin, "Lio").await;
    let draft = b.draft("Mon titre").await;
    let path = path_of(&draft);

    // The second Admin publishes: the byline stays the author's.
    let (status, published) = step(&b, &path, "publish", &b.other).await;
    assert_eq!(status, 200, "{published}");
    assert_eq!(published["status"], "published");
    assert_eq!(published["author_name"], "Lio");
    let first = published["published_at"].clone();
    assert!(first.is_string());

    // Publishing again answers the same Post.
    let (status, again) = step(&b, &path, "publish", &b.u.admin).await;
    assert_eq!(status, 200);
    assert_eq!(again, published);

    let (status, unpublished) = step(&b, &path, "unpublish", &b.other).await;
    assert_eq!(status, 200);
    assert_eq!(unpublished["status"], "draft");
    assert_eq!(unpublished["published_at"], first);
    assert_eq!(unpublished["slug"], "mon-titre");
    assert_eq!(unpublished["slug_frozen"], true);
    let (status, _) = step(&b, &path, "unpublish", &b.u.admin).await;
    assert_eq!(status, 200);

    let (status, republished) = step(&b, &path, "publish", &b.u.admin).await;
    assert_eq!(status, 200);
    assert_eq!(republished, published);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_update_date_shows_only_edits_after_the_first_publish(pool: PgPool) {
    let b = blog(pool).await;
    set_display_name(&b.u, &b.u.admin, "Lio").await;
    let path = path_of(&b.draft("T").await);
    b.u.app.clock.advance(time::Duration::hours(1));
    let body = json!({ "body": "Relu." });
    let (_, edited) = b.call("PATCH", &path, Some(&b.u.admin), Some(body)).await;
    assert_eq!(edited["updated_at"], json!(null));

    b.u.app.clock.advance(time::Duration::hours(1));
    let (_, published) = step(&b, &path, "publish", &b.u.admin).await;
    assert_eq!(published["updated_at"], json!(null));

    // Nothing changes: not an update.
    b.u.app.clock.advance(time::Duration::hours(1));
    for body in [json!({}), json!({ "body": "Relu.", "title": "T" })] {
        let (_, same) = b.call("PATCH", &path, Some(&b.u.admin), Some(body)).await;
        assert_eq!(same["updated_at"], json!(null));
    }

    let body = json!({ "body": "Corrigé." });
    let (_, corrected) = b.call("PATCH", &path, Some(&b.u.admin), Some(body)).await;
    let updated = corrected["updated_at"].clone();
    assert!(
        updated.as_str() > published["published_at"].as_str(),
        "{corrected}"
    );

    // Publishing and unpublishing do not move it.
    b.u.app.clock.advance(time::Duration::hours(1));
    let (_, unpublished) = step(&b, &path, "unpublish", &b.u.admin).await;
    assert_eq!(unpublished["updated_at"], updated);
    let (_, republished) = step(&b, &path, "publish", &b.u.admin).await;
    assert_eq!(republished["updated_at"], updated);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_blank_body_cannot_be_published(pool: PgPool) {
    let b = blog(pool).await;
    set_display_name(&b.u, &b.u.admin, "Lio").await;
    let post = b
        .create(json!({ "title": "T", "language": "fr", "body": " \n\t " }))
        .await;
    let path = path_of(&post);
    let (status, problem) = step(&b, &path, "publish", &b.u.admin).await;
    assert_eq!(status, 422, "{problem}");
    assert_eq!(problem["code"], "post_body_blank");
    let (_, got) = b.call("GET", &path, Some(&b.u.admin), None).await;
    assert_eq!(got["status"], "draft");
    assert_eq!(got["published_at"], json!(null));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_author_without_a_display_name_cannot_be_published(pool: PgPool) {
    let b = blog(pool).await;
    // The publisher has one; the author does not.
    set_display_name(&b.u, &b.other, "Sam").await;
    let path = path_of(&b.draft("T").await);
    let (status, problem) = step(&b, &path, "publish", &b.other).await;
    assert_eq!(status, 422, "{problem}");
    assert_eq!(problem["code"], "author_unnamed");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_published_post_cannot_be_left_without_a_body(pool: PgPool) {
    let b = blog(pool).await;
    set_display_name(&b.u, &b.u.admin, "Lio").await;
    let path = path_of(&b.draft("T").await);
    let (status, published) = step(&b, &path, "publish", &b.u.admin).await;
    assert_eq!(status, 200, "{published}");
    let blank = [json!(null), json!(""), json!(" \n\t ")];
    for body in &blank {
        let changes = json!({ "body": body, "title": "Autre" });
        let (status, problem) = b
            .call("PATCH", &path, Some(&b.u.admin), Some(changes))
            .await;
        assert_eq!(status, 422, "{body}: {problem}");
        assert_eq!(problem["code"], "post_body_blank");
        let (_, got) = b.call("GET", &path, Some(&b.u.admin), None).await;
        assert_eq!(got, published, "{body}");
    }

    // A draft again, it may be emptied.
    let (status, _) = step(&b, &path, "unpublish", &b.u.admin).await;
    assert_eq!(status, 200);
    for body in &blank {
        let changes = json!({ "body": body });
        let (status, got) = b
            .call("PATCH", &path, Some(&b.u.admin), Some(changes))
            .await;
        assert_eq!(status, 200, "{body}: {got}");
    }
}
