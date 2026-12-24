//! Blog Posts, written by Admins.

mod cleanup;
mod images;
mod lifecycle;
mod posts;
mod public;
mod references;
mod removal;
mod slugs;

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{method, path_regex},
};

pub(crate) const POSTS: &str = "/admin/blog/posts";

/// The usual cast plus a second Admin.
pub(crate) struct Blog {
    pub u: Users,
    pub other: String,
}

pub(crate) async fn blog(pool: PgPool) -> Blog {
    let u = users(pool).await;
    let other = bearer_for(&u.app, "sub-other", "other@example.com", "admin").await;
    let blog = Blog { u, other };
    blog.storage_is_empty().await;
    blog
}

impl Blog {
    /// Storage lists no object, unless a test mounts a listing over it.
    pub(crate) async fn storage_is_empty(&self) {
        let none = r#"<?xml version="1.0" encoding="UTF-8"?><ListBucketResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/"><IsTruncated>false</IsTruncated></ListBucketResult>"#;
        Mock::given(method("GET"))
            .and(path_regex("^/r2/shelf-test/?$"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(none, "application/xml"))
            .with_priority(10)
            .mount(&self.u.app.mock)
            .await;
    }

    pub(crate) async fn call(
        &self,
        method: &str,
        path: &str,
        bearer: Option<&str>,
        body: Option<Value>,
    ) -> (u16, Value) {
        api(&self.u.app, method, path, bearer, body).await
    }

    /// A draft by the first Admin.
    pub(crate) async fn create(&self, body: Value) -> Value {
        let (status, post) = self
            .call("POST", POSTS, Some(&self.u.admin), Some(body))
            .await;
        assert_eq!(status, 201, "{post}");
        post
    }

    pub(crate) async fn draft(&self, title: &str) -> Value {
        self.create(json!({ "title": title, "language": "fr", "body": "Un texte." }))
            .await
    }

    pub(crate) async fn name(&self, token: &str, name: &str) {
        let body = json!({ "display_name": name });
        let (status, me) = self.call("PATCH", "/me", Some(token), Some(body)).await;
        assert_eq!(status, 200, "{me}");
    }
}

pub(crate) fn path_of(post: &Value) -> String {
    format!("{POSTS}/{}", post["id"].as_str().unwrap())
}
