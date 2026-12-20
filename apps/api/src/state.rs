/// Shared application state, cloned into every handler.
#[derive(Clone, Debug)]
pub struct AppState {
    /// Commit SHA this build was made from; reported by `/healthz`.
    pub sha: String,
}

impl AppState {
    pub fn new(sha: String) -> Self {
        Self { sha }
    }
}
