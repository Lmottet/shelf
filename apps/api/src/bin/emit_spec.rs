//! Prints the OpenAPI document to stdout. Needs no DB and no network.

#[allow(
    clippy::print_stdout,
    reason = "printing the spec is this binary's job"
)]
fn main() {
    #[allow(clippy::expect_used, reason = "the spec is built from static types")]
    let json = shelf_api::openapi::spec()
        .to_pretty_json()
        .expect("serialize OpenAPI document");
    println!("{json}");
}
