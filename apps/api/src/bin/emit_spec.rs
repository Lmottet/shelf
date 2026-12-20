//! Prints the OpenAPI document to stdout. Needs no DB and no network.

fn main() {
    let json = shelf_api::openapi::spec()
        .to_pretty_json()
        .expect("serialize OpenAPI document");
    println!("{json}");
}
