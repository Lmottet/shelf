//! The books a Meeting discusses: cards built from the live catalogue.

use super::{create, path, starting};
use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const START: &str = "2031-03-05T18:00:00Z";

fn reference(kind: &str, id: &str) -> Value {
    json!({ "kind": kind, "id": id })
}

/// The id of what `token` creates.
async fn made(u: &Users, token: &str, at: &str, body: Value) -> String {
    let (status, made) = api(&u.app, "POST", at, Some(token), Some(body)).await;
    assert_eq!(status, 201, "{made}");
    made["id"].as_str().unwrap().to_string()
}

async fn user_id(u: &Users, token: &str) -> String {
    let (_, me) = api(&u.app, "GET", "/me", Some(token), None).await;
    me["id"].as_str().unwrap().to_string()
}

async fn series(u: &Users, name: &str) -> String {
    made(u, &u.ann, "/series", json!({ "name": name })).await
}

async fn edition(u: &Users, isbn: &str, title: &str) -> String {
    shared_edition(&u.app.db, isbn, title).await.to_string()
}

/// What tells cards apart: the kind and the id.
fn cards(meeting: &Value) -> Vec<(String, String)> {
    meeting["references"]
        .as_array()
        .unwrap()
        .iter()
        .map(|card| {
            let kind = card["kind"].as_str().unwrap();
            let id = card[kind]["id"].as_str().unwrap();
            (kind.to_string(), id.to_string())
        })
        .collect()
}

fn expected(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(kind, id)| (kind.to_string(), id.to_string()))
        .collect()
}

async fn referring(u: &Users, references: &[Value]) -> Value {
    create(u, json!({ "starts_at": START, "references": references })).await
}

async fn patch(u: &Users, meeting: &Value, body: Value) -> (u16, Value) {
    api(&u.app, "PATCH", &path(meeting), Some(&u.admin), Some(body)).await
}

/// Read back as the Admin, whose answers carry the same as a write of theirs.
async fn read(u: &Users, meeting: &Value) -> Value {
    let (status, got) = api(&u.app, "GET", &path(meeting), Some(&u.admin), None).await;
    assert_eq!(status, 200, "{got}");
    got
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn references_are_kept_in_order_and_a_repeat_keeps_its_first_place(pool: PgPool) {
    let u = users(pool).await;
    let book = edition(&u, "9780000000001", "Germinal").await;
    let cycle = series(&u, "Les Rougon-Macquart").await;

    let meeting = referring(
        &u,
        &[
            reference("series", &cycle),
            reference("edition", &book),
            reference("series", &cycle),
        ],
    )
    .await;
    let kept = expected(&[("series", &cycle), ("edition", &book)]);
    assert_eq!(cards(&meeting), kept);
    assert_eq!(
        meeting["references"][0],
        json!({ "kind": "series", "series": { "id": cycle, "name": "Les Rougon-Macquart" } })
    );
    assert_eq!(read(&u, &meeting).await, meeting);

    let bare = starting(&u, "2031-04-05T18:00:00Z").await;
    assert_eq!(bare["references"], json!([]));
    let (status, list) = api(&u.app, "GET", "/meetings", Some(&u.ann), None).await;
    assert_eq!(status, 200);
    assert_eq!(cards(&list[0]), kept);
    assert_eq!(cards(&list[1]), expected(&[]));

    let (status, cancelled) = api(
        &u.app,
        "POST",
        &format!("{}/cancel", path(&meeting)),
        Some(&u.admin),
        None,
    )
    .await;
    assert_eq!(status, 200, "{cancelled}");
    assert_eq!(cards(&cancelled), kept);

    // Answering is answered with the books too.
    let meeting = referring(
        &u,
        &[reference("series", &cycle), reference("edition", &book)],
    )
    .await;
    let ann = user_id(&u, &u.ann).await;
    for (method, at, token, body) in [
        (
            "PUT",
            "answer".to_string(),
            &u.ann,
            Some(json!({ "going": true })),
        ),
        (
            "PUT",
            format!("answers/{ann}"),
            &u.admin,
            Some(json!({ "going": false })),
        ),
        ("DELETE", format!("answers/{ann}"), &u.admin, None),
    ] {
        let at = format!("{}/{at}", path(&meeting));
        let (status, got) = api(&u.app, method, &at, Some(token), body).await;
        assert_eq!(status, 200, "{method} {got}");
        assert_eq!(cards(&got), kept);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edition_card_is_the_catalogue_s_and_nothing_from_a_library(pool: PgPool) {
    let u = users(pool).await;
    let book = edition(&u, "9780000000001", "Germinal").await;
    let cycle = series(&u, "Les Rougon-Macquart").await;
    let at = format!("/editions/{book}");
    let body = json!({ "authors": [{ "name": "Zola" }] });
    let (status, _) = api(&u.app, "PATCH", &at, Some(&u.admin), Some(body)).await;
    assert_eq!(status, 200);
    let membership = format!("{at}/series/{cycle}");
    let body = json!({ "position": 13 });
    let (status, _) = api(&u.app, "PUT", &membership, Some(&u.ann), Some(body)).await;
    assert_eq!(status, 200);
    // Ann has it, with words of her own about it.
    let body = json!({ "edition_id": book, "ownership": "owned" });
    let item = made(&u, &u.ann, "/me/library/items", body).await;
    let item = format!("/me/library/items/{item}");
    let body = json!({ "notes": "secret" });
    let (status, _) = api(&u.app, "PATCH", &item, Some(&u.ann), Some(body)).await;
    assert_eq!(status, 200);
    let (_, catalogued) = api(&u.app, "GET", &at, Some(&u.ann), None).await;

    let meeting = referring(&u, &[reference("edition", &book)]).await;
    // Ann, who has the book, reads it.
    let (status, got) = api(&u.app, "GET", &path(&meeting), Some(&u.ann), None).await;
    assert_eq!(status, 200, "{got}");
    let card = &got["references"][0]["edition"];
    assert_eq!(card["authors"][0]["name"], "Zola");
    assert_eq!(card["series"][0]["name"], "Les Rougon-Macquart");
    // Exactly what the catalogue says of the Edition: no Library field.
    assert_eq!(*card, catalogued);
    assert!(card.get("in_my_library").is_none(), "{card}");
    assert!(!got.to_string().contains("secret"));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_update_replaces_keeps_or_clears_the_references(pool: PgPool) {
    let u = users(pool).await;
    let book = edition(&u, "9780000000001", "Germinal").await;
    let cycle = series(&u, "Les Rougon-Macquart").await;
    let meeting = referring(&u, &[reference("edition", &book)]).await;

    let (status, kept) = patch(&u, &meeting, json!({ "place": "Park" })).await;
    assert_eq!(status, 200, "{kept}");
    assert_eq!(cards(&kept), expected(&[("edition", &book)]));

    let listed = json!([reference("series", &cycle), reference("edition", &book)]);
    let (status, replaced) = patch(&u, &meeting, json!({ "references": listed })).await;
    assert_eq!(status, 200, "{replaced}");
    let both = expected(&[("series", &cycle), ("edition", &book)]);
    assert_eq!(cards(&replaced), both);
    assert_eq!(read(&u, &meeting).await, replaced);

    for cleared in [json!([]), Value::Null] {
        patch(&u, &meeting, json!({ "references": listed })).await;
        let (status, got) = patch(&u, &meeting, json!({ "references": cleared })).await;
        assert_eq!(status, 200, "{got}");
        assert_eq!(got["references"], json!([]));
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn changing_the_books_is_not_a_change_to_tell(pool: PgPool) {
    let u = users(pool).await;
    let cycle = series(&u, "Les Rougon-Macquart").await;
    let meeting = starting(&u, START).await;
    let body = json!({ "references": [reference("series", &cycle)] });
    let (status, _) = patch(&u, &meeting, body).await;
    assert_eq!(status, 200);
    let untold: bool = sqlx::query_scalar(
        "SELECT changed_at IS NULL AND schedule_set_at = created_at FROM meetings",
    )
    .fetch_one(&u.pool)
    .await
    .unwrap();
    assert!(untold);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_meeting_takes_ten_references_and_no_more(pool: PgPool) {
    let u = users(pool).await;
    let mut listed = Vec::new();
    for n in 0..11 {
        listed.push(reference("series", &series(&u, &format!("S{n}")).await));
    }
    // A repeat does not count.
    let mut ten = listed[..10].to_vec();
    ten.push(listed[0].clone());
    let meeting = referring(&u, &ten).await;
    assert_eq!(meeting["references"].as_array().unwrap().len(), 10);

    let body = json!({ "starts_at": START, "references": listed });
    let (status, problem) = api(&u.app, "POST", "/meetings", Some(&u.admin), Some(body)).await;
    assert_eq!((status, &problem["code"]), (422, &json!("validation")));
    let (status, problem) = patch(&u, &meeting, json!({ "references": listed })).await;
    assert_eq!((status, &problem["code"]), (422, &json!("validation")));
    assert_eq!(read(&u, &meeting).await, meeting);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_manual_edition_is_refused_like_an_unknown_target(pool: PgPool) {
    let u = users(pool).await;
    let kept = edition(&u, "9780000000001", "Germinal").await;
    let meeting = referring(&u, &[reference("edition", &kept)]).await;
    let manual = json!({ "title": "Privé", "format": "ebook", "authors": [] });
    let manual = made(&u, &u.ann, "/editions", manual).await;
    let unknown = Uuid::now_v7().to_string();

    let mut refusals = Vec::new();
    for (kind, id) in [
        ("edition", &manual),
        ("edition", &unknown),
        ("series", &unknown),
        // An id of one kind is none of the other.
        ("series", &kept),
    ] {
        let listed = [reference("edition", &kept), reference(kind, id)];
        let body = json!({ "starts_at": START, "references": listed });
        let (status, problem) = api(&u.app, "POST", "/meetings", Some(&u.admin), Some(body)).await;
        assert_eq!(status, 422, "{kind}: {problem}");
        assert_eq!(problem["code"], "reference_not_found");
        refusals.push(problem["detail"].clone());
        let body = json!({ "place": "Park", "references": listed });
        let (status, problem) = patch(&u, &meeting, body).await;
        assert_eq!(status, 422, "{kind}: {problem}");
        assert_eq!(problem["code"], "reference_not_found");
    }
    refusals.dedup();
    assert_eq!(refusals.len(), 1, "{refusals:?}");

    for bad in [
        reference("author", &kept),
        json!({ "kind": "edition" }),
        json!({ "kind": "edition", "id": kept, "extra": 1 }),
    ] {
        let (status, problem) = patch(&u, &meeting, json!({ "references": [bad] })).await;
        assert_eq!(status, 422, "{bad}: {problem}");
    }
    // Nothing was made or changed by any of it.
    let (_, list) = api(&u.app, "GET", "/meetings", Some(&u.ann), None).await;
    assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
    assert_eq!(read(&u, &meeting).await, meeting);

    // A Meeting that is not there, or no longer takes writes, is told first.
    let refused = json!({ "references": [reference("series", &unknown)] });
    let gone = json!({ "id": unknown });
    let (status, _) = patch(&u, &gone, refused.clone()).await;
    assert_eq!(status, 404);
    let cancel = format!("{}/cancel", path(&meeting));
    let (status, _) = api(&u.app, "POST", &cancel, Some(&u.admin), None).await;
    assert_eq!(status, 200);
    let (status, problem) = patch(&u, &meeting, refused).await;
    assert_eq!(
        (status, &problem["code"]),
        (409, &json!("meeting_cancelled"))
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_deleted_meeting_takes_its_references_with_it(pool: PgPool) {
    let u = users(pool).await;
    let cycle = series(&u, "Les Rougon-Macquart").await;
    let meeting = referring(&u, &[reference("series", &cycle)]).await;
    let (status, _) = api(&u.app, "DELETE", &path(&meeting), Some(&u.admin), None).await;
    assert_eq!(status, 204);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM meeting_references")
        .fetch_one(&u.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

async fn merge(u: &Users, from: &str, into: &str) {
    let path = format!("/series/{from}/merge");
    let body = json!({ "into": into });
    let (status, survivor) = api(&u.app, "POST", &path, Some(&u.admin), Some(body)).await;
    assert_eq!(status, 200, "{survivor}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_merge_moves_the_reference_to_the_survivor(pool: PgPool) {
    let u = users(pool).await;
    let from = series(&u, "Rougon").await;
    let into = series(&u, "Les Rougon-Macquart").await;
    let upcoming = referring(&u, &[reference("series", &from)]).await;
    let called_off = referring(&u, &[reference("series", &from)]).await;
    let cancel = format!("{}/cancel", path(&called_off));
    let (status, _) = api(&u.app, "POST", &cancel, Some(&u.admin), None).await;
    assert_eq!(status, 200);
    let before: Vec<_> = [read(&u, &upcoming).await, read(&u, &called_off).await].into();
    let columns = "SELECT array_agg((m.*)::text ORDER BY id) FROM meetings m";
    let rows: Vec<String> = sqlx::query_scalar(columns)
        .fetch_one(&u.pool)
        .await
        .unwrap();

    merge(&u, &from, &into).await;

    for mut meeting in before {
        meeting["references"][0]["series"] = json!({ "id": into, "name": "Les Rougon-Macquart" });
        assert_eq!(read(&u, &meeting).await, meeting);
    }
    // What the catalogue does is not a change of the Meeting.
    let after: Vec<String> = sqlx::query_scalar(columns)
        .fetch_one(&u.pool)
        .await
        .unwrap();
    assert_eq!(after, rows);
}

/// The stored places, which the API shows only as an order.
async fn places(u: &Users, meeting: &Value) -> Vec<i32> {
    let id: Uuid = meeting["id"].as_str().unwrap().parse().unwrap();
    sqlx::query_scalar(
        "SELECT position FROM meeting_references WHERE meeting_id = $1 ORDER BY position",
    )
    .bind(id)
    .fetch_all(&u.pool)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_meeting_referencing_both_series_keeps_the_earlier_place(pool: PgPool) {
    let u = users(pool).await;
    let from = series(&u, "A").await;
    let into = series(&u, "B").await;
    let one = edition(&u, "9780000000001", "One").await;
    let two = edition(&u, "9780000000002", "Two").await;
    let survivor_first = referring(
        &u,
        &[
            reference("edition", &one),
            reference("series", &into),
            reference("series", &from),
            reference("edition", &two),
        ],
    )
    .await;
    let merged_first = referring(
        &u,
        &[
            reference("series", &from),
            reference("edition", &one),
            reference("series", &into),
            reference("edition", &two),
        ],
    )
    .await;

    merge(&u, &from, &into).await;

    assert_eq!(
        cards(&read(&u, &survivor_first).await),
        expected(&[("edition", &one), ("series", &into), ("edition", &two)])
    );
    assert_eq!(
        cards(&read(&u, &merged_first).await),
        expected(&[("series", &into), ("edition", &one), ("edition", &two)])
    );
    for meeting in [&survivor_first, &merged_first] {
        assert_eq!(places(&u, meeting).await, [1, 2, 3]);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_deleted_series_takes_its_reference_and_the_meeting_stays(pool: PgPool) {
    let u = users(pool).await;
    let cycle = series(&u, "Les Rougon-Macquart").await;
    let book = edition(&u, "9780000000001", "Germinal").await;
    let listed = [reference("series", &cycle), reference("edition", &book)];
    let mut meeting = referring(&u, &listed).await;

    let path = format!("/series/{cycle}");
    let (status, _) = api(&u.app, "DELETE", &path, Some(&u.admin), None).await;
    assert_eq!(status, 204);

    meeting["references"].as_array_mut().unwrap().remove(0);
    assert_eq!(read(&u, &meeting).await, meeting);
}

/// Delete a Series two Meetings reference, while a transaction stands in for a
/// merge of something else they reference: it holds both Meetings, then writes
/// the Series' Reference rows one after the other, the `first` Meeting's first.
/// Neither side may fail. A deletion that takes rows without holding their
/// Meetings deadlocks in one of the two orders.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_series_deletion_waits_its_turn_behind_a_merge_of_meetings(pool: PgPool) {
    let u = users(pool).await;
    for first in [0, 1] {
        let cycle = series(&u, &format!("S{first}")).await;
        let mut meetings = Vec::new();
        for _ in 0..2 {
            let meeting = referring(&u, &[reference("series", &cycle)]).await;
            meetings.push(meeting["id"].as_str().unwrap().parse::<Uuid>().unwrap());
        }
        meetings.sort();
        let db = &u.app.db;
        let target: Uuid = cycle.parse().unwrap();
        let take = |meeting: Uuid| {
            sqlx::query(
                "SELECT position FROM meeting_references
                 WHERE meeting_id = $1 AND series_id = $2 FOR UPDATE",
            )
            .bind(meeting)
            .bind(target)
        };

        let mut merge = db.begin().await.unwrap();
        sqlx::query("SELECT id FROM meetings WHERE id = ANY($1) ORDER BY id FOR UPDATE")
            .bind(&meetings)
            .execute(&mut *merge)
            .await
            .unwrap();
        take(meetings[first]).execute(&mut *merge).await.unwrap();

        let path = format!("/series/{cycle}");
        let delete = api(&u.app, "DELETE", &path, Some(&u.admin), None);
        let carry_on = async {
            // Once the deletion waits for something the merge holds.
            let waiting = "SELECT count(*) FROM pg_stat_activity
                           WHERE datname = current_database() AND wait_event_type = 'Lock'";
            for tries in 0.. {
                let blocked: i64 = sqlx::query_scalar(waiting).fetch_one(db).await.unwrap();
                if blocked > 0 {
                    break;
                }
                assert!(tries < 500, "the deletion never waited");
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            take(meetings[1 - first]).execute(&mut *merge).await?;
            merge.commit().await
        };
        let ((status, problem), merged) = tokio::join!(delete, carry_on);
        assert!(merged.is_ok(), "order {first}: {merged:?}");
        assert_eq!(status, 204, "order {first}: {problem}");
    }
}

/// Merges and a save of the same Meeting at once: none fails or deadlocks.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn merges_and_a_save_of_the_same_meeting_all_succeed(pool: PgPool) {
    let u = users(pool).await;
    let last = edition(&u, "9780000000001", "Germinal").await;
    let meeting = starting(&u, START).await;
    for round in 0..10 {
        let mut merged = Vec::new();
        for n in 0..4 {
            merged.push(series(&u, &format!("S{round}-{n}")).await);
        }
        let mut listed: Vec<Value> = merged.iter().map(|id| reference("series", id)).collect();
        listed.push(reference("edition", &last));
        let (status, set) = patch(&u, &meeting, json!({ "references": listed })).await;
        assert_eq!(status, 200, "{set}");
        // By turns a save naming what is being merged, and one dropping it.
        let resaved: Vec<Value> = if round % 2 == 0 {
            listed.iter().rev().cloned().collect()
        } else {
            vec![reference("edition", &last)]
        };

        let ((), (), (status, saved)) = tokio::join!(
            merge(&u, &merged[0], &merged[1]),
            merge(&u, &merged[2], &merged[3]),
            patch(&u, &meeting, json!({ "references": resaved })),
        );
        // The save wins, or comes after a merge and names what is gone.
        assert!(status == 200 || status == 422, "{saved}");
        let kept = cards(&read(&u, &meeting).await);
        assert!(kept.contains(&expected(&[("edition", &last)])[0]));
        let dense: Vec<i32> = (1..).take(kept.len()).collect();
        assert_eq!(places(&u, &meeting).await, dense, "round {round}");
    }
}
