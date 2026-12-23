//! The rules `@shelf/shared` copies from the API, held to the examples both
//! test suites run.

use std::sync::LazyLock;

use serde_json::{Value, json};
use shelf_api::isbn::Isbn13;
use sqlx::PgPool;

use crate::support::{api, users};

static EXAMPLES: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../packages/shared/src/rule-examples.json"
    ))
    .expect("rule-examples.json parses")
});

fn list(rule: &str, kind: &str) -> &'static [Value] {
    let examples = EXAMPLES[rule][kind].as_array().expect("a list of examples");
    assert!(!examples.is_empty(), "no {kind} {rule} examples");
    examples
}

#[test]
fn isbns_are_read_as_the_apps_read_them() {
    for example in list("isbn", "accepted") {
        let input = example["input"].as_str().unwrap();
        let parsed = Isbn13::parse(input).map(|i| i.to_string());
        assert_eq!(parsed.as_deref(), example["value"].as_str(), "{input:?}");
    }
    for input in list("isbn", "refused") {
        let input = input.as_str().unwrap();
        assert_eq!(Isbn13::parse(input), None, "{input:?}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn display_names_are_checked_as_the_apps_check_them(pool: PgPool) {
    let u = users(pool).await;
    let choose = async |name: &Value| {
        let body = json!({ "display_name": name });
        api(&u.app, "PATCH", "/me", Some(&u.ann), Some(body)).await
    };
    for example in list("displayName", "accepted") {
        let (status, me) = choose(&example["input"]).await;
        assert_eq!(status, 200, "{example}");
        assert_eq!(me["display_name"], example["value"], "{example}");
    }
    for example in list("displayName", "refused") {
        let (status, _) = choose(&example["input"]).await;
        assert_eq!(status, 422, "{example}");
    }
}
