//! Every integration test, in one binary: the harness compiles and links once,
//! and a helper nobody uses shows up as a warning.

mod support;

mod auth;
mod contract;
mod editions;
mod http;
mod invitations;
mod items;
mod libraries;
mod logs;
mod lookup;
mod prod_copy;
mod readings;
mod sessions;
mod tags;
