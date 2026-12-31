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
    invitations,
    state::AppState,
    users::{self, NewUser, Recognised},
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
/// Known Google `sub`: that User, whatever their email is now. A User whose
/// email an Admin changed: the first account carrying the new one. Otherwise
/// only an email listed in `ADMIN_EMAILS` may join, as an Admin, with no
/// Invitation; otherwise a pending Invitation for the verified email is
/// redeemed. A disabled User gets no Session.
pub(crate) async fn sign_in(
    state: &AppState,
    identity: &Identity,
    kind: Kind,
) -> Result<NewSession, SignInError> {
    sessions::purge_expired(state).await?;

    if let Some(session) = start(state, identity, kind).await? {
        return Ok(session);
    }
    let refusal = join(state, identity).await?;
    // Joined just now, or a concurrent first login of this same identity won
    // the race.
    start(state, identity, kind)
        .await?
        .ok_or(SignInError::Refused(refusal))
}

/// A new Session for the User `identity` is, if it is one.
async fn start(
    state: &AppState,
    identity: &Identity,
    kind: Kind,
) -> Result<Option<NewSession>, SignInError> {
    let email = Email::parse(&identity.email);
    let mut tx = state.db.begin().await?;
    let recognised = users::recognise(
        &mut tx,
        &identity.sub,
        email.as_deref(),
        identity.name.as_deref(),
    )
    .await?;
    let user = match recognised {
        Recognised::User(user) => user,
        Recognised::Disabled => return Err(SignInError::Refused(Refusal::Disabled)),
        Recognised::Nobody => return Ok(None),
    };
    let session = sessions::insert(&mut tx, user, kind, state.clock.now()).await?;
    tx.commit().await?;
    Ok(Some(session))
}

/// First login: an Admin email joins directly, anyone else through their
/// Invitation. Answers what to refuse with should there still be no User.
///
/// Every way of not being let in (no Invitation, revoked, already used by
/// someone else) ends in the same refusal after the same work.
async fn join(state: &AppState, identity: &Identity) -> Result<Refusal, SignInError> {
    // Google verified it; one that does not even parse cannot match anything.
    let Some(email) = Email::parse(&identity.email) else {
        return Ok(Refusal::NotInvited);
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
    // Roll back so a clash leaves the Invitation pending.
    if created.is_some() {
        tx.commit().await?;
    } else {
        tx.rollback().await?;
    }
    Ok(if is_admin {
        Refusal::AdminEmailTaken
    } else {
        Refusal::NotInvited
    })
}
