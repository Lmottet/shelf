use std::{sync::Arc, time::Duration};

use sqlx::PgPool;

use crate::{
    auth::google::JwksCache, clock::Clock, config::Config, lookup::IsbnLookup,
    ratelimit::RateLimiter,
};

/// Shared application state, cloned into every handler.
#[derive(Clone, Debug)]
pub struct AppState {
    /// Commit SHA this build was made from; reported by `/healthz`.
    pub sha: String,
    pub config: Arc<Config>,
    /// Lazily connected pool; never touched by `/healthz`.
    pub db: PgPool,
    /// Source of "now"; real in production, adjustable in tests.
    pub clock: Clock,
    /// Outbound HTTP (Google). Redirects are disabled: an unexpected redirect
    /// from an identity provider is never followed.
    pub http: reqwest::Client,
    pub jwks: JwksCache,
    /// Per-IP limiter for `/auth/*`.
    pub auth_limiter: Arc<RateLimiter>,
    /// Global per-IP limiter for every route except `/healthz`.
    pub ip_limiter: Arc<RateLimiter>,
    pub isbn_lookup: Arc<IsbnLookup>,
}

impl AppState {
    pub fn new(config: Arc<Config>, db: PgPool, clock: Clock) -> Self {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(5))
            .build()
            .expect("static reqwest client configuration");
        let per_user = RateLimiter::lookup_default();
        let isbn_lookup = IsbnLookup::new(&config, db.clone(), clock.clone(), per_user);
        Self {
            sha: config.git_sha.clone(),
            config,
            db,
            clock,
            http,
            jwks: JwksCache::default(),
            auth_limiter: Arc::new(RateLimiter::auth_default()),
            ip_limiter: Arc::new(RateLimiter::ip_default()),
            isbn_lookup: Arc::new(isbn_lookup),
        }
    }
}
