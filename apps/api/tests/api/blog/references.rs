//! The References of a Post: cards built from the live catalogue.

use super::*;
use uuid::Uuid;

fn references_of(post: &Value) -> String {
    format!("{}/references", path_of(post))
}

fn reference(kind: &str, id: &str) -> Value {
    json!({ "kind": kind, "id": id })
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
        let edition = shared_edition(&self.u.app.db, "9780306406157", "Autre").await;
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
        shared_edition(&self.u.app.db, "9780140328721", title)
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
