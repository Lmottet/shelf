use std::{net::SocketAddr, time::Duration};

use anyhow::Context;
use secrecy::ExposeSecret;
use shelf_api::{
    clock::Clock,
    config::{Config, LogFormat},
    db, discord, memory,
    report::{self, Reporter, Reports},
    router::build_router,
    shutdown,
    state::AppState,
    timer,
};
use tokio::{net::TcpListener, signal, sync::oneshot};
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Local development only; a missing .env is normal.
    let _ = dotenvy::dotenv();

    let config = Config::from_env()?;
    // Dropped last, which sends what is pending.
    let reporter = report::options(&config).map(Reporter::start);
    init_tracing(config.log_format, reporter.as_ref());
    let served = report::logging_panic("server", run(config)).await;
    // What `main` returns is printed, not logged.
    if let Err(error) = &served {
        tracing::error!(error_kind = %kind_of(error), error = %format!("{error:#}"), "the server failed");
    }
    served
}

/// What kind of failure stopped the server: its message may name an address.
fn kind_of(error: &anyhow::Error) -> String {
    error
        .chain()
        .find_map(|cause| cause.downcast_ref::<std::io::Error>())
        .map_or_else(|| "other".to_owned(), |e| format!("io:{:?}", e.kind()))
}

async fn run(config: Config) -> anyhow::Result<()> {
    let db = db::connect_lazy(
        config.database_url.expose_secret(),
        config.database_max_connections,
    )?;
    let state = AppState::new(std::sync::Arc::new(config), db.clone(), Clock::real());
    let git_sha = state.config.git_sha.clone();
    let port = state.config.port;
    let app = build_router(state.clone());
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("cannot bind {addr}"))?;
    tracing::info!(%addr, sha = %git_sha, "listening");
    // Not awaited: it never holds up shutdown.
    tokio::spawn(timer::run(state.clone()));

    memory::log_hourly();

    // Only now that the port is ours: a second local server has exited above,
    // before it could connect as a second bot.
    let bot = discord::start(state);
    let (stopping, stop_asked) = oneshot::channel();
    let signal = async move {
        shutdown_signal().await;
        let _ = stopping.send(());
    };
    let bot_stopped = async move {
        let _ = stop_asked.await;
        if let Some(bot) = bot {
            bot.stop().await;
        }
    };

    // An error here is a non-zero exit.
    shutdown::serve(listener, app, db, signal, bot_stopped, SHUTDOWN_GRACE).await
}

fn init_tracing(format: LogFormat, reporter: Option<&Reporter>) {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn"));
    let reports = reporter.map(|reporter| {
        let client = reporter.client();
        Reports::to(move || Some(client.clone()))
    });
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    match format {
        LogFormat::Json => builder.json().finish().with(reports).init(),
        LogFormat::Pretty => builder.pretty().finish().with(reports).init(),
    }
}

/// Resolves on SIGTERM/Ctrl-C.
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
}

#[cfg(test)]
mod tests {
    use std::io;

    use anyhow::Context;

    use super::kind_of;

    #[test]
    fn the_kind_of_a_failure_holds_no_address() {
        let refused = Err::<(), _>(io::Error::from(io::ErrorKind::AddrInUse))
            .context("cannot bind 0.0.0.0:8080")
            .unwrap_err();
        assert_eq!(kind_of(&refused), "io:AddrInUse");
        assert_eq!(kind_of(&anyhow::anyhow!("no database at db:5432")), "other");
    }
}
