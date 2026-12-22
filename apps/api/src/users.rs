//! Users: who they are, how one comes to exist, and their display name.
//!
//! [`create`] is the only way a User is made: the row and its private
//! Library, in the caller's transaction. Sign-in decides *whether* someone may
//! join (`auth::signin`, `invitations::redeem`); this module decides *what*
//! joining means.

use std::fmt;

use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role},
    error::{self, ApiError, Problem},
    extract::Json,
    ids::UserId,
    libraries,
    state::AppState,
};

const MAX_NAME_CHARS: usize = 40;

/// Who is joining: a Google identity with a verified, lower-cased email.
pub struct NewUser<'a> {
    pub email: &'a str,
    pub google_sub: &'a str,
    pub google_name: Option<&'a str>,
    pub role: Role,
}

/// Written by hand: every field but the role is personal data.
impl fmt::Debug for NewUser<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewUser")
            .field("role", &self.role)
            .finish_non_exhaustive()
    }
}

/// Create a User and their private Library inside `tx`.
///
/// `None` when the email or the Google `sub` already belongs to a User (a
/// concurrent first login, or an address bound to another identity); nothing
/// is written then, and the caller decides what that means.
pub async fn create(
    tx: &mut PgConnection,
    new: NewUser<'_>,
    now: OffsetDateTime,
) -> Result<Option<UserId>, sqlx::Error> {
    let id = UserId::new();
    let inserted = sqlx::query!(
        "INSERT INTO users (id, email, google_sub, google_name, role, created_at)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT DO NOTHING",
        id.get(),
        new.email,
        new.google_sub,
        new.google_name,
        new.role as Role,
        now,
    )
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Ok(None);
    }
    libraries::create_for(tx, id, now).await?;
    Ok(Some(id))
}

/// The User bound to a Google identity. Email plays no part: it can change.
pub async fn by_google_sub(db: &PgPool, sub: &str) -> Result<Option<UserId>, sqlx::Error> {
    let id = sqlx::query_scalar!("SELECT id FROM users WHERE google_sub = $1", sub)
        .fetch_optional(db)
        .await?;
    Ok(id.map(UserId::from))
}

#[derive(Serialize, ToSchema)]
pub struct Me {
    id: Uuid,
    email: String,
    /// Chosen by the User; null until they pick one.
    display_name: Option<String>,
    /// The name on the Google account, offered as the display-name choice.
    google_name: Option<String>,
    role: Role,
}

/// Written by hand: the email and the names are personal data.
impl fmt::Debug for Me {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Me")
            .field("id", &self.id)
            .field("role", &self.role)
            .finish_non_exhaustive()
    }
}

/// The signed-in User.
///
/// Works with the session cookie or a bearer token.
#[utoipa::path(
    get,
    operation_id = "get_me",
    path = "/me",
    tag = "auth",
    responses(
        (status = 200, description = "The signed-in User", body = Me),
    )
)]
pub async fn me(user: AuthUser, State(state): State<AppState>) -> Result<Json<Me>, ApiError> {
    let row = sqlx::query!(
        r#"SELECT email::text AS "email!", display_name::text AS display_name, google_name
           FROM users WHERE id = $1"#,
        user.id.get()
    )
    .fetch_one(&state.db)
    .await?;
    Ok(Json(Me {
        id: user.id.get(),
        email: row.email,
        display_name: row.display_name,
        google_name: row.google_name,
        role: user.role,
    }))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateMe {
    /// 1 to 40 characters, unique case-insensitively among Users.
    display_name: String,
}

/// Written by hand: a display name is personal data.
impl fmt::Debug for UpdateMe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UpdateMe").finish_non_exhaustive()
    }
}

/// Choose or change your display name.
///
/// Never assigned automatically: Users pick one after first login (the Google
/// name is offered as `google_name`). Another User's name, compared
/// case-insensitively, is a conflict.
#[utoipa::path(
    patch,
    path = "/me",
    tag = "auth",
    request_body = UpdateMe,
    responses(
        (status = 200, description = "The signed-in User with the new name", body = Me),
        (status = 409, description = "Another User already has this name", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Empty, too long or containing control characters", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update_me(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<UpdateMe>,
) -> Result<Json<Me>, ApiError> {
    let name = input.display_name.trim();
    if name.is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        return Err(ApiError::Validation(format!(
            "display_name must be 1 to {MAX_NAME_CHARS} characters, without control characters"
        )));
    }
    sqlx::query!(
        "UPDATE users SET display_name = $1 WHERE id = $2",
        name,
        user.id.get()
    )
    .execute(&state.db)
    .await
    .map_err(error::taken(
        "users_display_name_key",
        "this display name is taken",
    ))?;
    me(user, State(state)).await
}

#[cfg(test)]
mod debug_tests {
    use super::*;

    #[test]
    fn debug_output_holds_no_personal_data() {
        let new = NewUser {
            email: "ada@example.com",
            google_sub: "sub-12345",
            google_name: Some("Ada Lovelace"),
            role: Role::Member,
        };
        let me = Me {
            id: Uuid::nil(),
            email: "ada@example.com".into(),
            display_name: Some("Countess".into()),
            google_name: Some("Ada Lovelace".into()),
            role: Role::Member,
        };
        let update = UpdateMe {
            display_name: "Countess".into(),
        };
        let printed = format!("{new:?} {me:?} {update:?}");
        for secret in ["ada@", "sub-12345", "Ada", "Countess"] {
            assert!(!printed.contains(secret), "{printed}");
        }
    }
}
