//! A running app per test: the real Router on a per-test database, a shared
//! clock and a mock server standing in for every external service.

use axum::Router;
use shelf_api::{clock::Clock, config::Config, db, router::build_router, state::AppState};
use sqlx::PgPool;
use wiremock::MockServer;

pub const TEST_SHA: &str = "abc123def456";

pub struct TestApp {
    pub router: Router,
    pub db: PgPool,
    pub clock: Clock,
    /// Stands in for Open Library, Google Books and Google's JWKS/token endpoints.
    pub mock: MockServer,
    pub config: Config,
}

impl TestApp {
    /// `pool` comes from `#[sqlx::test]`: a fresh, migrated database.
    pub async fn new(pool: PgPool) -> Self {
        let mock = MockServer::start().await;
        let config = test_config(&mock);
        let clock = Clock::real();
        let router = build_router(AppState::new(TEST_SHA.into(), pool.clone(), clock.clone()));
        Self {
            router,
            db: pool,
            clock,
            mock,
            config,
        }
    }
}

/// A valid `Config` whose external base URLs all point at `mock`.
pub fn test_config(mock: &MockServer) -> Config {
    let base = mock.uri();
    let url = |name: &str| -> Option<String> {
        Some(match name {
            "DATABASE_URL" => "postgres://shelf:shelf@localhost:5432/shelf".into(),
            "PUBLIC_API_URL" => "http://localhost:8080".into(),
            "WEB_ORIGIN" => "http://localhost:5173".into(),
            "GOOGLE_CLIENT_ID" => "test-client-id".into(),
            "GOOGLE_CLIENT_SECRET" => "test-client-secret".into(),
            "GOOGLE_MOBILE_AUD" => "test-mobile-aud".into(),
            "GOOGLE_BOOKS_API_KEY" => "test-books-key".into(),
            "OPEN_LIBRARY_CONTACT_EMAIL" => "test@example.com".into(),
            "ADMIN_EMAILS" => "admin@example.com".into(),
            "OPEN_LIBRARY_BASE_URL" => format!("{base}/openlibrary/"),
            "GOOGLE_BOOKS_BASE_URL" => format!("{base}/books/"),
            "GOOGLE_JWKS_URL" => format!("{base}/google/jwks"),
            "GOOGLE_TOKEN_URL" => format!("{base}/google/token"),
            _ => return None,
        })
    };
    Config::from_lookup(&url).expect("test config is valid")
}

/// A pool pointing at nothing. For tests that must not need Postgres.
pub fn unreachable_pool() -> PgPool {
    db::connect_lazy("postgres://nobody:nothing@127.0.0.1:1/none").expect("valid url")
}
