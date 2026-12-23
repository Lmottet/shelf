use std::{net::SocketAddr, time::Duration};

use anyhow::Context;
use secrecy::ExposeSecret;
use shelf_api::{
    clock::Clock,
    config::{Config, LogFormat},
    db,
    router::build_router,
    state::AppState,
};
use tokio::{net::TcpListener, signal};
use tracing_subscriber::EnvFilter;

const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Local development only; a missing .env is normal.
    let _ = dotenvy::dotenv();

    let config = Config::from_env()?;
    init_tracing(config.log_format);

    let db = db::connect_lazy(config.database_url.expose_secret())?;
    let state = AppState::new(std::sync::Arc::new(config), db, Clock::real());
    let git_sha = state.sha.clone();
    let port = state.config.port;
    let app = build_router(state);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("cannot bind {addr}"))?;
    tracing::info!(%addr, sha = %git_sha, "listening");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
    Ok(())
}

fn init_tracing(format: LogFormat) {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn"));
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    match format {
        LogFormat::Json => builder.json().init(),
        LogFormat::Pretty => builder.pretty().init(),
    }
}

/// Resolves on SIGTERM/Ctrl-C and arms a hard exit so a stuck connection
/// cannot hold the process past the grace period.
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        #[allow(
            clippy::expect_used,
            reason = "without a handler there is no clean shutdown"
        )]
        let mut term = signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler");
        tokio::select! {
            _ = signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    #[allow(
        clippy::expect_used,
        reason = "without a handler there is no clean shutdown"
    )]
    {
        signal::ctrl_c().await.expect("install Ctrl-C handler");
    }

    tracing::info!("shutdown signal received, draining");
    tokio::spawn(async {
        tokio::time::sleep(SHUTDOWN_GRACE).await;
        tracing::warn!("grace period over, exiting");
        std::process::exit(0);
    });
}
