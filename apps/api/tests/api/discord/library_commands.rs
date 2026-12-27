//! The Library commands: what a linked User is told about Libraries.

use serde_json::{Value, json};
use sqlx::PgPool;

use super::{
    TOKEN,
    commands::runs,
    links::{SOMEONE, answer, link},
};
use crate::support::{
    Users, add_to_library, create_reading, set_display_name, set_library_visibility,
    shared_edition, users_with_env,
};

/// Ann, linked to the Discord identity of the captured interaction.
async fn linked_ann(pool: PgPool) -> Users {
    let u = users_with_env(pool, &[TOKEN]).await;
    set_display_name(&u, &u.ann, "Ann").await;
    set_display_name(&u, &u.bob, "Bob").await;
    link(&u, SOMEONE, &u.ann).await;
    u
}

/// Libraries are private until #346: what makes Bob's readable.
async fn share_bobs_library(u: &Users) {
    set_library_visibility(u, &u.bob, "visible").await;
}

/// Add a new book to `bearer`'s Library; returns the item's id.
async fn has(u: &Users, bearer: &str, isbn13: &str, title: &str, ownership: &str) -> String {
    let edition = shared_edition(&u.pool, isbn13, title).await;
    add_to_library(u, bearer, edition, ownership).await
}

async fn reads(u: &Users, bearer: &str, isbn13: &str, title: &str) -> String {
    let item = has(u, bearer, isbn13, title, "owned").await;
    create_reading(u, bearer, &item, json!({})).await;
    item
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn reading_answers_the_channel_with_what_the_caller_is_reading(pool: PgPool) {
    let u = linked_ann(pool).await;
    reads(&u, &u.ann, "9780306406157", "Dune").await;
    has(&u, &u.ann, "9781861972712", "Emma", "owned").await;

    let (reply, private) = answer(&u, runs("reading", "en-US")).await;
    assert_eq!(reply, "Ann is reading:\nDune");
    assert!(!private);
}
