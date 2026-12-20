use std::{sync::Arc, time::Duration};

use sqlx::PgPool;

use crate::{
    auth::{google::JwksCache, ratelimit::RateLimiter},
    clock::Clock,
    config::Config,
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
    /// Per-User limiter for ISBN lookups.
    pub lookup_limiter: Arc<RateLimiter>,
    /// Open Library (and, later, Google Books) with their outbound limits.
    pub providers: Arc<crate::providers::Providers>,
    /// Google Books hits awaiting the User's confirm (never persisted).
    pub google_cache: Arc<crate::providers::TransientCache>,
}

impl AppState {
    pub fn new(config: Arc<Config>, db: PgPool, clock: Clock) -> Self {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(5))
            .build()
            .expect("static reqwest client configuration");
        let providers = Arc::new(crate::providers::Providers::new(&config));
        Self {
            sha: config.git_sha.clone(),
            config,
            db,
            clock,
            http,
            jwks: JwksCache::default(),
            auth_limiter: Arc::new(RateLimiter::auth_default()),
            ip_limiter: Arc::new(RateLimiter::ip_default()),
            lookup_limiter: Arc::new(RateLimiter::lookup_default()),
            providers,
            google_cache: Arc::default(),
        }
    }
}
