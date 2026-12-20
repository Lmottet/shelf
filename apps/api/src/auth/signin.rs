//! Turning a verified Google identity into a User and a Session.

use uuid::Uuid;

use super::{
    google::{Identity, Refusal},
    sessions::{self, Kind, NewSession, internal},
};
use crate::{error::ApiError, libraries, state::AppState};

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
/// Invitation. Otherwise a pending Invitation for the verified email is redeemed.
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
                redeem_invitation(state, identity, &email).await?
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
    let now = state.clock.now();
    let user_id = Uuid::now_v7();
    let mut tx = state.db.begin().await.map_err(internal)?;
    let inserted = sqlx::query!(
        "INSERT INTO users (id, email, google_sub, google_name, role, created_at)
         VALUES ($1, $2, $3, $4, 'admin', $5)
         ON CONFLICT DO NOTHING",
        user_id,
        email,
        identity.sub,
        identity.name,
        now,
    )
    .execute(&mut *tx)
    .await
    .map_err(internal)?;
    if inserted.rows_affected() == 1 {
        libraries::create_for(&mut tx, user_id, now)
            .await
            .map_err(internal)?;
    }
    tx.commit().await.map_err(internal)?;
    // Only an account bound to *this* identity counts as signed in.
    user_by_sub(state, &identity.sub)
        .await?
        .ok_or(SignInError::Refused(Refusal::AdminEmailTaken))
}

/// First login of an invited person: in one transaction, take the pending
/// Invitation for `email` and create the User bound to this Google `sub`.
///
/// Every way of not being let in (no Invitation, revoked, already used by
/// someone else) ends in the same `NotInvited` refusal after the same work.
async fn redeem_invitation(
    state: &AppState,
    identity: &Identity,
    email: &str,
) -> Result<Uuid, SignInError> {
    let now = state.clock.now();
    let mut tx = state.db.begin().await.map_err(internal)?;
    let invitation = sqlx::query_scalar!(
        "UPDATE invitations SET status = 'accepted', accepted_at = $2
         WHERE email = $1 AND status = 'pending'
         RETURNING id",
        email,
        now,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(internal)?;
    let created = match invitation {
        Some(invitation_id) => {
            let user_id = Uuid::now_v7();
            let inserted = sqlx::query!(
                "INSERT INTO users (id, email, google_sub, google_name, role, created_at)
                 VALUES ($1, $2, $3, $4, 'member', $5)
                 ON CONFLICT DO NOTHING",
                user_id,
                email,
                identity.sub,
                identity.name,
                now,
            )
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
            if inserted.rows_affected() == 1 {
                sqlx::query!(
                    "UPDATE invitations SET accepted_by = $2 WHERE id = $1",
                    invitation_id,
                    user_id
                )
                .execute(&mut *tx)
                .await
                .map_err(internal)?;
                libraries::create_for(&mut tx, user_id, now)
                    .await
                    .map_err(internal)?;
                Some(user_id)
            } else {
                None
            }
        }
        None => None,
    };
    match created {
        Some(user_id) => {
            tx.commit().await.map_err(internal)?;
            Ok(user_id)
        }
        None => {
            // Roll back so a clash leaves the Invitation pending. A concurrent
            // login of this same identity may have just won the race.
            tx.rollback().await.map_err(internal)?;
            user_by_sub(state, &identity.sub)
                .await?
                .ok_or(SignInError::Refused(Refusal::NotInvited))
        }
    }
}
