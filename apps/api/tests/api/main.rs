//! Every integration test, in one binary: the harness compiles and links once,
//! and a helper nobody uses shows up as a warning.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test fails by panicking, helpers included"
)]

mod support;

mod audible;
mod auth;
mod authors;
mod blog;
mod clubs;
mod connections;
mod contract;
mod covers;
mod discord;
mod editions;
mod holders;
mod http;
mod invitations;
mod items;
mod libraries;
mod loans;
mod lockout;
mod logs;
mod lookalikes;
mod lookup;
mod meetings;
mod prod_copy;
mod progress;
mod push;
mod quotes;
mod reading_now;
mod readings;
mod reports;
mod rule_examples;
mod series;
mod sessions;
mod shutdown;
mod sittings;
mod stats;
mod tags;
mod timer;
mod users;
