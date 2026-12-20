use axum::{Json, Router, extract::State, routing::get};
use serde::Serialize;

use crate::{auth::Public, state::AppState};

#[derive(Serialize)]
struct Health {
    status: &'static str,
    sha: String,
}

/// DB-free liveness probe. Must never touch Postgres.
async fn healthz(_: Public, State(state): State<AppState>) -> Json<Health> {
    Json(Health {
        status: "ok",
        sha: state.sha,
    })
}

pub fn build_router(state: AppState) -> Router {
    Router::new().route("/healthz", get(healthz)).with_state(state)
}
