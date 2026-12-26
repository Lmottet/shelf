//! What anyone reads: published Posts only, without signing in.

use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

const PUBLIC: &str = "/blog/posts";

impl Blog {
    async fn publish(&self, post: &Value) -> Value {
        let path = format!("{}/publish", path_of(post));
        let (status, published) = self.call("POST", &path, Some(&self.u.admin), None).await;
        assert_eq!(status, 200, "{published}");
        published
    }

    /// Published by the first Admin, who must have a name.
    async fn published(&self, body: Value) -> Value {
        let post = self.create(body).await;
        self.publish(&post).await
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn anyone_reads_a_published_post(pool: PgPool) {
    let b = blog(pool).await;
    set_display_name(&b.u, &b.u.admin, "Lio").await;
    let post = b
        .published(json!({
            "title": "Élévation", "language": "fr", "body": "Un **grand** livre.", "rating": 4,
        }))
        .await;
    let summary = json!({
        "title": "Élévation",
        "slug": "elevation",
        "excerpt": "Un grand livre.",
        "language": "fr",
        "author_name": "Lio",
        "published_at": post["published_at"],
        "updated_at": null,
        "rating": 4,
        "poster": null,
    });

    let (status, page) = b.call("GET", PUBLIC, None, None).await;
    assert_eq!(status, 200, "{page}");
    assert_eq!(page, json!({ "posts": [summary], "next_cursor": null }));

    let (status, got) = b.call("GET", "/blog/posts/elevation", None, None).await;
    assert_eq!(status, 200, "{got}");
    let mut detail = summary;
    detail["body"] = json!("Un **grand** livre.");
    detail["references"] = json!([]);
    assert_eq!(got, detail);
}

const CACHED: &str = "public, max-age=300, stale-while-revalidate=86400";

impl Blog {
    /// Status, `Cache-Control` and body of an anonymous or signed-in `GET`.
    async fn read(&self, path: &str, bearer: Option<&str>) -> (u16, String, Value) {
        let res = api_raw(&self.u.app, "GET", path, bearer, None).await;
        let status = res.status().as_u16();
        let cache = res.headers()["cache-control"].to_str().unwrap().to_string();
        (status, cache, json_body(res).await)
    }

    /// The titles of one page of the list, and its cursor.
    async fn page(&self, query: &str) -> (Vec<String>, Option<String>) {
        let (status, _, page) = self.read(&format!("{PUBLIC}{query}"), None).await;
        assert_eq!(status, 200, "{page}");
        let titles = page["posts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["title"].as_str().unwrap().to_string())
            .collect();
        (titles, page["next_cursor"].as_str().map(str::to_string))
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_published_posts_show_and_only_their_answers_are_cached(pool: PgPool) {
    let b = blog(pool).await;
    set_display_name(&b.u, &b.u.admin, "Lio").await;
    b.draft("Brouillon").await;
    let gone = b
        .published(json!({ "title": "Retiré", "language": "fr", "body": "x" }))
        .await;
    let path = format!("{}/unpublish", path_of(&gone));
    let (status, _) = b.call("POST", &path, Some(&b.u.admin), None).await;
    assert_eq!(status, 200);
    b.published(json!({ "title": "Visible", "language": "fr", "body": "x" }))
        .await;

    // A signed-in member, an Admin included, gets what a reader gets.
    let anonymous = [
        b.read(PUBLIC, None).await,
        b.read("/blog/posts/visible", None).await,
    ];
    for bearer in [&b.u.ann, &b.u.admin] {
        assert_eq!(b.read(PUBLIC, Some(bearer)).await.2, anonymous[0].2);
        let detail = b.read("/blog/posts/visible", Some(bearer)).await;
        assert_eq!(detail.2, anonymous[1].2);
        let (status, _, _) = b.read("/blog/posts/brouillon", Some(bearer)).await;
        assert_eq!(status, 404);
    }
    for (status, cache, _) in &anonymous {
        assert_eq!((*status, cache.as_str()), (200, CACHED));
    }
    assert_eq!(b.page("").await, (vec!["Visible".to_string()], None));

    // %00 is a character the database cannot hold.
    for slug in ["brouillon", "retire", "inconnu", "Visible", "%00"] {
        let (status, cache, problem) = b.read(&format!("{PUBLIC}/{slug}"), None).await;
        assert_eq!(
            (status, cache.as_str()),
            (404, "no-store"),
            "{slug}: {problem}"
        );
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edit_after_publication_shows_as_the_update_date(pool: PgPool) {
    let b = blog(pool).await;
    set_display_name(&b.u, &b.u.admin, "Lio").await;
    let post = b
        .published(json!({ "title": "T", "language": "fr", "body": "x", "excerpt": "Résumé." }))
        .await;
    let body = json!({ "body": "y" });
    let (_, edited) = b
        .call("PATCH", &path_of(&post), Some(&b.other), Some(body))
        .await;

    let (_, _, got) = b.read("/blog/posts/t", None).await;
    assert_eq!(got["excerpt"], "Résumé.");
    assert_eq!(got["body"], "y");
    assert_eq!(got["updated_at"], edited["updated_at"]);
    assert!(got["updated_at"].is_string(), "{got}");
    assert_eq!(got["published_at"], post["published_at"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_list_is_paged_newest_first_and_filtered_by_language(pool: PgPool) {
    let b = blog(pool).await;
    set_display_name(&b.u, &b.u.admin, "Lio").await;
    for n in 1..=45 {
        let language = if n % 9 == 0 { "en" } else { "fr" };
        b.published(json!({ "title": format!("{n:02}"), "language": language, "body": "x" }))
            .await;
    }
    // 24 to 27 share their instant, across the end of the first page: the id,
    // made in the same order, breaks the tie.
    sqlx::query(
        "UPDATE blog_posts
         SET published_at = (SELECT published_at FROM blog_posts WHERE title = '24')
         WHERE title IN ('25', '26', '27')",
    )
    .execute(&b.u.app.db)
    .await
    .unwrap();
    let newest_first = |numbers: Vec<u32>| -> Vec<String> {
        numbers.iter().rev().map(|n| format!("{n:02}")).collect()
    };

    let (first, cursor) = b.page("").await;
    assert_eq!(first, newest_first((26..=45).collect()));
    let (second, cursor) = b.page(&format!("?cursor={}", cursor.unwrap())).await;
    assert_eq!(second, newest_first((6..=25).collect()));
    let (third, cursor) = b.page(&format!("?cursor={}", cursor.unwrap())).await;
    assert_eq!(third, newest_first((1..=5).collect()));
    assert_eq!(cursor, None);

    assert_eq!(
        b.page("?language=en").await,
        (newest_first(vec![9, 18, 27, 36, 45]), None)
    );
    // Forty French Posts: exactly two pages, and nothing after the second.
    let (_, cursor) = b.page("?language=fr").await;
    let next = format!("?language=fr&cursor={}", cursor.unwrap());
    let (rest, cursor) = b.page(&next).await;
    assert_eq!((rest.len(), cursor), (20, None));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn what_cannot_be_read_is_a_bad_request(pool: PgPool) {
    let b = blog(pool).await;
    let cursor = |text: &str| URL_SAFE_NO_PAD.encode(text);
    let id = uuid::Uuid::now_v7();
    for query in [
        "cursor=".to_string(),
        "cursor=%00".to_string(),
        "cursor=not%20base64".to_string(),
        format!("cursor={}", cursor("junk")),
        format!("cursor={}", cursor(&format!("soon {id}"))),
        format!("cursor={}", cursor("1 not-an-id")),
        // A year Postgres cannot hold.
        format!("cursor={}", cursor(&format!("-300000000000000000000 {id}"))),
        "language=de".to_string(),
    ] {
        let (status, cache, problem) = b.read(&format!("{PUBLIC}?{query}"), None).await;
        assert_eq!(
            (status, cache.as_str()),
            (400, "no-store"),
            "{query}: {problem}"
        );
        assert_eq!(problem["code"], "bad_request", "{query}");
    }
}
