//! Serving until told to stop, then draining for at most a grace period.

use std::{net::SocketAddr, time::Duration};

use axum::Router;
use sqlx::PgPool;
use tokio::{net::TcpListener, sync::oneshot};

/// Longest wait for the pool to close: after a forced shutdown a stuck request
/// may still hold a connection.
const POOL_CLOSE_TIMEOUT: Duration = Duration::from_secs(2);

/// Serve `app` until `signal` resolves, let requests in flight finish for up to
/// `grace`, then close the pool. An error when requests had to be abandoned.
pub async fn serve(
    listener: TcpListener,
    app: Router,
    db: PgPool,
    signal: impl Future<Output = ()> + Send + 'static,
    grace: Duration,
) -> anyhow::Result<()> {
    let (draining, drain_started) = oneshot::channel();
    let server = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        signal.await;
        tracing::info!("shutdown signal received, draining");
        let _ = draining.send(());
    });
    let out_of_time = async {
        if drain_started.await.is_ok() {
            tokio::time::sleep(grace).await;
        } else {
            std::future::pending::<()>().await;
        }
    };
    let outcome = tokio::select! {
        ended = server => ended.map_err(anyhow::Error::from),
        () = out_of_time => Err(anyhow::anyhow!("grace period over, requests abandoned")),
    };
    if tokio::time::timeout(POOL_CLOSE_TIMEOUT, db.close())
        .await
        .is_err()
    {
        tracing::warn!("pool still in use, not waiting any longer");
    }
    outcome
}
