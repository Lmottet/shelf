//! Book clubs, and the Circle they make (ADR 0019).

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// Ann and Bob in no club of each other's: out of the shared test club.
async fn strangers(pool: PgPool) -> Users {
    let u = users(pool).await;
    sqlx::query("DELETE FROM book_club_people")
        .execute(&u.pool)
        .await
        .unwrap();
    u
}

async fn ok(
    u: &Users,
    status: u16,
    method: &str,
    path: &str,
    bearer: &str,
    body: Option<Value>,
) -> Value {
    let (got, answer) = api(&u.app, method, path, Some(bearer), body).await;
    assert_eq!(got, status, "{method} {path}: {answer}");
    answer
}

async fn me(u: &Users, bearer: &str) -> String {
    let me = ok(u, 200, "GET", "/me", bearer, None).await;
    me["id"].as_str().unwrap().to_string()
}

/// A club the Admin creates, by id.
async fn club(u: &Users) -> String {
    let body = json!({ "name": "  Tuesday readers " });
    let made = ok(u, 201, "POST", "/book-clubs", &u.admin, Some(body)).await;
    assert_eq!(made["name"], "Tuesday readers");
    assert_eq!(made["organiser"], true);
    made["id"].as_str().unwrap().to_string()
}

async fn join(u: &Users, club: &str, bearer: &str) {
    let invite = json!({ "user_id": me(u, bearer).await });
    let path = format!("/book-clubs/{club}/invitations");
    ok(u, 200, "POST", &path, &u.admin, Some(invite)).await;
    let accept = format!("/me/club-invitations/{club}/accept");
    ok(u, 204, "POST", &accept, bearer, None).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_organiser_creates_a_club(pool: PgPool) {
    let u = strangers(pool).await;
    let body = json!({ "name": "Mine" });
    ok(&u, 403, "POST", "/book-clubs", &u.ann, Some(body.clone())).await;
    let ann = me(&u, &u.ann).await;
    ok(
        &u,
        204,
        "PUT",
        &format!("/users/{ann}/organiser"),
        &u.admin,
        None,
    )
    .await;
    ok(&u, 201, "POST", "/book-clubs", &u.ann, Some(body.clone())).await;
    ok(
        &u,
        204,
        "DELETE",
        &format!("/users/{ann}/organiser"),
        &u.admin,
        None,
    )
    .await;
    ok(&u, 403, "POST", "/book-clubs", &u.ann, Some(body)).await;
    // The club stays, without an Organiser.
    let all = ok(&u, 200, "GET", "/admin/book-clubs", &u.admin, None).await;
    assert_eq!(all[0]["organisers"], json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn joining_a_club_puts_two_users_in_each_others_circle(pool: PgPool) {
    let u = strangers(pool).await;
    let club = club(&u).await;
    let before = ok(&u, 200, "GET", "/libraries", &u.ann, None).await;
    assert_eq!(before.as_array().unwrap().len(), 1, "only their own");

    let invite = json!({ "user_id": me(&u, &u.ann).await });
    let path = format!("/book-clubs/{club}/invitations");
    ok(&u, 200, "POST", &path, &u.admin, Some(invite)).await;
    let asked = ok(&u, 200, "GET", "/me/club-invitations", &u.ann, None).await;
    assert_eq!(asked[0]["club_name"], "Tuesday readers");
    // Asked is not joined.
    let list = ok(&u, 200, "GET", "/libraries", &u.ann, None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    ok(
        &u,
        404,
        "POST",
        &format!("/me/club-invitations/{club}/accept"),
        &u.bob,
        None,
    )
    .await;

    ok(
        &u,
        204,
        "POST",
        &format!("/me/club-invitations/{club}/accept"),
        &u.ann,
        None,
    )
    .await;
    let list = ok(&u, 200, "GET", "/libraries", &u.ann, None).await;
    assert_eq!(list.as_array().unwrap().len(), 2);
    let bobs = ok(&u, 200, "GET", "/libraries", &u.bob, None).await;
    assert_eq!(bobs.as_array().unwrap().len(), 1);

    let ann = me(&u, &u.ann).await;
    ok(
        &u,
        204,
        "DELETE",
        &format!("/book-clubs/{club}/people/{ann}"),
        &u.ann,
        None,
    )
    .await;
    let list = ok(&u, 200, "GET", "/libraries", &u.ann, None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn every_route_into_a_library_is_closed_outside_the_circle(pool: PgPool) {
    let u = strangers(pool).await;
    let library = ok(&u, 200, "GET", "/me/library", &u.bob, None).await;
    let library = library["id"].as_str().unwrap();
    let none = "01900000-0000-7000-8000-000000000000";
    let paths = openapi_paths("GET", "/libraries/{id}");
    assert!(paths.len() >= 6, "{paths:?}");
    for path in paths {
        let path = path
            .replacen("{id}", library, 1)
            .replace("{item_id}", none)
            .replace("{reading_id}", none);
        ok(&u, 404, "GET", &path, &u.ann, None).await;
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn outsiders_and_ordinary_people_cannot_run_a_club(pool: PgPool) {
    let u = strangers(pool).await;
    let club = club(&u).await;
    let path = format!("/book-clubs/{club}");
    let bob = me(&u, &u.bob).await;
    let admin = me(&u, &u.admin).await;
    let invite = json!({ "user_id": bob });

    for (method, at, body) in [
        ("GET", path.clone(), None),
        ("GET", format!("{path}/invitable"), None),
        ("PATCH", path.clone(), Some(json!({ "name": "Taken" }))),
        ("DELETE", path.clone(), None),
        ("POST", format!("{path}/invitations"), Some(invite.clone())),
        ("DELETE", format!("{path}/people/{admin}"), None),
        ("PUT", format!("{path}/organisers/{admin}"), None),
        ("DELETE", format!("{path}/organisers/{admin}"), None),
    ] {
        ok(&u, 404, method, &at, &u.ann, body).await;
    }

    join(&u, &club, &u.ann).await;
    for (method, at, body) in [
        ("PATCH", path.clone(), Some(json!({ "name": "Taken" }))),
        ("DELETE", path.clone(), None),
        ("POST", format!("{path}/invitations"), Some(invite)),
        ("DELETE", format!("{path}/people/{admin}"), None),
        ("DELETE", format!("{path}/organisers/{admin}"), None),
    ] {
        ok(&u, 403, method, &at, &u.ann, body).await;
    }
    ok(
        &u,
        409,
        "DELETE",
        &format!("{path}/people/{admin}"),
        &u.admin,
        None,
    )
    .await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_outside_a_club_manages_it_without_getting_in(pool: PgPool) {
    let u = strangers(pool).await;
    let ann = me(&u, &u.ann).await;
    let bob = me(&u, &u.bob).await;
    ok(
        &u,
        204,
        "PUT",
        &format!("/users/{ann}/organiser"),
        &u.admin,
        None,
    )
    .await;
    let made = ok(
        &u,
        201,
        "POST",
        "/book-clubs",
        &u.ann,
        Some(json!({ "name": "Ann's" })),
    )
    .await;
    let path = format!("/book-clubs/{}", made["id"].as_str().unwrap());
    let meeting = json!({ "club_id": made["id"], "starts_at": "2031-03-05T18:00:00Z" });
    let meeting = ok(&u, 201, "POST", "/meetings", &u.ann, Some(meeting)).await;

    let seen = ok(&u, 200, "GET", &path, &u.admin, None).await;
    assert_eq!(
        (seen["joined"].clone(), seen["can_manage"].clone()),
        (json!(false), json!(true))
    );
    let invite = Some(json!({ "user_id": bob }));
    ok(
        &u,
        403,
        "POST",
        &format!("{path}/invitations"),
        &u.admin,
        invite,
    )
    .await;
    let at = format!("/meetings/{}", meeting["id"].as_str().unwrap());
    ok(&u, 404, "GET", &at, &u.admin, None).await;
    assert_eq!(
        ok(&u, 200, "GET", "/meetings", &u.admin, None).await,
        json!([])
    );
    assert_eq!(
        ok(&u, 200, "GET", "/libraries", &u.admin, None)
            .await
            .as_array()
            .unwrap()
            .len(),
        1
    );
    ok(&u, 204, "DELETE", &path, &u.admin, None).await;
}
