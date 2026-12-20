//! Invitations: an email an Admin has allowed to join. Admins create and
//! revoke them; redeeming one happens at first login (`auth::signin`).

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AdminUser, sessions::internal},
    error::ApiError,
    openapi::Problem,
    state::AppState,
};

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum InvitationStatus {
    Pending,
    Accepted,
    Revoked,
}

impl InvitationStatus {
    fn parse(s: &str) -> Result<Self, ApiError> {
        match s {
            "pending" => Ok(Self::Pending),
            "accepted" => Ok(Self::Accepted),
            "revoked" => Ok(Self::Revoked),
            other => Err(ApiError::Internal(format!("invitation status {other:?}"))),
        }
    }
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
    security(("bearer" = []), ("cookie" = [])),
    request_body = NewInvitation,
    responses(
        (status = 201, description = "The new pending Invitation", body = Invitation),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Not an Admin", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "A pending Invitation or a User with this email exists", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Not an email address", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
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
    let row = sqlx::query!(
        r#"INSERT INTO invitations (id, email, status, invited_at, invited_by)
           SELECT $1, $2, 'pending', $3, $4
           WHERE NOT EXISTS (SELECT 1 FROM users WHERE email = $2)
           ON CONFLICT DO NOTHING
           RETURNING id, email::text AS "email!", invited_at"#,
        Uuid::now_v7(),
        email,
        state.clock.now(),
        admin.id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?
    .ok_or_else(|| ApiError::Conflict("this email is already invited or has joined".into()))?;
    Ok((
        StatusCode::CREATED,
        Json(Invitation {
            id: row.id,
            email: row.email,
            status: InvitationStatus::Pending,
            invited_at: row.invited_at,
            accepted_at: None,
        }),
    ))
}

/// List every Invitation, newest first.
///
/// Admin only. Includes accepted and revoked ones.
#[utoipa::path(
    get,
    path = "/invitations",
    tag = "invitations",
    security(("bearer" = []), ("cookie" = [])),
    responses(
        (status = 200, description = "All Invitations, newest first", body = Vec<Invitation>),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Not an Admin", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Invitation>>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT id, email::text AS "email!", status, invited_at, accepted_at
           FROM invitations ORDER BY invited_at DESC, id DESC"#
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;
    rows.into_iter()
        .map(|r| {
            Ok(Invitation {
                id: r.id,
                email: r.email,
                status: InvitationStatus::parse(&r.status)?,
                invited_at: r.invited_at,
                accepted_at: r.accepted_at,
            })
        })
        .collect::<Result<_, ApiError>>()
        .map(Json)
}

/// Revoke a pending Invitation.
///
/// Admin only. The email can be invited again afterwards.
#[utoipa::path(
    delete,
    path = "/invitations/{id}",
    tag = "invitations",
    security(("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Invitation id")),
    responses(
        (status = 204, description = "Revoked"),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Not an Admin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No pending Invitation with this id", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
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
    .await
    .map_err(internal)?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
