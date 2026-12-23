//! Blog Posts, written by Admins.

mod images;
mod lifecycle;
mod posts;
mod public;
mod references;
mod slugs;

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;

pub(crate) const POSTS: &str = "/admin/blog/posts";

/// The usual cast plus a second Admin.
pub(crate) struct Blog {
    pub u: Users,
    pub other: String,
}

pub(crate) async fn blog(pool: PgPool) -> Blog {
    let u = users(pool).await;
    let other = bearer_for(&u.app, "sub-other", "other@example.com", "admin").await;
    Blog { u, other }
}

impl Blog {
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
