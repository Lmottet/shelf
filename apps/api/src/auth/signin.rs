//! Turning a verified Google identity into a User and a Session.

use uuid::Uuid;

use super::{
    google::{Identity, Refusal},
    sessions::{self, Kind, NewSession, internal},
};
use crate::{error::ApiError, state::AppState};

pub enum SignInError {
    /// Anything the client must not be able to tell apart.
    Refused(Refusal),
    Internal(ApiError),
}

impl From<ApiError> for SignInError {
    fn from(e: ApiError) -> Self {
        SignInError::Internal(e)
    }
}

/// Resolve the User for `identity` and start a new Session.
///
/// Known Google `sub`: that User, whatever their email is now. Otherwise only
/// an email listed in `ADMIN_EMAILS` may join, as an Admin, with no
/// Invitation. Redeeming Invitations (#9) belongs at the marked place below.
pub async fn sign_in(
    state: &AppState,
    identity: &Identity,
    kind: Kind,
) -> Result<NewSession, SignInError> {
    sessions::purge_expired(state).await?;

    let user_id = match user_by_sub(state, &identity.sub).await? {
        Some(id) => id,
        None => {
            let email = identity.email.trim().to_lowercase();
            if state.config.admin_emails.contains(&email) {
                create_admin(state, identity, &email).await?
            } else {
                // #9: look up and redeem a pending Invitation for `email` here.
                return Err(SignInError::Refused(Refusal::NotInvited));
            }
        }
    };
    Ok(sessions::create(state, user_id, kind).await?)
}

async fn user_by_sub(state: &AppState, sub: &str) -> Result<Option<Uuid>, ApiError> {
    sqlx::query_scalar!("SELECT id FROM users WHERE google_sub = $1", sub)
        .fetch_optional(&state.db)
        .await
        .map_err(internal)
}

async fn create_admin(
    state: &AppState,
    identity: &Identity,
    email: &str,
) -> Result<Uuid, SignInError> {
    // Conflicts on either unique column (a concurrent first login, or the
    // email already bound to another identity) insert nothing.
    sqlx::query!(
        "INSERT INTO users (id, email, google_sub, google_name, role, created_at)
         VALUES ($1, $2, $3, $4, 'admin', $5)
         ON CONFLICT DO NOTHING",
        Uuid::now_v7(),
        email,
        identity.sub,
        identity.name,
        state.clock.now(),
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;
    // Only an account bound to *this* identity counts as signed in.
    user_by_sub(state, &identity.sub)
        .await?
        .ok_or(SignInError::Refused(Refusal::AdminEmailTaken))
}
