//! The OpenAPI spec must build with no DB or network and meet the wire rules.

use serde_json::Value;

fn spec() -> Value {
    serde_json::to_value(shelf_api::openapi::spec()).unwrap()
}

#[test]
fn spec_builds_without_db_state_and_documents_healthz() {
    let spec = spec();
    assert_eq!(spec["openapi"].as_str().map(|v| &v[..1]), Some("3"));
    assert!(spec["paths"]["/healthz"]["get"].is_object());
}

#[test]
fn every_operation_has_a_description_and_an_explicit_problem_ref() {
    let spec = spec();
    let paths = spec["paths"].as_object().unwrap();
    assert!(!paths.is_empty());
    for (path, item) in paths {
        for (method, op) in item.as_object().unwrap() {
            let at = format!("{method} {path}");
            assert!(
                op["description"]
                    .as_str()
                    .is_some_and(|d| !d.trim().is_empty()),
                "{at}: missing description"
            );
            let responses = op["responses"].as_object().unwrap();
            for (code, res) in responses {
                assert!(
                    res["description"].as_str().is_some_and(|d| !d.is_empty()),
                    "{at} {code}: missing response description"
                );
            }
            let has_problem = responses.iter().any(|(code, res)| {
                code.starts_with(['4', '5'])
                    && res["content"]["application/problem+json"]["schema"]["$ref"]
                        == "#/components/schemas/Problem"
            });
            assert!(has_problem, "{at}: no explicit Problem $ref error response");
        }
    }
}

// ---- The harness holds every response to the contract ------------------------

#[test]
#[should_panic(expected = "off contract")]
fn a_body_off_the_contract_fails_the_test() {
    crate::support::contract::check("GET", "/me", 200, &serde_json::json!({ "nope": 1 }));
}

#[test]
#[should_panic(expected = "does not list")]
fn a_status_the_contract_does_not_list_fails_the_test() {
    crate::support::contract::check("GET", "/me", 418, &serde_json::Value::Null);
}

#[test]
fn a_body_on_contract_passes() {
    let problem = serde_json::json!({
        "type": "urn:shelf:problem:unauthenticated",
        "title": "Unauthorized",
        "status": 401,
        "detail": "Sign in first.",
        "code": "unauthenticated",
        "request_id": "abc",
    });
    crate::support::contract::check("GET", "/me", 401, &problem);
}

#[tokio::test]
#[should_panic(expected = "off contract")]
async fn every_request_the_harness_sends_is_held_to_the_contract() {
    let wrong = axum::Router::new().route("/me", axum::routing::get(|| async { "{\"nope\":1}" }));
    crate::support::get(wrong, "/me").await;
}

#[tokio::test]
#[should_panic(expected = "which the contract does not know")]
async fn a_path_the_contract_does_not_know_fails_the_test() {
    crate::support::get(axum::Router::new(), "/me/libary").await;
}
