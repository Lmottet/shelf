use axum::{Router, body::Body, http::Request, response::Response};
use http_body_util::BodyExt;
use shelf_api::{router::build_router, state::AppState};
use tower::ServiceExt;

pub const TEST_SHA: &str = "abc123def456";

pub fn app() -> Router {
    build_router(AppState::new(TEST_SHA.to_string()))
}

pub async fn send(app: Router, req: Request<Body>) -> Response {
    app.oneshot(req).await.unwrap()
}

pub async fn get(app: Router, path: &str) -> Response {
    send(app, Request::get(path).body(Body::empty()).unwrap()).await
}

pub async fn json_body(res: Response) -> serde_json::Value {
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}
