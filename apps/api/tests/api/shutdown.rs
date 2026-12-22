use std::{sync::Arc, time::Duration};

use axum::{Router, routing::get};
use tokio::{io::AsyncWriteExt, net::TcpStream, sync::Notify};

use crate::support::unreachable_pool;

/// Signal a shutdown while a request that takes `work` is in its handler.
async fn shut_down_mid_request(
    work: Duration,
    grace: Duration,
) -> (anyhow::Result<()>, sqlx::PgPool) {
    let entered = Arc::new(Notify::new());
    let app = Router::new().route(
        "/work",
        get({
            let entered = entered.clone();
            move || async move {
                entered.notify_one();
                tokio::time::sleep(work).await;
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let db = unreachable_pool();
    let (signal, signalled) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(shelf_api::shutdown::serve(
        listener,
        app,
        db.clone(),
        async {
            let _ = signalled.await;
        },
        grace,
    ));
    let mut client = TcpStream::connect(addr).await.unwrap();
    client
        .write_all(b"GET /work HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n")
        .await
        .unwrap();
    entered.notified().await;
    signal.send(()).unwrap();
    (server.await.unwrap(), db)
}

#[tokio::test]
async fn a_drained_shutdown_succeeds_and_closes_the_pool() {
    let (result, db) =
        shut_down_mid_request(Duration::from_millis(100), Duration::from_secs(60)).await;
    result.unwrap();
    assert!(db.is_closed());
}

#[tokio::test]
async fn a_forced_shutdown_fails_and_still_closes_the_pool() {
    let (result, db) =
        shut_down_mid_request(Duration::from_secs(60), Duration::from_millis(10)).await;
    assert!(result.is_err());
    assert!(db.is_closed());
}
