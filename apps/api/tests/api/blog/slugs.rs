//! Permalinks.

use super::*;

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_taken_generated_slug_gets_a_number(pool: PgPool) {
    let b = blog(pool).await;
    for expected in ["mon-titre", "mon-titre-2", "mon-titre-3"] {
        assert_eq!(b.draft("Mon titre").await["slug"], expected);
    }
    let long = "a".repeat(200);
    assert_eq!(b.draft(&long).await["slug"], "a".repeat(80));
    assert_eq!(
        b.draft(&long).await["slug"],
        format!("{}-2", "a".repeat(78))
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn two_creates_at_once_share_no_slug(pool: PgPool) {
    let b = blog(pool).await;
    let (one, two) = tokio::join!(b.draft("Ensemble"), b.draft("Ensemble"));
    let mut slugs = [one["slug"].as_str(), two["slug"].as_str()];
    slugs.sort_unstable();
    assert_eq!(slugs, [Some("ensemble"), Some("ensemble-2")]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_chooses_the_slug_of_a_draft(pool: PgPool) {
    let b = blog(pool).await;
    let post = b
        .create(json!({ "title": "T", "language": "fr", "slug": "mon-choix" }))
        .await;
    assert_eq!(post["slug"], "mon-choix");
    let body = json!({ "slug": "un-autre" });
    let (status, patched) = b
        .call("PATCH", &path_of(&post), Some(&b.other), Some(body))
        .await;
    assert_eq!(status, 200);
    assert_eq!(patched["slug"], "un-autre");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_typed_slug_that_is_taken_is_a_conflict(pool: PgPool) {
    let b = blog(pool).await;
    b.draft("Taken").await;
    let post = b.draft("Other").await;

    let new = json!({ "title": "T", "language": "fr", "slug": "taken" });
    let (status, problem) = b.call("POST", POSTS, Some(&b.u.admin), Some(new)).await;
    assert_eq!(status, 409, "{problem}");
    assert_eq!(problem["detail"], "another Post already has this slug");

    let body = json!({ "slug": "taken" });
    let (status, problem) = b
        .call("PATCH", &path_of(&post), Some(&b.u.admin), Some(body))
        .await;
    assert_eq!(status, 409, "{problem}");
    assert_eq!(problem["detail"], "another Post already has this slug");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_published_slug_is_frozen_even_after_unpublishing(pool: PgPool) {
    let b = blog(pool).await;
    set_display_name(&b.u, &b.u.admin, "Lio").await;
    let path = path_of(&b.draft("Mon titre").await);
    for step in ["publish", "unpublish"] {
        let (status, post) = b
            .call("POST", &format!("{path}/{step}"), Some(&b.u.admin), None)
            .await;
        assert_eq!(status, 200, "{post}");
        assert_eq!(post["slug_frozen"], true);

        let body = json!({ "slug": "autre" });
        let (status, problem) = b.call("PATCH", &path, Some(&b.u.admin), Some(body)).await;
        assert_eq!(status, 422, "{problem}");
        assert_eq!(problem["code"], "slug_frozen");

        // Sending the slug it has is no change.
        let body = json!({ "slug": "mon-titre" });
        let (status, _) = b.call("PATCH", &path, Some(&b.u.admin), Some(body)).await;
        assert_eq!(status, 200);
    }
}
