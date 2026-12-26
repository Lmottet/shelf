//! Meetings: Admins write them, every User reads them. The notification columns
//! are not on the wire, so their rules are read from the database.

mod answers;
mod pushes;
mod reads;
mod references;
mod timed;
mod writes;

pub(crate) use crate::support::create_meeting as create;
use crate::support::*;
use serde_json::{Value, json};

pub(crate) fn path(meeting: &Value) -> String {
    format!("/meetings/{}", meeting["id"].as_str().unwrap())
}

/// A Meeting starting at `starts_at`, with nothing optional.
pub(crate) async fn starting(u: &Users, starts_at: &str) -> Value {
    create(u, json!({ "starts_at": starts_at })).await
}
