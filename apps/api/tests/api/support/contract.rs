//! Every response [`super::send`] returns is checked against the committed
//! contract: the operation must be in it, the status must be one it lists, and
//! the body must fit the schema listed for that status. A handler and its
//! `#[utoipa::path]` cannot drift apart without a test noticing.
//!
//! Google's redirect and callback are browser navigations outside the contract
//! (ADR 0011). Anything else outside it goes through [`super::send_unchecked`],
//! so that a mistyped path fails instead of passing unchecked.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
};

use serde_json::{Value, json};

static DOC: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../../openapi.json")).expect("openapi.json parses")
});

type Validators = HashMap<String, Arc<jsonschema::Validator>>;
static VALIDATORS: LazyLock<Mutex<Validators>> = LazyLock::new(Mutex::default);

const OUTSIDE_THE_CONTRACT: [&str; 2] = ["/auth/google/start", "/auth/google/callback"];

/// The contract's template for a concrete path, e.g. `/libraries/{id}`.
fn template_of(path: &str) -> Option<&'static str> {
    let path = path.split('?').next().unwrap_or(path);
    let paths = DOC["paths"].as_object()?;
    // A literal path wins over a template that would also match it.
    if let Some((exact, _)) = paths.get_key_value(path) {
        return Some(exact.as_str());
    }
    let segments: Vec<&str> = path.split('/').collect();
    paths.keys().map(String::as_str).find(|t| {
        let ts: Vec<&str> = t.split('/').collect();
        ts.len() == segments.len()
            && ts
                .iter()
                .zip(&segments)
                .all(|(t, s)| t == s || (t.starts_with('{') && t.ends_with('}') && !s.is_empty()))
    })
}

fn validator(key: String, schema: &Value) -> Arc<jsonschema::Validator> {
    let mut cache = VALIDATORS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    cache
        .entry(key)
        .or_insert_with(|| {
            // The schema's `#/components/...` refs resolve against this root.
            let mut root = json!({ "components": DOC["components"] });
            for (k, v) in schema.as_object().expect("a schema object") {
                root[k] = v.clone();
            }
            Arc::new(jsonschema::validator_for(&root).expect("the contract's schema compiles"))
        })
        .clone()
}

/// Panic unless `status` and `body` are what the contract says `method path`
/// may answer.
pub(crate) fn check(method: &str, path: &str, status: u16, body: &Value) {
    if OUTSIDE_THE_CONTRACT.contains(&path) {
        return;
    }
    let method = method.to_ascii_lowercase();
    let operation = template_of(path).and_then(|t| Some((t, DOC["paths"][t].get(&method)?)));
    let Some((template, op)) = operation else {
        panic!(
            "{} {path}, which the contract does not know",
            method.to_uppercase()
        );
    };
    let at = format!("{} {template} answered {status}", method.to_uppercase());
    let response = op["responses"]
        .get(status.to_string())
        .unwrap_or_else(|| panic!("{at}, which the contract does not list: {body}"));
    let Some(content) = response["content"].as_object() else {
        assert!(
            body.is_null(),
            "{at} with a body the contract does not describe: {body}"
        );
        return;
    };
    let schema = content
        .values()
        .next()
        .and_then(|c| c.get("schema"))
        .unwrap_or_else(|| panic!("{at}: the contract names no schema"));
    let validator = validator(at.clone(), schema);
    let errors: Vec<String> = validator
        .iter_errors(body)
        .map(|e| format!("{} at {}", e, e.instance_path()))
        .collect();
    assert!(errors.is_empty(), "{at} off contract: {errors:?}\n{body}");
}
