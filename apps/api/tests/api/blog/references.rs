//! The References of a Post: cards built from the live catalogue.

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
use uuid::Uuid;

fn references_of(post: &Value) -> String {
    format!("{}/references", path_of(post))
}

fn reference(kind: &str, id: &str) -> Value {
    json!({ "kind": kind, "id": id })
}

/// A new ISBN each time: the catalogue holds one Edition per ISBN.
fn an_isbn() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(9_780_000_000_000);
    NEXT.fetch_add(1, Ordering::Relaxed).to_string()
}

impl Blog {
    async fn refer(&self, post: &Value, references: &[Value]) -> (u16, Value) {
        let path = references_of(post);
        let body = Value::from(references.to_vec());
        self.call("PUT", &path, Some(&self.u.admin), Some(body))
            .await
    }

    /// The id of what Ann creates.
    async fn made(&self, path: &str, body: Value) -> String {
        let (status, made) = self.call("POST", path, Some(&self.u.ann), Some(body)).await;
        assert_eq!(status, 201, "{made}");
        made["id"].as_str().unwrap().to_string()
    }

    async fn series(&self, name: &str) -> String {
        self.made("/series", json!({ "name": name })).await
    }

    /// The id of an Author, made by listing them on an Edition that is then
    /// relisted without them, so that they can be deleted.
    async fn unlisted_author(&self, name: &str) -> String {
        let edition = shared_edition(&self.u.app.db, &an_isbn(), "Autre").await;
        let path = format!("/editions/{edition}");
        let body = json!({ "authors": [{ "name": name }] });
        let (status, patched) = self
            .call("PATCH", &path, Some(&self.u.admin), Some(body))
            .await;
        assert_eq!(status, 200, "{patched}");
        let id = patched["authors"][0]["id"].as_str().unwrap().to_string();
        let body = json!({ "authors": [] });
        let (status, _) = self
            .call("PATCH", &path, Some(&self.u.admin), Some(body))
            .await;
        assert_eq!(status, 200);
        id
    }

    async fn edition(&self, title: &str) -> String {
        shared_edition(&self.u.app.db, &an_isbn(), title)
            .await
            .to_string()
    }
}

/// What tells cards apart: the kind and the id.
fn cards(post: &Value) -> Vec<(String, String)> {
    post["references"]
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

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn references_are_kept_in_order_replaced_and_cleared(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    assert_eq!(post["references"], json!([]));
    let edition = b.edition("Germinal").await;
    let series = b.series("Les Rougon-Macquart").await;
    let author = b.unlisted_author("Zola").await;

    let listed = [
        reference("series", &series),
        reference("edition", &edition),
        reference("series", &series),
        reference("author", &author),
        reference("edition", &edition),
    ];
    let (status, set) = b.refer(&post, &listed).await;
    assert_eq!(status, 200, "{set}");
    let kept = expected(&[
        ("series", &series),
        ("edition", &edition),
        ("author", &author),
    ]);
    assert_eq!(cards(&set), kept);
    assert_eq!(
        set["references"][0],
        json!({ "kind": "series", "series": { "id": series, "name": "Les Rougon-Macquart" } })
    );
    assert_eq!(
        set["references"][2],
        json!({ "kind": "author", "author": { "id": author, "name": "Zola" } })
    );
    let (_, got) = b.call("GET", &path_of(&post), Some(&b.u.admin), None).await;
    assert_eq!(got, set);
    let (_, all) = b.call("GET", POSTS, Some(&b.u.admin), None).await;
    assert_eq!(all[0], set);

    let reordered = [reference("author", &author), reference("series", &series)];
    let (status, set) = b.refer(&post, &reordered).await;
    assert_eq!(status, 200, "{set}");
    assert_eq!(
        cards(&set),
        expected(&[("author", &author), ("series", &series)])
    );

    let (status, cleared) = b.refer(&post, &[]).await;
    assert_eq!(status, 200);
    assert_eq!(cleared["references"], json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_second_admin_sets_the_references_of_the_first_ones_post(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    let series = b.series("Les Rougon-Macquart").await;
    let body = json!([reference("series", &series)]);
    let path = references_of(&post);
    let (status, set) = b.call("PUT", &path, Some(&b.other), Some(body)).await;
    assert_eq!(status, 200, "{set}");
    assert_eq!(cards(&set), expected(&[("series", &series)]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_post_takes_thirty_references_and_no_more(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    let mut listed = Vec::new();
    for n in 0..31 {
        listed.push(reference("series", &b.series(&format!("S{n}")).await));
    }
    // A repeat does not count.
    let mut thirty = listed[..30].to_vec();
    thirty.push(listed[0].clone());
    let (status, set) = b.refer(&post, &thirty).await;
    assert_eq!(status, 200, "{set}");
    assert_eq!(set["references"].as_array().unwrap().len(), 30);

    let (status, problem) = b.refer(&post, &listed).await;
    assert_eq!((status, &problem["code"]), (422, &json!("validation")));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_manual_edition_is_refused_like_an_unknown_target(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    let kept = b.edition("Germinal").await;
    let (_, before) = b.refer(&post, &[reference("edition", &kept)]).await;
    let manual = json!({ "title": "Privé", "format": "ebook", "authors": [] });
    let manual = b.made("/editions", manual).await;
    let unknown = Uuid::now_v7().to_string();

    let mut refusals = Vec::new();
    for (kind, id) in [
        ("edition", &manual),
        ("edition", &unknown),
        ("series", &unknown),
        ("author", &unknown),
        // An id of one kind is none of another.
        ("series", &kept),
    ] {
        let (status, problem) = b
            .refer(&post, &[reference("edition", &kept), reference(kind, id)])
            .await;
        assert_eq!(status, 422, "{kind}: {problem}");
        assert_eq!(problem["code"], "reference_not_found");
        refusals.push(problem["detail"].clone());
    }
    refusals.dedup();
    assert_eq!(refusals.len(), 1, "{refusals:?}");

    for bad in [
        reference("tag", &kept),
        json!({ "kind": "edition" }),
        json!({ "kind": "edition", "id": kept, "extra": 1 }),
    ] {
        let (status, problem) = b.refer(&post, std::slice::from_ref(&bad)).await;
        assert_eq!(status, 422, "{bad}: {problem}");
    }
    let (_, after) = b.call("GET", &path_of(&post), Some(&b.u.admin), None).await;
    assert_eq!(after, before);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edition_card_carries_its_catalogue_data_and_nothing_from_a_library(pool: PgPool) {
    let b = blog(pool).await;
    b.name(&b.u.admin, "Lio").await;
    let edition = b.edition("Germinal").await;
    let series = b.series("Les Rougon-Macquart").await;
    let path = format!("/editions/{edition}");
    let body = json!({ "authors": [{ "name": "Zola" }], "publication_year": 1885 });
    let (status, _) = b.call("PATCH", &path, Some(&b.u.admin), Some(body)).await;
    assert_eq!(status, 200);
    let membership = format!("{path}/series/{series}");
    let body = json!({ "position": 13 });
    let (status, _) = b.call("PUT", &membership, Some(&b.u.ann), Some(body)).await;
    assert_eq!(status, 200);
    // The reader has it, with words of their own about it.
    let body = json!({ "edition_id": edition, "ownership": "owned" });
    let item = b.made("/me/library/items", body).await;
    let item = format!("/me/library/items/{item}");
    let body = json!({ "notes": "secret" });
    let (status, _) = b.call("PATCH", &item, Some(&b.u.ann), Some(body)).await;
    assert_eq!(status, 200);
    let (_, catalogued) = b.call("GET", &path, Some(&b.u.ann), None).await;

    let post = b.draft("T").await;
    let (status, set) = b.refer(&post, &[reference("edition", &edition)]).await;
    assert_eq!(status, 200, "{set}");
    let (status, _) = b
        .call(
            "POST",
            &format!("{}/publish", path_of(&post)),
            Some(&b.u.admin),
            None,
        )
        .await;
    assert_eq!(status, 200);

    let (status, public) = b.call("GET", "/blog/posts/t", Some(&b.u.ann), None).await;
    assert_eq!(status, 200, "{public}");
    assert_eq!(public["references"], set["references"]);
    let card = &public["references"][0]["edition"];
    assert_eq!(card["title"], "Germinal");
    assert_eq!(card["publication_year"], 1885);
    assert_eq!(card["authors"][0]["name"], "Zola");
    assert_eq!(card["series"][0]["name"], "Les Rougon-Macquart");
    // Exactly what the catalogue says of the Edition: no Library field.
    assert_eq!(*card, catalogued);
    assert!(card.get("in_my_library").is_none(), "{card}");
    assert!(!public.to_string().contains("secret"));

    // The list carries no cards.
    let (_, page) = b.call("GET", "/blog/posts", None, None).await;
    assert!(page["posts"][0].get("references").is_none(), "{page}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_deleted_series_or_author_takes_its_card_and_the_post_stays(pool: PgPool) {
    let b = blog(pool).await;
    b.name(&b.u.admin, "Lio").await;
    let edition = b.edition("Germinal").await;
    let series = b.series("S").await;
    let author = b.unlisted_author("Zola").await;
    let post = b.draft("T").await;
    let listed = [
        reference("series", &series),
        reference("author", &author),
        reference("edition", &edition),
    ];
    b.refer(&post, &listed).await;
    let publish = format!("{}/publish", path_of(&post));
    b.call("POST", &publish, Some(&b.u.admin), None).await;

    for path in [format!("/series/{series}"), format!("/authors/{author}")] {
        let (status, body) = b.call("DELETE", &path, Some(&b.u.admin), None).await;
        assert_eq!(status, 204, "{body}");
    }
    let (status, public) = b.call("GET", "/blog/posts/t", None, None).await;
    assert_eq!(status, 200, "{public}");
    assert_eq!(cards(&public), expected(&[("edition", &edition)]));

    // What is left can be set again after the gap.
    let other = b.series("Autre").await;
    let listed = [reference("edition", &edition), reference("series", &other)];
    let (status, set) = b.refer(&post, &listed).await;
    assert_eq!(status, 200, "{set}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn changed_references_update_a_published_post(pool: PgPool) {
    let b = blog(pool).await;
    b.name(&b.u.admin, "Lio").await;
    let series = b.series("S").await;
    let post = b.draft("T").await;
    let listed = [reference("series", &series)];
    b.refer(&post, &listed).await;
    let publish = format!("{}/publish", path_of(&post));
    b.call("POST", &publish, Some(&b.u.admin), None).await;

    // The same list again is not an edit.
    let (_, same) = b.refer(&post, &listed).await;
    assert_eq!(same["updated_at"], json!(null));

    let (_, changed) = b.refer(&post, &[]).await;
    assert!(changed["updated_at"].is_string(), "{changed}");
}

impl Blog {
    /// The ids of new Authors, listed in this order on an Edition of their own.
    async fn authors(&self, names: &[&str]) -> Vec<String> {
        let edition = shared_edition(&self.u.app.db, &an_isbn(), "Autre").await;
        let authors: Vec<Value> = names.iter().map(|name| json!({ "name": name })).collect();
        let path = format!("/editions/{edition}");
        let body = json!({ "authors": authors });
        let (status, patched) = self
            .call("PATCH", &path, Some(&self.u.admin), Some(body))
            .await;
        assert_eq!(status, 200, "{patched}");
        patched["authors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|author| author["id"].as_str().unwrap().to_string())
            .collect()
    }

    async fn merge(&self, kind: &str, from: &str, into: &str) {
        let path = format!("/{kind}/{from}/merge");
        let body = json!({ "into": into });
        let (status, survivor) = self
            .call("POST", &path, Some(&self.u.admin), Some(body))
            .await;
        assert_eq!(status, 200, "{survivor}");
    }

    async fn cards_of(&self, post: &Value) -> Vec<(String, String)> {
        let (status, got) = self
            .call("GET", &path_of(post), Some(&self.u.admin), None)
            .await;
        assert_eq!(status, 200, "{got}");
        cards(&got)
    }

    /// The stored places, which the API shows only as an order.
    async fn places(&self, post: &Value) -> Vec<i32> {
        let id: Uuid = post["id"].as_str().unwrap().parse().unwrap();
        sqlx::query_scalar(
            "SELECT position FROM blog_post_references WHERE post_id = $1 ORDER BY position",
        )
        .bind(id)
        .fetch_all(&self.u.app.db)
        .await
        .unwrap()
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_merge_moves_the_reference_to_the_survivor(pool: PgPool) {
    let b = blog(pool).await;
    let from = b.series("Rougon").await;
    let into = b.series("Les Rougon-Macquart").await;
    let authors = b.authors(&["E. Zola", "Zola"]).await;
    b.name(&b.u.admin, "Lio").await;
    let post = b.draft("T").await;
    let listed = [reference("series", &from), reference("author", &authors[0])];
    b.refer(&post, &listed).await;
    let publish = format!("{}/publish", path_of(&post));
    let (status, _) = b.call("POST", &publish, Some(&b.u.admin), None).await;
    assert_eq!(status, 200);

    b.merge("series", &from, &into).await;
    b.merge("authors", &authors[0], &authors[1]).await;

    let (_, after) = b.call("GET", &path_of(&post), Some(&b.u.admin), None).await;
    assert_eq!(
        cards(&after),
        expected(&[("series", &into), ("author", &authors[1])])
    );
    // What the catalogue does is not an edit of the Post.
    assert_eq!(after["updated_at"], json!(null));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_post_referencing_both_sides_keeps_the_earlier_place(pool: PgPool) {
    let b = blog(pool).await;
    for kind in ["series", "authors"] {
        let (card, ids) = if kind == "series" {
            let ids = vec![b.series("A").await, b.series("B").await];
            ("series", ids)
        } else {
            ("author", b.authors(&["A", "B"]).await)
        };
        let (from, into) = (&ids[0], &ids[1]);
        let one = b.edition("One").await;
        let two = b.edition("Two").await;
        let survivor_first = b.draft("T").await;
        let merged_first = b.draft("T").await;
        let listed = [
            reference("edition", &one),
            reference(card, into),
            reference(card, from),
            reference("edition", &two),
        ];
        b.refer(&survivor_first, &listed).await;
        let listed = [
            reference(card, from),
            reference("edition", &one),
            reference(card, into),
            reference("edition", &two),
        ];
        b.refer(&merged_first, &listed).await;

        b.merge(kind, from, into).await;

        assert_eq!(
            b.cards_of(&survivor_first).await,
            expected(&[("edition", &one), (card, into), ("edition", &two)]),
            "{kind}"
        );
        assert_eq!(
            b.cards_of(&merged_first).await,
            expected(&[(card, into), ("edition", &one), ("edition", &two)]),
            "{kind}"
        );
        for post in [&survivor_first, &merged_first] {
            assert_eq!(b.places(post).await, [1, 2, 3], "{kind}");
        }
    }
}

/// Merges and a save of the same Post at once: none fails or deadlocks.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn merges_and_a_save_of_the_same_post_all_succeed(pool: PgPool) {
    let b = blog(pool).await;
    let post = b.draft("T").await;
    let last = b.edition("Germinal").await;
    for round in 0..10 {
        let mut series = Vec::new();
        for n in 0..4 {
            series.push(b.series(&format!("S{round}-{n}")).await);
        }
        let names: Vec<String> = (0..2).map(|n| format!("A{round}-{n}")).collect();
        let authors = b.authors(&[&names[0], &names[1]]).await;
        let listed = [
            reference("series", &series[0]),
            reference("series", &series[1]),
            reference("series", &series[2]),
            reference("series", &series[3]),
            reference("author", &authors[0]),
            reference("author", &authors[1]),
            reference("edition", &last),
        ];
        let (status, set) = b.refer(&post, &listed).await;
        assert_eq!(status, 200, "{set}");
        // By turns a save naming what is being merged, and one dropping it.
        let resaved: Vec<Value> = if round % 2 == 0 {
            listed.iter().rev().cloned().collect()
        } else {
            vec![reference("edition", &last)]
        };

        let ((), (), (), (status, saved)) = tokio::join!(
            b.merge("series", &series[0], &series[1]),
            b.merge("series", &series[2], &series[3]),
            b.merge("authors", &authors[0], &authors[1]),
            b.refer(&post, &resaved),
        );
        // The save wins, or comes after a merge and names what is gone.
        assert!(status == 200 || status == 422, "{saved}");
        let cards = b.cards_of(&post).await;
        assert!(cards.contains(&expected(&[("edition", &last)])[0]));
        let dense: Vec<i32> = (1..).take(cards.len()).collect();
        assert_eq!(b.places(&post).await, dense, "round {round}");
    }
}

/// Delete a target of two Posts' References while a transaction stands in for a
/// merge of something else they reference: it holds both Posts, then writes
/// the target's Reference rows one after the other, the `first` Post's first.
/// Neither side may fail. A deletion that takes rows without holding their
/// Posts deadlocks in one of the two orders.
async fn delete_during_a_merge(b: &Blog, kind: &str, target: &str, first: usize) {
    let (path, column) = match kind {
        "series" => (format!("/series/{target}"), "series_id"),
        _ => (format!("/authors/{target}"), "author_id"),
    };
    let mut posts = Vec::new();
    for _ in 0..2 {
        let post = b.draft("T").await;
        let (status, set) = b.refer(&post, &[reference(kind, target)]).await;
        assert_eq!(status, 200, "{set}");
        posts.push(post["id"].as_str().unwrap().parse::<Uuid>().unwrap());
    }
    posts.sort();
    let db = &b.u.app.db;
    let target: Uuid = target.parse().unwrap();
    let row = format!(
        "SELECT position FROM blog_post_references
         WHERE post_id = $1 AND {column} = $2 FOR UPDATE"
    );
    let take = |post: Uuid| {
        sqlx::query(sqlx::AssertSqlSafe(row.clone()))
            .bind(post)
            .bind(target)
    };

    let mut merge = db.begin().await.unwrap();
    sqlx::query("SELECT id FROM blog_posts WHERE id = ANY($1) ORDER BY id FOR UPDATE")
        .bind(&posts)
        .execute(&mut *merge)
        .await
        .unwrap();
    take(posts[first]).execute(&mut *merge).await.unwrap();

    let delete = b.call("DELETE", &path, Some(&b.u.admin), None);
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
        take(posts[1 - first]).execute(&mut *merge).await?;
        merge.commit().await
    };
    let ((status, problem), merged) = tokio::join!(delete, carry_on);
    assert!(merged.is_ok(), "{kind}, order {first}: {merged:?}");
    assert_eq!(status, 204, "{kind}, order {first}: {problem}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_series_deletion_waits_its_turn_behind_a_merge(pool: PgPool) {
    let b = blog(pool).await;
    for first in [0, 1] {
        let series = b.series(&format!("S{first}")).await;
        delete_during_a_merge(&b, "series", &series, first).await;
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_author_deletion_waits_its_turn_behind_a_merge(pool: PgPool) {
    let b = blog(pool).await;
    for first in [0, 1] {
        let author = b.unlisted_author(&format!("A{first}")).await;
        delete_during_a_merge(&b, "author", &author, first).await;
    }
}
