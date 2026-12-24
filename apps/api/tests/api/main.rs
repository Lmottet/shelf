//! Every integration test, in one binary: the harness compiles and links once,
//! and a helper nobody uses shows up as a warning.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test fails by panicking, helpers included"
)]

mod support;

mod auth;
mod authors;
mod contract;
mod discord;
mod discord_commands;
mod editions;
mod http;
mod invitations;
mod items;
mod libraries;
mod logs;
mod lookup;
mod prod_copy;
mod readings;
mod rule_examples;
mod series;
mod sessions;
mod shutdown;
mod tags;
mod users;
