//! Turning a verified Google identity into a User and a Session.
//!
//! This module only decides *which* way in applies; `users` makes the User
//! and `invitations` redeems the Invitation.

use super::{
    Role,
    google::{Identity, Refusal},
    sessions::{self, Kind, NewSession},
};
use crate::{
    email::Email,
    error::ApiError,
    ids::UserId,
    invitations,
    state::AppState,
    users::{self, NewUser},
};

pub(crate) enum SignInError {
    /// Anything the client must not be able to tell apart.
    Refused(Refusal),
    Internal(ApiError),
}

impl From<ApiError> for SignInError {
    fn from(e: ApiError) -> Self {
        SignInError::Internal(e)
    }
}

impl From<sqlx::Error> for SignInError {
    fn from(e: sqlx::Error) -> Self {
        SignInError::Internal(e.into())
    }
}

/// Resolve the User for `identity` and start a new Session.
///
/// Known Google `sub`: that User, whatever their email is now. Otherwise only
/// an email listed in `ADMIN_EMAILS` may join, as an Admin, with no
/// Invitation. Otherwise a pending Invitation for the verified email is redeemed.
pub(crate) async fn sign_in(
    state: &AppState,
    identity: &Identity,
    kind: Kind,
) -> Result<NewSession, SignInError> {
    sessions::purge_expired(state).await?;

    let user_id = match users::by_google_sub(&state.db, &identity.sub).await? {
        Some(id) => id,
        None => join(state, identity).await?,
    };
    Ok(sessions::create(state, user_id, kind).await?)
}

/// First login: an Admin email joins directly, anyone else through their
/// Invitation.
///
/// Every way of not being let in (no Invitation, revoked, already used by
/// someone else) ends in the same refusal after the same work. When nothing
/// was created, a concurrent first login of this same identity may have won
/// the race, so the `sub` is looked up once more before refusing.
async fn join(state: &AppState, identity: &Identity) -> Result<UserId, SignInError> {
    // Google verified it; one that does not even parse cannot match anything.
    let Some(email) = Email::parse(&identity.email) else {
        return Err(SignInError::Refused(Refusal::NotInvited));
    };
    let is_admin = state.config.admin_emails.contains(&email);
    let new = NewUser {
        email: email.as_str(),
        google_sub: &identity.sub,
        google_name: identity.name.as_deref(),
        role: if is_admin { Role::Admin } else { Role::Member },
    };
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    let created = if is_admin {
        users::create(&mut tx, new, now).await?
    } else {
        invitations::redeem(&mut tx, new, now).await?
    };
    if let Some(user_id) = created {
        tx.commit().await?;
        return Ok(user_id);
    }
    // Roll back so a clash leaves the Invitation pending.
    tx.rollback().await?;
    let refusal = if is_admin {
        Refusal::AdminEmailTaken
    } else {
        Refusal::NotInvited
    };
    users::by_google_sub(&state.db, &identity.sub)
        .await?
        .ok_or(SignInError::Refused(refusal))
}
