//! Invitations: an email an Admin has allowed to join. Admins create and
//! revoke them; [`redeem`] lets the invited person in at first login.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AdminUser,
    error::{ApiError, Problem},
    extract::{Json, Path},
    state::AppState,
    users::{self, NewUser},
};

#[derive(Debug, Clone, Copy, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum InvitationStatus {
    Pending,
    Accepted,
    Revoked,
}

#[derive(Serialize, ToSchema)]
pub struct Invitation {
    id: Uuid,
    /// Lower-cased; matched case-insensitively against the Google email.
    email: String,
    status: InvitationStatus,
    #[serde(with = "time::serde::rfc3339")]
    invited_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    accepted_at: Option<OffsetDateTime>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewInvitation {
    email: String,
}

/// A deliberately loose shape check: Google has verified the real address.
fn valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    email.len() <= 254
        && !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains('@')
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Invite an email address.
///
/// Admin only. At most one pending Invitation exists per email; an email that
/// already belongs to a User cannot be invited.
#[utoipa::path(
    post,
    path = "/invitations",
    tag = "invitations",
    request_body = NewInvitation,
    responses(
        (status = 201, description = "The new pending Invitation", body = Invitation),
        (status = 409, description = "A pending Invitation or a User with this email exists", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Not an email address", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create(
    AdminUser(admin): AdminUser,
    State(state): State<AppState>,
    Json(input): Json<NewInvitation>,
) -> Result<(StatusCode, Json<Invitation>), ApiError> {
    let email = input.email.trim().to_lowercase();
    if !valid_email(&email) {
        return Err(ApiError::Validation("email is not valid".into()));
    }
    let invitation = sqlx::query_as!(
        Invitation,
        r#"INSERT INTO invitations (id, email, status, invited_at, invited_by)
           SELECT $1, $2, 'pending', $3, $4
           WHERE NOT EXISTS (SELECT 1 FROM users WHERE email = $2)
           ON CONFLICT DO NOTHING
           RETURNING id, email::text AS "email!", status AS "status: InvitationStatus",
                     invited_at, accepted_at"#,
        Uuid::now_v7(),
        email,
        state.clock.now(),
        admin.id,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::Conflict("this email is already invited or has joined".into()))?;
    Ok((StatusCode::CREATED, Json(invitation)))
}

/// List every Invitation, newest first.
///
/// Admin only. Includes accepted and revoked ones.
#[utoipa::path(
    get,
    path = "/invitations",
    tag = "invitations",
    responses(
        (status = 200, description = "All Invitations, newest first", body = Vec<Invitation>),
    )
)]
pub async fn list(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Invitation>>, ApiError> {
    let invitations = sqlx::query_as!(
        Invitation,
        r#"SELECT id, email::text AS "email!", status AS "status: InvitationStatus",
                  invited_at, accepted_at
           FROM invitations ORDER BY invited_at DESC, id DESC"#
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(invitations))
}

/// Revoke a pending Invitation.
///
/// Admin only. The email can be invited again afterwards.
#[utoipa::path(
    delete,
    path = "/invitations/{id}",
    tag = "invitations",
    params(("id" = Uuid, Path, description = "Invitation id")),
    responses(
        (status = 204, description = "Revoked"),
        (status = 404, description = "No pending Invitation with this id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn revoke(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!(
        "UPDATE invitations SET status = 'revoked' WHERE id = $1 AND status = 'pending'",
        id
    )
    .execute(&state.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Redeem the pending Invitation for `new.email`: mark it accepted, create the
/// User it lets in, and bind the two, all inside `tx`.
///
/// `None` when there is no pending Invitation for that email, or the User
/// could not be created (the email or Google identity is already taken). The
/// caller must then roll `tx` back so the Invitation stays pending.
pub async fn redeem(
    tx: &mut PgConnection,
    new: NewUser<'_>,
    now: OffsetDateTime,
) -> Result<Option<Uuid>, sqlx::Error> {
    let Some(invitation) = sqlx::query_scalar!(
        "UPDATE invitations SET status = 'accepted', accepted_at = $2
         WHERE email = $1 AND status = 'pending'
         RETURNING id",
        new.email,
        now,
    )
    .fetch_optional(&mut *tx)
    .await?
    else {
        return Ok(None);
    };
    let Some(user) = users::create(tx, new, now).await? else {
        return Ok(None);
    };
    sqlx::query!(
        "UPDATE invitations SET accepted_by = $2 WHERE id = $1",
        invitation,
        user
    )
    .execute(&mut *tx)
    .await?;
    Ok(Some(user))
}
