//! Postgres pool and migrations.
//!
//! The pool connects lazily so the app boots, and `/healthz` answers, while
//! Postgres (Neon) is unreachable or asleep. Migrations never run at startup;
//! CI and deploy run them over the direct connection (`sqlx migrate run`).

use std::{str::FromStr, time::Duration};

use sqlx::{
    Connection, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};

/// Embedded migrations; `#[sqlx::test]` applies these to every test database.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();

/// Per-session cap on query run time, in milliseconds.
const STATEMENT_TIMEOUT_MS: &str = "10000";

/// Per-session cap on how long a transaction may wait for its next statement,
/// in milliseconds: an abandoned one must not hold its locks and connection.
const IDLE_IN_TRANSACTION_TIMEOUT_MS: &str = "30000";

/// A connection idle for longer is pinged before it is handed out, since the
/// database may have dropped it; one just used is not, which would cost every
/// query a second round trip.
const PING_AFTER_IDLE: Duration = Duration::from_secs(30);

/// Build a pool without connecting. Fails only on a malformed URL.
pub fn connect_lazy(database_url: &str, max_connections: u32) -> Result<PgPool, sqlx::Error> {
    let options = PgConnectOptions::from_str(database_url)?.options([
        ("statement_timeout", STATEMENT_TIMEOUT_MS),
        (
            "idle_in_transaction_session_timeout",
            IDLE_IN_TRANSACTION_TIMEOUT_MS,
        ),
    ]);
    Ok(PgPoolOptions::new()
        .max_connections(max_connections)
        .min_connections(0)
        .idle_timeout(Duration::from_secs(240))
        .acquire_timeout(Duration::from_secs(10))
        .test_before_acquire(false)
        .before_acquire(|connection, metadata| {
            Box::pin(async move {
                if metadata.idle_for > PING_AFTER_IDLE {
                    connection.ping().await?;
                }
                Ok(true)
            })
        })
        .connect_lazy_with(options))
}

/// Round-trips to Postgres; used only by tests and diagnostics, never `/healthz`.
pub async fn ping(pool: &PgPool) -> Result<i32, sqlx::Error> {
    sqlx::query_scalar!(r#"SELECT 1 AS "one!""#)
        .fetch_one(pool)
        .await
}
