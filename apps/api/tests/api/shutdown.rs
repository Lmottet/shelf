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
        std::future::ready(()),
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

/// Shut an idle server down while `background` (the bot) is still winding down.
async fn shut_down_with(
    db: sqlx::PgPool,
    background: impl Future<Output = ()> + Send + 'static,
    grace: Duration,
) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    shelf_api::shutdown::serve(
        listener,
        Router::new(),
        db,
        std::future::ready(()),
        background,
        grace,
    )
    .await
}

#[tokio::test]
async fn background_work_is_awaited_before_the_pool_closes() {
    let db = unreachable_pool();
    let closed_when_done = Arc::new(std::sync::OnceLock::new());
    let (release, released) = tokio::sync::oneshot::channel::<()>();
    let background = {
        let (db, seen) = (db.clone(), closed_when_done.clone());
        async move {
            let _ = released.await;
            seen.set(db.is_closed()).unwrap();
        }
    };
    let shutting_down = tokio::spawn(shut_down_with(
        db.clone(),
        background,
        Duration::from_secs(60),
    ));
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!shutting_down.is_finished());

    release.send(()).unwrap();
    shutting_down.await.unwrap().unwrap();
    assert_eq!(closed_when_done.get(), Some(&false));
    assert!(db.is_closed());
}

#[tokio::test]
async fn background_work_is_abandoned_after_the_grace_period() {
    let db = unreachable_pool();
    let result = shut_down_with(
        db.clone(),
        std::future::pending(),
        Duration::from_millis(10),
    )
    .await;
    assert!(result.is_err());
    assert!(db.is_closed());
}
