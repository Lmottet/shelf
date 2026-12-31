//! A running app per test: the real Router on a per-test database, a shared
//! clock and a mock server standing in for every external service.

use std::{sync::Arc, time::Duration};
use time::OffsetDateTime;

use axum::Router;
use shelf_api::{
    clock::Clock, config::Config, db, discord::SlashCommand, lookup::IsbnLookup,
    ratelimit::RateLimiter, router::build_router, state::AppState,
};
use sqlx::PgPool;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::path_regex};

use super::bearer_for;

pub(crate) const TEST_SHA: &str = "abc123def456";

pub(crate) struct TestApp {
    pub router: Router,
    pub state: AppState,
    pub db: PgPool,
    pub clock: Clock,
    /// Stands in for Open Library, the BnF, Google Books, Google's JWKS/token
    /// endpoints and Expo. The BnF has no record unless a test says otherwise.
    pub mock: MockServer,
    pub config: Config,
}

impl TestApp {
    /// `pool` comes from `#[sqlx::test]`: a fresh, migrated database.
    pub(crate) async fn new(pool: PgPool) -> Self {
        // Generous limiter so flows with many sign-ins are not throttled.
        Self::with_env(pool, &[]).await
    }

    /// A server with no image storage: the five variables left blank.
    pub(crate) async fn without_image_storage(pool: PgPool) -> Self {
        let blank = [
            "R2_ENDPOINT",
            "R2_BUCKET",
            "R2_ACCESS_KEY_ID",
            "R2_SECRET_ACCESS_KEY",
            "IMAGE_PUBLIC_BASE_URL",
        ]
        .map(|name| (name, ""));
        Self::with_env(pool, &blank).await
    }

    /// [`Self::new`] with some environment variables set differently.
    pub(crate) async fn with_env(pool: PgPool, env: &[(&str, &str)]) -> Self {
        let generous = RateLimiter::new(1000, Duration::from_millis(1));
        Self::build(pool, generous, env).await
    }

    /// Production rate limits.
    pub(crate) async fn strict(pool: PgPool) -> Self {
        Self::build(pool, RateLimiter::auth_default(), &[]).await
    }

    async fn build(pool: PgPool, limiter: RateLimiter, env: &[(&str, &str)]) -> Self {
        let mock = MockServer::start().await;
        bnf_knows_nothing(&mock).await;
        let config = test_config_with(&mock.uri(), env);
        let clock = Clock::real();
        let mut state = AppState::new(Arc::new(config.clone()), pool.clone(), clock.clone());
        state.auth_limiter = Arc::new(limiter);
        // Tests fire far more than 10 req/s from one (absent) IP.
        state.ip_limiter = Arc::new(RateLimiter::new(100_000, Duration::from_millis(1)));
        let router = build_router(state.clone());
        Self {
            router,
            state,
            db: pool,
            clock,
            mock,
            config,
        }
    }
}

/// The BnF's answer for an ISBN it has no record of, which is most of them: a
/// test that mounts its own, at wiremock's default priority, goes first.
async fn bnf_knows_nothing(mock: &MockServer) {
    let no_record = include_str!("../fixtures/bnf/no-record.xml");
    Mock::given(path_regex("^/bnf/"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(no_record.as_bytes(), "text/xml"))
        .with_priority(10)
        .mount(mock)
        .await;
}

/// A valid `Config` whose external base URLs all live under `base`.
fn test_config_with(base: &str, env: &[(&str, &str)]) -> Config {
    let url = |name: &str| -> Option<String> {
        if let Some((_, value)) = env.iter().find(|(n, _)| *n == name) {
            return Some((*value).to_string());
        }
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
            "GIT_SHA" => TEST_SHA.into(),
            "OPEN_LIBRARY_BASE_URL" => format!("{base}/openlibrary"),
            "GOOGLE_BOOKS_BASE_URL" => format!("{base}/books"),
            "BNF_BASE_URL" => format!("{base}/bnf/SRU"),
            "GOOGLE_JWKS_URL" => format!("{base}/google/jwks"),
            "GOOGLE_TOKEN_URL" => format!("{base}/google/token"),
            "PROVIDER_MIN_INTERVAL_MS" => "0".into(),
            "EXPO_ACCESS_TOKEN" => "test-expo-token".into(),
            "EXPO_PUSH_BASE_URL" => format!("{base}/expo"),
            "DISCORD_API_BASE_URL" => format!("{base}/discord"),
            "R2_ENDPOINT" => format!("{base}/r2"),
            "R2_BUCKET" => "shelf-test".into(),
            "R2_ACCESS_KEY_ID" => "test-key-id".into(),
            "R2_SECRET_ACCESS_KEY" => "test-secret".into(),
            "IMAGE_PUBLIC_BASE_URL" => "https://img.example.test".into(),
            _ => return None,
        })
    };
    Config::from_lookup(&url).expect("test config is valid")
}

/// State with a pool pointing at nothing, for tests that must not need Postgres.
pub(crate) fn unreachable_state() -> AppState {
    unreachable_state_with(&[])
}

/// [`unreachable_state`] with some environment variables set differently.
pub(crate) fn unreachable_state_with(env: &[(&str, &str)]) -> AppState {
    AppState::new(
        Arc::new(test_config_with("http://127.0.0.1:1", env)),
        unreachable_pool(),
        Clock::real(),
    )
}

/// A pool pointing at nothing. For tests that must not need Postgres.
pub(crate) fn unreachable_pool() -> PgPool {
    db::connect_lazy("postgres://nobody:nothing@127.0.0.1:1/none", 1).expect("valid url")
}

impl TestApp {
    /// Replace the bot's slash commands, whose production list is what
    /// `AppState` starts with.
    pub(crate) fn with_commands(mut self, commands: Vec<SlashCommand>) -> Self {
        self.state.slash_commands = commands.into();
        self.router = build_router(self.state.clone());
        self
    }

    /// Replace the per-User lookup limiter (burst, then one token per `refill`).
    pub(crate) fn with_lookup_limit(mut self, burst: u32, refill: Duration) -> Self {
        self.state.isbn_lookup = Arc::new(IsbnLookup::new(
            &self.config,
            self.db.clone(),
            self.clock.clone(),
            RateLimiter::new(burst, refill),
        ));
        self.router = build_router(self.state.clone());
        self
    }

    /// Replace the overall lookup deadline. It defaults to production's 8 s, so
    /// that a loaded machine does not fail a scan that should succeed: only a
    /// test about running out of time shortens it.
    pub(crate) fn with_lookup_deadline(mut self, deadline: Duration) -> Self {
        self.config.isbn_lookup_deadline = deadline;
        self.rebuild_lookup()
    }

    /// Replace how long one provider call may take (4 s by default).
    pub(crate) fn with_provider_timeout(mut self, timeout: Duration) -> Self {
        self.config.provider_timeout = timeout;
        self.rebuild_lookup()
    }

    fn rebuild_lookup(mut self) -> Self {
        self.state.isbn_lookup = Arc::new(IsbnLookup::new(
            &self.config,
            self.db.clone(),
            self.clock.clone(),
            RateLimiter::lookup_default(),
        ));
        self.router = build_router(self.state.clone());
        self
    }
}

/// The usual cast: an Admin and two ordinary Users, each with a bearer Session.
pub(crate) struct Users {
    pub app: TestApp,
    pub pool: PgPool,
    pub admin: String,
    pub ann: String,
    pub bob: String,
}

pub(crate) async fn users(pool: PgPool) -> Users {
    users_with_env(pool, &[]).await
}

/// [`users`] on an app with some environment variables set differently.
pub(crate) async fn users_with_env(pool: PgPool, env: &[(&str, &str)]) -> Users {
    let app = TestApp::with_env(pool.clone(), env).await;
    cast_of(app, pool).await
}

/// [`users_with_env`], signed in at `now`: Sessions expire by the same clock.
pub(crate) async fn users_at(pool: PgPool, env: &[(&str, &str)], now: OffsetDateTime) -> Users {
    let app = TestApp::with_env(pool.clone(), env).await;
    app.clock.set(now);
    cast_of(app, pool).await
}

async fn cast_of(app: TestApp, pool: PgPool) -> Users {
    let admin = bearer_for(&app, "sub-admin", "admin@example.com", "admin").await;
    let ann = bearer_for(&app, "sub-ann", "ann@example.com", "member").await;
    let bob = bearer_for(&app, "sub-bob", "bob@example.com", "member").await;
    Users {
        app,
        pool,
        admin,
        ann,
        bob,
    }
}
