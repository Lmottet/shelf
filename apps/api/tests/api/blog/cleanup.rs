//! Inline images in the body, the sweep on save and what deleting a Post takes
//! from storage. The mock server plays R2's S3 API.

use time::{Duration, format_description::well_known::Rfc3339};
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{method, path_regex, query_param},
};

use super::images::{code_of, url_of};
use super::*;
use crate::logs::capture;

/// Captured from R2: see the file.
const LISTING: &str = include_str!("list_objects_v2.xml");
/// Older than any grace period.
const OLD: &str = "2020-01-01T00:00:00.000Z";

fn key_of(post: &Value, name: &str) -> String {
    format!("blog/{}/{name}.png", post["id"].as_str().unwrap())
}

/// One page of two objects, `next` being the token of the page that follows.
fn page(post: &Value, objects: [(&str, &str); 2], next: Option<&str>) -> ResponseTemplate {
    let truncation = next.map_or_else(
        || "<IsTruncated>false</IsTruncated>".to_string(),
        |token| {
            format!(
                "<IsTruncated>true</IsTruncated><NextContinuationToken>{token}</NextContinuationToken>"
            )
        },
    );
    let mut xml = LISTING
        .replace(
            "{prefix}",
            &format!("blog%2F{}%2F", post["id"].as_str().unwrap()),
        )
        .replace("{truncation}", &truncation);
    for (i, (key, modified)) in objects.into_iter().enumerate() {
        xml = xml
            .replace(&format!("{{key{}}}", i + 1), &key.replace('/', "%2F"))
            .replace(&format!("{{modified{}}}", i + 1), modified);
    }
    ResponseTemplate::new(200).set_body_raw(xml, "application/xml")
}

impl Blog {
    /// Storage lists these two pages.
    async fn storage_lists(
        &self,
        post: &Value,
        first: [(&str, &str); 2],
        second: [(&str, &str); 2],
    ) {
        let prefix = format!("blog/{}/", post["id"].as_str().unwrap());
        Mock::given(method("GET"))
            .and(path_regex("^/r2/shelf-test/?$"))
            .and(query_param("prefix", prefix.as_str()))
            .and(query_param("continuation-token", "more"))
            .respond_with(page(post, second, None))
            .with_priority(1)
            .mount(&self.u.app.mock)
            .await;
        Mock::given(method("GET"))
            .and(path_regex("^/r2/shelf-test/?$"))
            .and(query_param("prefix", prefix.as_str()))
            .respond_with(page(post, first, Some("more")))
            .with_priority(2)
            .mount(&self.u.app.mock)
            .await;
    }

    /// The keys storage was asked to delete, sorted.
    async fn deleted(&self) -> Vec<String> {
        let requests = self.u.app.mock.received_requests().await.unwrap();
        let mut keys: Vec<String> = requests
            .iter()
            .filter(|r| r.method.as_str() == "DELETE")
            .map(|r| r.url.path().replace("/r2/shelf-test/", ""))
            .collect();
        keys.sort();
        keys
    }

    async fn patch(&self, post: &Value, body: Value) -> Value {
        let (status, got) = self
            .call("PATCH", &path_of(post), Some(&self.u.admin), Some(body))
            .await;
        assert_eq!(status, 200, "{got}");
        got
    }

    async fn image_ids(&self, post: &Value) -> Vec<String> {
        let view = self.admin_view(post).await;
        view["images"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["image_id"].as_str().unwrap().to_string())
            .collect()
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn inline_images_follow_the_image_domain(pool: PgPool) {
    let b = blog(pool.clone()).await;
    set_display_name(&b.u, &b.u.admin, "Lio").await;
    let post = b.draft("T").await;
    let elsewhere = b.draft("Autre").await;
    let theirs = url_of(&elsewhere, &b.confirmed(&elsewhere).await);
    let inline = url_of(&post, &b.confirmed(&post).await);
    let by_reference = url_of(&post, &b.confirmed(&post).await);
    let pending = url_of(&post, &b.signed(&post, 7).await);

    let typed = format!(
        "![une carte]({inline} \"Titre\")\n\n![deux][r]\n\n![]({theirs})\n\n![]({pending})\n\n\
         [r]: {by_reference}\n"
    );
    let saved = b.patch(&post, json!({ "body": typed })).await;
    assert_eq!(saved["body"], typed);
    assert_eq!(saved["list_excerpt"], "");
    let publish = format!("{}/publish", path_of(&post));
    b.call("POST", &publish, Some(&b.u.admin), None).await;

    let moved = TestApp::with_env(
        pool.clone(),
        &[("IMAGE_PUBLIC_BASE_URL", "https://cdn.example.test")],
    )
    .await;
    let expected = typed
        .replace(&inline, &inline.replace("img.", "cdn."))
        .replace(&by_reference, &by_reference.replace("img.", "cdn."));
    let (_, public) = api(&moved, "GET", "/blog/posts/t", None, None).await;
    assert_eq!(public["body"], expected);
    let (_, view) = api(&moved, "GET", &path_of(&post), Some(&b.u.admin), None).await;
    assert_eq!(view["body"], expected);

    // Sending back what was read is not an edit.
    let body = Some(json!({ "body": expected }));
    let (status, again) = api(&moved, "PATCH", &path_of(&post), Some(&b.u.admin), body).await;
    assert_eq!(status, 200, "{again}");
    assert_eq!(again["updated_at"], Value::Null);

    // Without storage there is no URL to give, and reading still works.
    let bare = TestApp::without_image_storage(pool).await;
    for (path, bearer) in [
        ("/blog/posts/t".to_string(), None),
        (path_of(&post), Some(b.u.admin.as_str())),
    ] {
        let (status, got) = api(&bare, "GET", &path, bearer, None).await;
        assert_eq!(status, 200, "{got}");
        assert!(got["body"].as_str().unwrap().contains(&theirs), "{got}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn saving_sweeps_abandoned_uploads_and_keeps_an_unused_image(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    let inline = b.confirmed(&post).await;
    let poster = b.confirmed(&post).await;
    let linked = b.confirmed(&post).await;
    let unused = b.confirmed(&post).await;
    let pending = b.signed(&post, 7).await;
    let body = format!(
        "![a]({}) [en grand]({})",
        url_of(&post, &inline),
        url_of(&post, &linked)
    );
    let changes = json!({ "body": body, "poster": { "image_id": poster, "alt": "x" } });
    b.u.app.mock.reset().await;
    b.patch(&post, changes).await;
    // All fresh: nothing goes.
    assert_eq!(b.deleted().await, [] as [String; 0]);

    b.u.app.clock.advance(Duration::hours(2));
    let fresh = b.signed(&post, 7).await;
    b.u.app.mock.reset().await;
    b.storage_answers("DELETE", ResponseTemplate::new(204))
        .await;
    let now = b.u.app.clock.now();
    let recent = (now - Duration::minutes(59)).format(&Rfc3339).unwrap();
    b.storage_lists(
        &post,
        [
            (&key_of(&post, "orphan"), OLD),
            (&key_of(&post, "young"), &recent),
        ],
        [
            (&key_of(&post, &inline), OLD),
            (&key_of(&post, "second-page"), OLD),
        ],
    )
    .await;

    b.patch(&post, json!({})).await;

    let mut gone = vec![
        key_of(&post, &pending),
        key_of(&post, "orphan"),
        key_of(&post, "second-page"),
    ];
    gone.sort();
    assert_eq!(b.deleted().await, gone);
    assert_eq!(
        b.image_ids(&post).await,
        [inline, poster, linked, unused, fresh]
    );
}

/// As if the Post had stopped using its images this many days sooner.
async fn age_unused(db: &PgPool, days: i32) {
    sqlx::query("UPDATE blog_images SET unused_since = unused_since - make_interval(days => $1)")
        .bind(days)
        .execute(db)
        .await
        .unwrap();
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_image_goes_thirty_days_after_the_post_stops_using_it(pool: PgPool) {
    let b = blog(pool.clone()).await;
    let post = b.draft("T").await;
    let image = b.confirmed(&post).await;
    let shown = json!({ "body": format!("![a]({})", url_of(&post, &image)) });
    b.u.app.mock.reset().await;
    b.storage_is_empty().await;
    b.storage_answers("DELETE", ResponseTemplate::new(204))
        .await;
    // Older than any grace period: its age is not what counts.
    b.u.app.clock.advance(Duration::hours(2));

    b.patch(&post, shown.clone()).await;
    b.patch(&post, json!({ "body": "Sans image." })).await;
    age_unused(&pool, 29).await;
    b.patch(&post, json!({})).await;
    assert_eq!(b.deleted().await, [] as [String; 0]);

    // Put back, its thirty days start over.
    b.patch(&post, shown).await;
    b.patch(&post, json!({ "body": "Sans image." })).await;
    age_unused(&pool, 29).await;
    b.patch(&post, json!({})).await;
    assert_eq!(b.deleted().await, [] as [String; 0]);

    age_unused(&pool, 2).await;
    b.patch(&post, json!({})).await;
    assert_eq!(b.deleted().await, [key_of(&post, &image)]);
    assert_eq!(b.image_ids(&post).await, [] as [String; 0]);
}

/// A listing is asked of the bucket itself, not of a key in it.
async fn list_answers(b: &Blog, answer: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path_regex("^/r2/shelf-test/?$"))
        .respond_with(answer)
        .mount(&b.u.app.mock)
        .await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_failing_sweep_does_not_fail_the_save(pool: PgPool) {
    let logs = capture();
    let b = blog(pool).await;
    let post = b.draft("T").await;
    // Never confirmed: the first edit after an hour removes it.
    b.signed(&post, 7).await;
    b.u.app.clock.advance(Duration::hours(2));
    for verb in ["DELETE", "GET"] {
        b.u.app.mock.reset().await;
        if verb == "GET" {
            list_answers(&b, ResponseTemplate::new(500)).await;
        } else {
            b.storage_is_empty().await;
            b.storage_answers(verb, ResponseTemplate::new(500)).await;
        }
        let saved = b.patch(&post, json!({ "title": verb })).await;
        assert_eq!(saved["title"], verb);
    }
    let logs = String::from_utf8(logs.lock().unwrap().clone()).unwrap();
    for cause in ["DELETE: 500", "LIST: 500"] {
        assert!(logs.contains(cause), "{cause} not in {logs}");
    }
    assert!(!logs.contains("X-Amz"), "a signed URL was logged");
}

/// Waits out the storage client's own timeout.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_sweep_that_times_out_says_so(pool: PgPool) {
    let logs = capture();
    let b = blog(pool).await;
    let post = b.draft("T").await;
    b.u.app.mock.reset().await;
    let slow = ResponseTemplate::new(200).set_delay(std::time::Duration::from_secs(6));
    list_answers(&b, slow).await;
    b.patch(&post, json!({ "title": "U" })).await;
    let logs = String::from_utf8(logs.lock().unwrap().clone()).unwrap();
    assert!(logs.contains("LIST: timed out"), "{logs}");
    assert!(!logs.contains("X-Amz"), "a signed URL was logged");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn deleting_a_post_takes_its_whole_prefix(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    let image = b.confirmed(&post).await;
    let keys = ["a", "b", "c"].map(|n| key_of(&post, n));
    b.u.app.mock.reset().await;
    b.storage_answers("DELETE", ResponseTemplate::new(204))
        .await;
    b.storage_lists(
        &post,
        [(&key_of(&post, &image), OLD), (&keys[0], OLD)],
        [(&keys[1], OLD), (&keys[2], OLD)],
    )
    .await;

    let (status, got) = b
        .call("DELETE", &path_of(&post), Some(&b.u.admin), None)
        .await;
    assert_eq!(status, 204, "{got}");

    let mut all = keys.to_vec();
    all.push(key_of(&post, &image));
    all.sort();
    assert_eq!(b.deleted().await, all);
    let (status, _) = b.call("GET", &path_of(&post), Some(&b.u.admin), None).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_post_whose_images_cannot_be_removed_is_kept(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    let image = b.confirmed(&post).await;
    set_display_name(&b.u, &b.u.admin, "Lio").await;
    let publish = format!("{}/publish", path_of(&post));
    b.call("POST", &publish, Some(&b.u.admin), None).await;
    let delete = async |path: &str| b.call("DELETE", path, Some(&b.u.admin), None).await;

    // The listing fails, then a removal does.
    b.u.app.mock.reset().await;
    b.storage_answers("GET", ResponseTemplate::new(500)).await;
    let answer = delete(&path_of(&post)).await;
    assert_eq!(code_of(&answer), (502, "image_storage_failed"));

    b.u.app.mock.reset().await;
    let key = key_of(&post, &image);
    b.storage_lists(
        &post,
        [(&key, OLD), (&key, OLD)],
        [(&key, OLD), (&key, OLD)],
    )
    .await;
    b.storage_answers("DELETE", ResponseTemplate::new(503))
        .await;
    let answer = delete(&path_of(&post)).await;
    assert_eq!(code_of(&answer), (502, "image_storage_failed"));

    assert_eq!(b.image_ids(&post).await, [image]);
    // Kept, but no longer where readers meet it.
    let (_, kept) = b.call("GET", &path_of(&post), Some(&b.u.admin), None).await;
    assert_eq!(kept["status"], "draft");
    // No such Post is not a matter for storage.
    let unknown = format!("{POSTS}/{}", uuid::Uuid::now_v7());
    assert_eq!(delete(&unknown).await.0, 404);
}
