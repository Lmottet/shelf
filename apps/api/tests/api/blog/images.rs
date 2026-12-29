//! Image uploads and the Poster. The mock server plays R2's S3 API.

use std::collections::HashMap;

use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};
use url::Url;
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{method, path_regex},
};

use super::*;

const PUBLIC_BASE: &str = "https://img.example.test/";

impl Blog {
    pub(super) async fn sign(&self, post: &Value, content_type: &str, bytes: i64) -> (u16, Value) {
        let path = format!("{}/images", path_of(post));
        let body = json!({ "content_type": content_type, "bytes": bytes });
        self.call("POST", &path, Some(&self.u.admin), Some(body))
            .await
    }

    /// The id of a signed, not yet confirmed, PNG of `bytes` bytes.
    pub(super) async fn signed(&self, post: &Value, bytes: i64) -> String {
        let (status, upload) = self.sign(post, "image/png", bytes).await;
        assert_eq!(status, 201, "{upload}");
        upload["image_id"].as_str().unwrap().to_string()
    }

    pub(super) async fn confirm(&self, post: &Value, image: &str) -> (u16, Value) {
        let path = format!("{}/images/{image}/confirm", path_of(post));
        self.call("POST", &path, Some(&self.u.admin), None).await
    }

    /// Storage holds this object, until the next call.
    pub(super) async fn storage_holds(&self, content_type: &str, bytes: usize) {
        self.storage_holds_file(content_type, picture(content_type, bytes))
            .await;
    }

    pub(super) async fn storage_holds_file(&self, content_type: &str, file: Vec<u8>) {
        self.u.app.mock.reset().await;
        self.storage_is_empty().await;
        let object = ResponseTemplate::new(200).set_body_raw(file, content_type);
        self.storage_answers("HEAD", object.clone()).await;
        self.storage_answers("GET", object).await;
    }

    pub(super) async fn storage_answers(&self, verb: &str, answer: ResponseTemplate) {
        Mock::given(method(verb))
            .and(path_regex("^/r2/shelf-test/blog/"))
            .respond_with(answer)
            .mount(&self.u.app.mock)
            .await;
    }

    pub(super) async fn confirmed(&self, post: &Value) -> String {
        let image = self.signed(post, 32).await;
        self.storage_holds("image/png", 32).await;
        let (status, got) = self.confirm(post, &image).await;
        assert_eq!(status, 200, "{got}");
        image
    }

    async fn set_poster(&self, post: &Value, poster: Value) -> (u16, Value) {
        let body = json!({ "poster": poster });
        self.call("PATCH", &path_of(post), Some(&self.u.admin), Some(body))
            .await
    }

    pub(super) async fn admin_view(&self, post: &Value) -> Value {
        let (status, got) = self
            .call("GET", &path_of(post), Some(&self.u.admin), None)
            .await;
        assert_eq!(status, 200, "{got}");
        got
    }

    /// The verbs storage was asked, since the last reset.
    async fn storage_calls(&self) -> Vec<String> {
        let requests = self.u.app.mock.received_requests().await.unwrap();
        requests
            .iter()
            .filter(|r| r.url.path().starts_with("/r2/"))
            .map(|r| r.method.to_string())
            .collect()
    }
}

/// A file of `bytes` bytes that starts as a 4 by 3 image of this type does.
pub(super) fn picture(content_type: &str, bytes: usize) -> Vec<u8> {
    let header: &[u8] = match content_type {
        "image/jpeg" => b"\xFF\xD8\xFF\xC0\0\x0B\x08\0\x03\0\x04\x01\x01\x11\0",
        "image/webp" => b"RIFF\x16\0\0\0WEBPVP8X\x0A\0\0\0\0\0\0\0\x03\0\0\x02\0\0",
        _ => b"\x89PNG\r\n\x1a\n\0\0\0\x0DIHDR\0\0\0\x04\0\0\0\x03",
    };
    let mut file = header.to_vec();
    file.resize(bytes, 0);
    file
}

pub(super) fn url_of(post: &Value, image: &str) -> String {
    let post = post["id"].as_str().unwrap();
    format!("{PUBLIC_BASE}blog/{post}/{image}.png")
}

pub(super) fn code_of(answer: &(u16, Value)) -> (u16, &str) {
    (answer.0, answer.1["code"].as_str().unwrap_or_default())
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn signing_announces_one_upload_of_that_type_and_size(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    // Ahead of the system's time, by less than a Session lasts.
    let at = (OffsetDateTime::now_utc() + Duration::hours(2))
        .replace_nanosecond(0)
        .unwrap();
    b.u.app.clock.set(at);

    let (status, upload) = b.sign(&post, "image/jpeg", 5 * 1024 * 1024).await;
    assert_eq!(status, 201, "{upload}");
    assert_eq!(upload["headers"], json!({ "Content-Type": "image/jpeg" }));
    let signed_at = OffsetDateTime::parse(upload["expires_at"].as_str().unwrap(), &Rfc3339)
        .unwrap()
        - Duration::minutes(10);
    assert!((signed_at - at).abs() < Duration::minutes(1), "{upload}");
    let stamp = format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        signed_at.year(),
        u8::from(signed_at.month()),
        signed_at.day(),
        signed_at.hour(),
        signed_at.minute(),
        signed_at.second(),
    );

    let image = upload["image_id"].as_str().unwrap();
    let url = Url::parse(upload["upload_url"].as_str().unwrap()).unwrap();
    let key = format!("blog/{}/{image}.jpg", post["id"].as_str().unwrap());
    let endpoint = format!("{}/r2/shelf-test/{key}", b.u.app.mock.uri());
    assert_eq!(url.as_str().split('?').next().unwrap(), endpoint);
    let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(
        query["X-Amz-SignedHeaders"],
        "content-length;content-type;host"
    );
    assert_eq!(query["X-Amz-Date"], stamp);
    assert_eq!(query["X-Amz-Expires"], "600");
    assert_eq!(
        query["X-Amz-Credential"],
        format!("test-key-id/{}/auto/s3/aws4_request", &stamp[..8])
    );

    // Pending: listed, unconfirmed.
    let view = b.admin_view(&post).await;
    assert_eq!(
        view["images"],
        json!([{ "image_id": image, "url": format!("{PUBLIC_BASE}{key}"), "confirmed": false }])
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_images_of_a_type_and_size_taken_are_signed(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    let gif = b.sign(&post, "image/gif", 10).await;
    assert_eq!(code_of(&gif), (422, "image_type"));
    for bytes in [-1, 0, 5 * 1024 * 1024 + 1] {
        let answer = b.sign(&post, "image/webp", bytes).await;
        assert_eq!(code_of(&answer), (422, "image_size"), "{bytes}");
    }
    let nowhere = json!({ "id": uuid::Uuid::now_v7() });
    assert_eq!(b.sign(&nowhere, "image/png", 10).await.0, 404);
    assert_eq!(b.admin_view(&post).await["images"], json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn confirming_takes_the_announced_object(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    let image = b.signed(&post, 1234).await;
    b.storage_holds("image/png", 1234).await;

    let (status, got) = b.confirm(&post, &image).await;
    assert_eq!(status, 200, "{got}");
    assert_eq!(
        got,
        json!({ "image_id": image, "url": url_of(&post, &image) })
    );
    assert_eq!(b.admin_view(&post).await["images"][0]["confirmed"], true);

    // Again, whatever storage now says: nothing is asked and nothing removed.
    b.storage_holds("text/html", 1).await;
    assert_eq!(b.confirm(&post, &image).await, (200, got));
    assert_eq!(b.storage_calls().await, [] as [String; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn another_type_or_size_is_removed(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    for (content_type, bytes) in [("image/jpeg", 100), ("image/png", 101)] {
        let image = b.signed(&post, 100).await;
        b.storage_holds(content_type, bytes).await;
        b.storage_answers("DELETE", ResponseTemplate::new(204))
            .await;
        let answer = b.confirm(&post, &image).await;
        assert_eq!(code_of(&answer), (422, "image_mismatch"));
        assert_eq!(b.storage_calls().await, ["HEAD", "DELETE"]);
        assert_eq!(b.confirm(&post, &image).await.0, 404);
    }
    assert_eq!(b.admin_view(&post).await["images"], json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_file_that_is_not_an_image_of_its_type_is_removed(pool: PgPool) {
    let b = blog(pool.clone()).await;
    let post = b.draft("T").await;
    for file in [vec![0; 100], picture("image/jpeg", 100)] {
        let image = b.signed(&post, 100).await;
        // Announced as a PNG, as storage repeats it.
        b.storage_holds_file("image/png", file).await;
        b.storage_answers("DELETE", ResponseTemplate::new(204))
            .await;
        let answer = b.confirm(&post, &image).await;
        assert_eq!(code_of(&answer), (422, "image_mismatch"));
        assert_eq!(b.storage_calls().await, ["HEAD", "GET", "DELETE"]);
    }
    assert_eq!(b.admin_view(&post).await["images"], json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn confirming_records_the_size_in_pixels(pool: PgPool) {
    let b = blog(pool.clone()).await;
    let post = b.draft("T").await;
    for content_type in ["image/png", "image/jpeg", "image/webp"] {
        let (status, upload) = b.sign(&post, content_type, 100).await;
        assert_eq!(status, 201, "{upload}");
        let image = upload["image_id"].as_str().unwrap();
        b.storage_holds(content_type, 100).await;
        let (status, got) = b.confirm(&post, image).await;
        assert_eq!(status, 200, "{content_type}: {got}");
    }
    let sizes: Vec<(Option<i32>, Option<i32>)> =
        sqlx::query_as("SELECT width, height FROM blog_images")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(sizes, [(Some(4), Some(3)); 3]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_missing_object_or_a_failing_storage_keeps_the_upload(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    let image = b.signed(&post, 100).await;

    b.storage_answers("HEAD", ResponseTemplate::new(404)).await;
    let answer = b.confirm(&post, &image).await;
    assert_eq!(code_of(&answer), (422, "image_missing"));

    b.u.app.mock.reset().await;
    b.storage_answers("HEAD", ResponseTemplate::new(500)).await;
    let answer = b.confirm(&post, &image).await;
    assert_eq!(code_of(&answer), (502, "image_storage_failed"));
    assert_eq!(b.storage_calls().await, ["HEAD"]);

    // A mismatch that cannot be removed stays on record.
    b.storage_holds("image/jpeg", 100).await;
    b.storage_answers(
        "DELETE",
        ResponseTemplate::new(503).set_body_string("R2 SECRET"),
    )
    .await;
    let answer = b.confirm(&post, &image).await;
    assert_eq!(code_of(&answer), (502, "image_storage_failed"));
    assert!(!answer.1.to_string().contains("SECRET"), "{}", answer.1);

    b.storage_holds("image/png", 100).await;
    assert_eq!(b.confirm(&post, &image).await.0, 200);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_poster_is_set_shown_to_readers_and_cleared(pool: PgPool) {
    let b = blog(pool).await;
    set_display_name(&b.u, &b.u.admin, "Lio").await;
    let post = b.draft("T").await;
    let image = b.confirmed(&post).await;
    let publish = format!("{}/publish", path_of(&post));
    b.call("POST", &publish, Some(&b.u.admin), None).await;

    let choice = json!({ "image_id": image, "alt": "  Une couverture.  " });
    let (status, edited) = b.set_poster(&post, choice.clone()).await;
    assert_eq!(status, 200, "{edited}");
    let poster = json!({ "url": url_of(&post, &image), "alt": "Une couverture." });
    assert_eq!(edited["poster"], poster);
    assert_eq!(edited["poster_image_id"], json!(image));
    assert!(edited["updated_at"].is_string(), "{edited}");
    let (_, page) = b.call("GET", "/blog/posts", None, None).await;
    assert_eq!(page["posts"][0]["poster"], poster);
    let (_, detail) = b.call("GET", "/blog/posts/t", None, None).await;
    assert_eq!(detail["poster"], poster);

    // Another edit keeps it.
    let body = json!({ "title": "U" });
    let (_, kept) = b
        .call("PATCH", &path_of(&post), Some(&b.u.admin), Some(body))
        .await;
    assert_eq!(kept["poster"], poster);

    let (status, cleared) = b.set_poster(&post, Value::Null).await;
    assert_eq!(status, 200, "{cleared}");
    assert_eq!(cleared["poster"], Value::Null);
    assert_eq!(cleared["poster_image_id"], Value::Null);
    let (_, detail) = b.call("GET", "/blog/posts/t", None, None).await;
    assert_eq!(detail["poster"], Value::Null);

    // A Post with a Poster still goes, images and all.
    b.set_poster(&post, choice).await;
    let (status, _) = b
        .call("DELETE", &path_of(&post), Some(&b.u.admin), None)
        .await;
    assert_eq!(status, 204);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_poster_is_a_confirmed_image_of_the_post_with_an_alt(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    let elsewhere = b.draft("Autre").await;
    let theirs = b.confirmed(&elsewhere).await;
    let pending = b.signed(&post, 32).await;
    for image in [theirs, pending, uuid::Uuid::now_v7().to_string()] {
        let answer = b
            .set_poster(&post, json!({ "image_id": image, "alt": "x" }))
            .await;
        assert_eq!(code_of(&answer), (422, "poster_image"), "{image}");
    }
    // Another Post's image cannot be confirmed through this one.
    assert_eq!(
        b.confirm(&elsewhere, &b.signed(&post, 32).await).await.0,
        404
    );

    let image = b.confirmed(&post).await;
    for alt in ["  ".to_string(), "a".repeat(301)] {
        let answer = b
            .set_poster(&post, json!({ "image_id": image, "alt": alt }))
            .await;
        assert_eq!(code_of(&answer), (422, "validation"));
    }
    let answer = b.set_poster(&post, json!({ "image_id": image })).await;
    assert_eq!(answer.0, 422);
    assert_eq!(b.admin_view(&post).await["poster"], Value::Null);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_second_admin_uploads_to_the_first_ones_post(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    let sign = format!("{}/images", path_of(&post));
    let body = json!({ "content_type": "image/png", "bytes": 32 });
    let (status, upload) = b.call("POST", &sign, Some(&b.other), Some(body)).await;
    assert_eq!(status, 201, "{upload}");

    let image = upload["image_id"].as_str().unwrap();
    b.storage_holds("image/png", 32).await;
    let confirm = format!("{sign}/{image}/confirm");
    let (status, got) = b.call("POST", &confirm, Some(&b.other), None).await;
    assert_eq!(status, 200, "{got}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_admins_upload(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    let image = b.signed(&post, 32).await;
    let sign = format!("{}/images", path_of(&post));
    let confirm = format!("{sign}/{image}/confirm");
    let body = json!({ "content_type": "image/png", "bytes": 32 });
    for (path, body) in [(sign, Some(body)), (confirm, None)] {
        for (bearer, expected) in [(None, 401), (Some(b.u.ann.as_str()), 403)] {
            let (status, problem) = b.call("POST", &path, bearer, body.clone()).await;
            assert_eq!(status, expected, "{path}: {problem}");
        }
    }
    assert_eq!(b.storage_calls().await, [] as [String; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn without_storage_uploads_are_unavailable_and_posts_still_work(pool: PgPool) {
    let b = blog(pool.clone()).await;
    set_display_name(&b.u, &b.u.admin, "Lio").await;
    let post = b.draft("T").await;
    let image = b.confirmed(&post).await;
    b.set_poster(&post, json!({ "image_id": image, "alt": "x" }))
        .await;

    // The same rows, as a copy of production has them.
    // Sessions live in the database, so the same token works.
    let bare = TestApp::without_image_storage(pool).await;
    let call = async |verb: &str, path: &str, body: Option<Value>| {
        api(&bare, verb, path, Some(&b.u.admin), body).await
    };

    let sign = format!("{}/images", path_of(&post));
    let body = json!({ "content_type": "image/png", "bytes": 32 });
    let answer = call("POST", &sign, Some(body)).await;
    assert_eq!(code_of(&answer), (503, "image_storage_unavailable"));
    let answer = call("POST", &format!("{sign}/{image}/confirm"), None).await;
    assert_eq!(code_of(&answer), (503, "image_storage_unavailable"));

    let (status, view) = call("GET", &path_of(&post), None).await;
    assert_eq!(status, 200, "{view}");
    assert_eq!(view["poster"], Value::Null);
    assert_eq!(view["poster_image_id"], json!(image));
    assert_eq!(view["images"][0]["url"], Value::Null);

    let (status, published) = call("POST", &format!("{}/publish", path_of(&post)), None).await;
    assert_eq!(status, 200, "{published}");
    let (status, edited) = call("PATCH", &path_of(&post), Some(json!({ "title": "U" }))).await;
    assert_eq!(status, 200, "{edited}");
    let (status, detail) = call("GET", "/blog/posts/t", None).await;
    assert_eq!(status, 200, "{detail}");
    assert_eq!(detail["poster"], Value::Null);
    assert_eq!(call("GET", "/blog/posts", None).await.0, 200);
    let (status, _) = call("DELETE", &path_of(&post), None).await;
    assert_eq!(status, 204);
}
