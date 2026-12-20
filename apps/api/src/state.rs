use sqlx::PgPool;

use crate::clock::Clock;

/// Shared application state, cloned into every handler.
#[derive(Clone, Debug)]
pub struct AppState {
    /// Commit SHA this build was made from; reported by `/healthz`.
    pub sha: String,
    /// Lazily connected pool; never touched by `/healthz`.
    pub db: PgPool,
    /// Source of "now"; real in production, adjustable in tests.
    pub clock: Clock,
}

impl AppState {
    pub fn new(sha: String, db: PgPool, clock: Clock) -> Self {
        Self { sha, db, clock }
    }
}
