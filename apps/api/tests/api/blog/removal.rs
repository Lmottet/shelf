//! Removing a User who wrote Blog Posts. The app cannot demote an Admin, so
//! this takes manual SQL.

use super::*;

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_with_blog_posts_is_removed_only_once_they_are_gone(pool: PgPool) {
    let blog = blog(pool).await;
    let (_, post) = blog
        .call(
            "POST",
            POSTS,
            Some(&blog.other),
            Some(json!({ "title": "Signé", "language": "fr", "body": "Un texte." })),
        )
        .await;
    let db = &blog.u.app.db;
    let (_, me) = blog.call("GET", "/me", Some(&blog.other), None).await;
    let id: uuid::Uuid = me["id"].as_str().unwrap().parse().unwrap();
    sqlx::query(
        "INSERT INTO invitations (id, email, status, invited_at, accepted_at, accepted_by)
         VALUES ($1, 'other@example.com', 'accepted', now(), now(), $2)",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(id)
    .execute(db)
    .await
    .unwrap();
    for sql in [
        "ALTER TABLE users DISABLE TRIGGER users_protect_admin_update",
        "UPDATE users SET role = 'member' WHERE google_sub = 'sub-other'",
        "ALTER TABLE users ENABLE TRIGGER users_protect_admin_update",
    ] {
        sqlx::query(sql).execute(db).await.unwrap();
    }
    let user = format!("/users/{id}");

    let (status, body) = blog.call("DELETE", &user, Some(&blog.u.admin), None).await;

    assert_eq!(status, 409, "{body}");
    assert_eq!(body["code"], "user_has_blog_posts");
    // Nothing was half done: their Session works and their Invitation stands.
    let (status, _) = blog.call("GET", "/me", Some(&blog.other), None).await;
    assert_eq!(status, 200);
    let invitation: String = sqlx::query_scalar("SELECT status FROM invitations")
        .fetch_one(db)
        .await
        .unwrap();
    assert_eq!(invitation, "accepted");

    let (status, _) = blog
        .call("DELETE", &path_of(&post), Some(&blog.u.admin), None)
        .await;
    assert_eq!(status, 204);
    let (status, body) = blog.call("DELETE", &user, Some(&blog.u.admin), None).await;
    assert_eq!(status, 204, "{body}");
}
