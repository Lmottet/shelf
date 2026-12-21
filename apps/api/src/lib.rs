//! shelf API library: everything the `server` binary wires together.

pub mod access;
pub mod auth;
pub mod clock;
pub mod config;
pub mod db;
pub mod editions;
pub mod email;
pub mod error;
pub mod extract;
pub mod ids;
pub mod invitations;
pub mod isbn;
pub mod items;
pub mod libraries;
pub mod lookup;
pub mod middleware;
pub mod openapi;
pub mod ratelimit;
pub mod readings;
pub mod router;
pub mod state;
pub mod tags;
pub mod users;
