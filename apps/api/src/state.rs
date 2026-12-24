use std::sync::Arc;

use sqlx::PgPool;
use tokio::sync::Notify;

use crate::{
    auth::google::GoogleSignIn,
    clock::Clock,
    config::Config,
    discord::{self, Discord, SlashCommand},
    lookup::IsbnLookup,
    push::Expo,
    ratelimit::RateLimiter,
    storage::Storage,
};

/// Shared application state, cloned into every handler.
#[derive(Clone, Debug)]
pub struct AppState {
    pub config: Arc<Config>,
    /// Lazily connected pool; never touched by `/healthz`.
    pub db: PgPool,
    /// Source of "now"; real in production, adjustable in tests.
    pub clock: Clock,
    pub google: Arc<GoogleSignIn>,
    /// Per-IP limiter for `/auth/*`.
    pub auth_limiter: Arc<RateLimiter>,
    /// Global per-IP limiter for every route except the health probes.
    pub ip_limiter: Arc<RateLimiter>,
    pub isbn_lookup: Arc<IsbnLookup>,
    pub discord: Arc<Discord>,
    /// The bot's slash commands; its own list, except in tests.
    pub slash_commands: Arc<[SlashCommand]>,
    /// Image storage; none when it is not configured.
    pub(crate) storage: Option<Arc<Storage>>,
    /// The push service; none when push is not configured.
    pub(crate) push: Option<Arc<Expo>>,
    /// Wakes the timer after a write that changes what is due. `notify_one`,
    /// so a wake sent while the timer runs is kept.
    pub timer_wake: Arc<Notify>,
}

impl AppState {
    pub fn new(config: Arc<Config>, db: PgPool, clock: Clock) -> Self {
        let google = Arc::new(GoogleSignIn::new(&config, clock.clone()));
        let per_user = RateLimiter::lookup_default();
        let isbn_lookup = IsbnLookup::new(&config, db.clone(), clock.clone(), per_user);
        let discord = Arc::new(Discord::new(&config, clock.clone()));
        let storage = config
            .image_storage
            .as_ref()
            .map(|c| Arc::new(Storage::new(c)));
        let push = config
            .expo_access_token
            .clone()
            .map(|token| Arc::new(Expo::new(&config.expo_push_base_url, token)));
        Self {
            storage,
            push,
            timer_wake: Arc::default(),
            config,
            db,
            clock,
            google,
            auth_limiter: Arc::new(RateLimiter::auth_default()),
            ip_limiter: Arc::new(RateLimiter::ip_default()),
            isbn_lookup: Arc::new(isbn_lookup),
            discord,
            slash_commands: discord::commands::all().into(),
        }
    }
}
