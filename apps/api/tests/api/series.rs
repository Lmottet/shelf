//! Series: memberships any User curates, carried by every Edition answer.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn series(u: &Users, token: &str, name: &str) -> String {
    let body = json!({ "name": name });
    let (status, s) = api(&u.app, "POST", "/series", Some(token), Some(body)).await;
    assert_eq!(status, 201, "{s}");
    s["id"].as_str().unwrap().to_string()
}

fn membership_path(edition: impl std::fmt::Display, series: &str) -> String {
    format!("/editions/{edition}/series/{series}")
}

/// Put the Edition in the Series, and answer the Edition.
async fn put(
    u: &Users,
    token: &str,
    edition: impl std::fmt::Display,
    series: &str,
    body: Value,
) -> Value {
    let path = membership_path(edition, series);
    let (status, ed) = api(&u.app, "PUT", &path, Some(token), Some(body)).await;
    assert_eq!(status, 200, "{ed}");
    ed
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_puts_a_shared_edition_in_a_series(pool: PgPool) {
    let u = users(pool.clone()).await;
    let edition = shared_edition(&pool, "9780140328721", "T").await;
    let saga = series(&u, &u.ann, "  La Passe-miroir ").await;

    let body = json!({ "position": 4.1, "label": " T4 – partie 1 " });
    let ed = put(&u, &u.ann, edition, &saga, body).await;
    let expected = json!([{
        "series_id": saga, "name": "La Passe-miroir", "position": 4.1, "label": "T4 – partie 1",
    }]);
    assert_eq!(ed["series"], expected);
    let path = format!("/editions/{edition}");
    let (_, got) = api(&u.app, "GET", &path, Some(&u.bob), None).await;
    assert_eq!(got["series"], expected);
}

async fn memberships_of(u: &Users, token: &str, edition: impl std::fmt::Display) -> Value {
    let path = format!("/editions/{edition}");
    let (status, ed) = api(&u.app, "GET", &path, Some(token), None).await;
    assert_eq!(status, 200, "{ed}");
    ed["series"].clone()
}

async fn manual_edition(u: &Users, token: &str) -> String {
    let body = json!({ "title": "Mine", "format": "ebook" });
    let (status, ed) = api(&u.app, "POST", "/editions", Some(token), Some(body)).await;
    assert_eq!(status, 201, "{ed}");
    assert_eq!(ed["series"], json!([]));
    ed["id"].as_str().unwrap().to_string()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn creating_a_series_is_never_blocked_by_its_name(pool: PgPool) {
    let u = users(pool).await;
    let first = series(&u, &u.ann, "Saga").await;
    let second = series(&u, &u.bob, "Saga").await;
    assert_ne!(first, second);

    let blank = json!({ "name": " \u{a0} " });
    let (status, _) = api(&u.app, "POST", "/series", Some(&u.ann), Some(blank)).await;
    assert_eq!(status, 422);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edition_is_in_several_series_and_editions_share_a_position(pool: PgPool) {
    let u = users(pool.clone()).await;
    let standard = shared_edition(&pool, "9780140328721", "Standard").await;
    let collector = shared_edition(&pool, "9782075081894", "Collector").await;
    let universe = series(&u, &u.ann, "Universe").await;
    let saga = series(&u, &u.ann, "Étoiles").await;

    put(&u, &u.ann, standard, &universe, json!({ "position": 2 })).await;
    put(&u, &u.ann, standard, &saga, json!({ "position": 2 })).await;
    let other = put(&u, &u.bob, collector, &saga, json!({ "position": 2 })).await;

    // By name, accents ignored: "Étoiles" before "Universe".
    assert_eq!(
        memberships_of(&u, &u.ann, standard).await,
        json!([
            { "series_id": saga, "name": "Étoiles", "position": 2.0, "label": null },
            { "series_id": universe, "name": "Universe", "position": 2.0, "label": null },
        ])
    );
    assert_eq!(other["series"][0]["position"], json!(2.0));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn positions_and_labels_are_kept_exactly_or_refused(pool: PgPool) {
    let u = users(pool.clone()).await;
    let edition = shared_edition(&pool, "9780140328721", "T").await;
    let saga = series(&u, &u.ann, "Saga").await;

    for position in [0.0, 0.5, 0.07, 1.15, 4.1, 9999.99] {
        let ed = put(&u, &u.ann, edition, &saga, json!({ "position": position })).await;
        assert_eq!(ed["series"][0]["position"], json!(position));
    }
    let label = "é".repeat(50);
    let ed = put(&u, &u.ann, edition, &saga, json!({ "label": label })).await;
    assert_eq!(ed["series"][0]["label"], json!(label));

    let path = membership_path(edition, &saga);
    for body in [
        json!({ "position": 1.001 }),
        json!({ "position": 9999.991 }),
        json!({ "position": -1 }),
        json!({ "position": -0.01 }),
        json!({ "position": 10000 }),
        json!({ "position": "1" }),
        json!({ "label": "" }),
        json!({ "label": "  " }),
        json!({ "label": "é".repeat(51) }),
        json!({ "tome": 1 }),
    ] {
        let (status, refused) = api(&u.app, "PUT", &path, Some(&u.ann), Some(body.clone())).await;
        assert_eq!(status, 422, "{body} {refused}");
    }
    let kept = memberships_of(&u, &u.ann, edition).await;
    assert_eq!(kept[0]["label"], json!(label));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_put_replaces_the_place_and_keeps_who_added_it(pool: PgPool) {
    let u = users(pool.clone()).await;
    let edition = shared_edition(&pool, "9780140328721", "T").await;
    let saga = series(&u, &u.ann, "Saga").await;
    let added_by = async || -> Option<String> {
        sqlx::query_scalar(
            "SELECT u.google_sub FROM edition_series m LEFT JOIN users u ON u.id = m.added_by",
        )
        .fetch_one(&pool)
        .await
        .unwrap()
    };

    let body = json!({ "position": 1, "label": "T1" });
    put(&u, &u.ann, edition, &saga, body).await;
    let ed = put(&u, &u.bob, edition, &saga, json!({ "label": "One" })).await;
    assert_eq!(ed["series"][0]["position"], Value::Null);
    assert_eq!(ed["series"][0]["label"], "One");
    let ed = put(&u, &u.bob, edition, &saga, json!({})).await;
    assert_eq!(ed["series"][0]["label"], Value::Null);
    assert_eq!(added_by().await.as_deref(), Some("sub-ann"));

    // Removing the User keeps the membership.
    sqlx::query("DELETE FROM users WHERE google_sub = 'sub-ann'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(added_by().await, None);
    let kept = memberships_of(&u, &u.bob, edition).await;
    assert_eq!(kept[0]["series_id"], json!(saga));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn any_user_takes_a_shared_edition_out_of_a_series(pool: PgPool) {
    let u = users(pool.clone()).await;
    let edition = shared_edition(&pool, "9780140328721", "T").await;
    let saga = series(&u, &u.ann, "Saga").await;
    put(&u, &u.ann, edition, &saga, json!({})).await;

    let path = membership_path(edition, &saga);
    let (status, _) = api(&u.app, "DELETE", &path, Some(&u.bob), None).await;
    assert_eq!(status, 204);
    assert_eq!(memberships_of(&u, &u.ann, edition).await, json!([]));
    let (status, _) = api(&u.app, "DELETE", &path, Some(&u.bob), None).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unknown_series_or_edition_is_not_found(pool: PgPool) {
    let u = users(pool.clone()).await;
    let edition = shared_edition(&pool, "9780140328721", "T").await;
    let saga = series(&u, &u.ann, "Saga").await;
    let unknown = Uuid::now_v7().to_string();
    for path in [
        membership_path(edition, &unknown),
        membership_path(&unknown, &saga),
    ] {
        let (status, _) = api(&u.app, "PUT", &path, Some(&u.ann), Some(json!({}))).await;
        assert_eq!(status, 404, "{path}");
        let (status, _) = api(&u.app, "DELETE", &path, Some(&u.ann), None).await;
        assert_eq!(status, 404, "{path}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_manual_editions_series_are_its_creators_to_set_and_show_where_it_shows(pool: PgPool) {
    let u = users(pool).await;
    let edition = manual_edition(&u, &u.ann).await;
    let saga = series(&u, &u.bob, "Saga").await;
    let ed = put(&u, &u.ann, &edition, &saga, json!({ "position": 3 })).await;
    let expected = &ed["series"];

    let path = membership_path(&edition, &saga);
    for other in [&u.bob, &u.admin] {
        let (status, _) = api(&u.app, "PUT", &path, Some(other), Some(json!({}))).await;
        assert_eq!(status, 404);
        let (status, _) = api(&u.app, "DELETE", &path, Some(other), None).await;
        assert_eq!(status, 404);
    }

    let item = json!({ "edition_id": edition, "ownership": "owned" });
    let items = "/me/library/items";
    let (status, item) = api(&u.app, "POST", items, Some(&u.ann), Some(item)).await;
    assert_eq!(status, 201, "{item}");
    assert_eq!(item["edition"]["series"], *expected);
    let (_, own) = api(&u.app, "GET", items, Some(&u.ann), None).await;
    assert_eq!(own[0]["edition"]["series"], *expected, "{own}");

    let (_, library) = api(&u.app, "GET", "/me/library", Some(&u.ann), None).await;
    let visible = json!({ "visibility": "visible" });
    api(&u.app, "PATCH", "/me/library", Some(&u.ann), Some(visible)).await;
    let view = format!("/libraries/{}", library["id"].as_str().unwrap());
    let (_, view) = api(&u.app, "GET", &view, Some(&u.bob), None).await;
    assert_eq!(view["items"][0]["edition"]["series"], *expected, "{view}");

    let (status, _) = api(&u.app, "DELETE", &path, Some(&u.ann), None).await;
    assert_eq!(status, 204);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn series_need_a_session(pool: PgPool) {
    let u = users(pool.clone()).await;
    let edition = shared_edition(&pool, "9780140328721", "T").await;
    let saga = series(&u, &u.ann, "Saga").await;
    let path = membership_path(edition, &saga);
    for (method, path, body) in [
        ("POST", "/series", Some(json!({ "name": "S" }))),
        ("PUT", path.as_str(), Some(json!({}))),
        ("DELETE", path.as_str(), None),
    ] {
        let (status, _) = api(&u.app, method, path, None, body).await;
        assert_eq!(status, 401, "{method} {path}");
    }
}

// ---- Admin care --------------------------------------------------------------

/// POST /series/{from}/merge.
async fn merge(u: &Users, token: Option<&str>, from: &str, into: &str) -> (u16, Value) {
    let path = format!("/series/{from}/merge");
    api(&u.app, "POST", &path, token, Some(json!({ "into": into }))).await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_merges_a_series_into_another(pool: PgPool) {
    let u = users(pool.clone()).await;
    let edition = shared_edition(&pool, "9780140328721", "Only in from").await;
    let both = shared_edition(&pool, "9782075081894", "In both").await;
    let bare = shared_edition(&pool, "9780000000019", "Bare in into").await;
    let mine = manual_edition(&u, &u.bob).await;
    let from = series(&u, &u.ann, "Passe Miroir").await;
    let into = series(&u, &u.ann, "La Passe-miroir").await;

    let place = json!({ "position": 4.1, "label": "T4 – partie 1" });
    put(&u, &u.ann, edition, &from, place).await;
    let dropped = json!({ "position": 9, "label": "dropped" });
    put(&u, &u.ann, both, &from, dropped.clone()).await;
    let won = json!({ "position": 2, "label": "kept" });
    put(&u, &u.ann, both, &into, won).await;
    put(&u, &u.ann, bare, &from, dropped).await;
    put(&u, &u.ann, bare, &into, json!({})).await;
    put(&u, &u.bob, &mine, &from, json!({ "position": 5 })).await;

    let (status, survivor) = merge(&u, Some(&u.admin), &from, &into).await;
    assert_eq!(status, 200, "{survivor}");
    let name = "La Passe-miroir";
    assert_eq!(survivor, json!({ "id": into, "name": name }));

    let member = |position: Value, label: Value| json!([{ "series_id": into, "name": name, "position": position, "label": label }]);
    let of = async |id: Uuid| memberships_of(&u, &u.ann, id).await;
    assert_eq!(
        of(edition).await,
        member(json!(4.1), json!("T4 – partie 1"))
    );
    assert_eq!(of(both).await, member(json!(2.0), json!("kept")));
    assert_eq!(of(bare).await, member(Value::Null, Value::Null));
    // Another User's manual Edition moves too.
    assert_eq!(
        memberships_of(&u, &u.bob, &mine).await,
        member(json!(5.0), Value::Null)
    );

    // Gone: nothing can join it any more.
    let path = membership_path(edition, &from);
    let (status, _) = api(&u.app, "PUT", &path, Some(&u.ann), Some(json!({}))).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_moved_membership_keeps_who_added_it(pool: PgPool) {
    let u = users(pool.clone()).await;
    let edition = shared_edition(&pool, "9780140328721", "T").await;
    let from = series(&u, &u.ann, "From").await;
    let into = series(&u, &u.ann, "Into").await;
    put(&u, &u.bob, edition, &from, json!({})).await;

    let (status, _) = merge(&u, Some(&u.admin), &from, &into).await;
    assert_eq!(status, 200);
    let added_by: String = sqlx::query_scalar(
        "SELECT u.google_sub FROM edition_series m JOIN users u ON u.id = m.added_by",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(added_by, "sub-bob");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_merge_keeps_the_open_library_key_only_when_the_survivor_has_none(pool: PgPool) {
    let u = users(pool.clone()).await;
    // Only lookup writes the key, and no response carries it.
    let keyed = async |name: &str, key: Option<&str>| -> String {
        let id = series(&u, &u.ann, name).await;
        sqlx::query("UPDATE series SET ol_series_key = $2 WHERE id = $1::uuid")
            .bind(&id)
            .bind(key)
            .execute(&pool)
            .await
            .unwrap();
        id
    };
    let key_of = async |id: &str| -> Option<String> {
        sqlx::query_scalar("SELECT ol_series_key FROM series WHERE id = $1::uuid")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    for (from_key, into_key, kept) in [
        (Some("OL1L"), None, Some("OL1L")),
        (Some("OL2L"), Some("OL3L"), Some("OL3L")),
        (None, Some("OL4L"), Some("OL4L")),
        (None, None, None),
    ] {
        let from = keyed("From", from_key).await;
        let into = keyed("Into", into_key).await;
        let (status, body) = merge(&u, Some(&u.admin), &from, &into).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(key_of(&into).await.as_deref(), kept);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_refused_merge_changes_nothing(pool: PgPool) {
    let u = users(pool.clone()).await;
    let edition = shared_edition(&pool, "9780140328721", "T").await;
    let from = series(&u, &u.ann, "From").await;
    let into = series(&u, &u.ann, "Into").await;
    put(&u, &u.ann, edition, &from, json!({})).await;
    let before = memberships_of(&u, &u.ann, edition).await;
    let unknown = Uuid::now_v7().to_string();

    let admin = Some(u.admin.as_str());
    for (token, from, into, expected) in [
        (None, &from, &into, 401),
        (Some(u.ann.as_str()), &from, &into, 403),
        (admin, &from, &from, 422),
        (admin, &from, &unknown, 404),
        (admin, &unknown, &into, 404),
    ] {
        let (status, body) = merge(&u, token, from, into).await;
        assert_eq!(status, expected, "{body}");
    }
    assert_eq!(memberships_of(&u, &u.ann, edition).await, before);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_deletes_a_series_and_its_editions_stay(pool: PgPool) {
    let u = users(pool.clone()).await;
    let edition = shared_edition(&pool, "9780140328721", "T").await;
    let mine = manual_edition(&u, &u.bob).await;
    let junk = series(&u, &u.ann, "Junk").await;
    let saga = series(&u, &u.ann, "Saga").await;
    put(&u, &u.ann, edition, &junk, json!({ "position": 1 })).await;
    put(&u, &u.ann, edition, &saga, json!({})).await;
    put(&u, &u.bob, &mine, &junk, json!({})).await;

    let path = format!("/series/{junk}");
    let (status, _) = api(&u.app, "DELETE", &path, Some(&u.admin), None).await;
    assert_eq!(status, 204);
    assert_eq!(
        memberships_of(&u, &u.ann, edition).await,
        json!([{ "series_id": saga, "name": "Saga", "position": null, "label": null }])
    );
    assert_eq!(memberships_of(&u, &u.bob, &mine).await, json!([]));
    let (status, _) = api(&u.app, "DELETE", &path, Some(&u.admin), None).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_admin_deletes_a_series(pool: PgPool) {
    let u = users(pool.clone()).await;
    let edition = shared_edition(&pool, "9780140328721", "T").await;
    let saga = series(&u, &u.ann, "Saga").await;
    put(&u, &u.ann, edition, &saga, json!({})).await;

    let path = format!("/series/{saga}");
    for (token, expected) in [(None, 401), (Some(u.ann.as_str()), 403)] {
        let (status, body) = api(&u.app, "DELETE", &path, token, None).await;
        assert_eq!(status, expected, "{body}");
    }
    let kept = memberships_of(&u, &u.ann, edition).await;
    assert_eq!(kept[0]["series_id"], json!(saga));
}
