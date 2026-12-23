//! shelf API library: everything the `server` binary wires together.

pub mod access;
pub mod auth;
pub(crate) mod authors;
pub mod clock;
pub mod config;
pub mod db;
pub(crate) mod editions;
pub(crate) mod email;
pub(crate) mod error;
pub(crate) mod extract;
pub(crate) mod ids;
pub(crate) mod invitations;
pub mod isbn;
pub(crate) mod items;
pub(crate) mod libraries;
pub mod lookup;
pub(crate) mod middleware;
pub mod openapi;
pub mod ratelimit;
pub(crate) mod readings;
pub mod router;
pub mod shutdown;
pub mod state;
pub(crate) mod tags;
pub(crate) mod typeahead;
pub mod users;
