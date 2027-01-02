//! Users: who they are, how one comes to exist, their display name and their
//! language.
//!
//! [`create`] is the only way a User is made: the row and its
//! Library, in the caller's transaction. Sign-in decides *whether* someone may
//! join (`auth::signin`, `invitations::redeem`); this module decides *what*
//! joining means. `remove` is the only way one goes.

use std::fmt;

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AdminUser, AuthUser, Role},
    error::{self, ApiError, Problem},
    extract::{Json, Patch, Path},
    ids::UserId,
    language::Language,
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

/// Create a User and their Library inside `tx`.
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

/// What a verified Google identity is to Shelf.
pub(crate) enum Recognised {
    User(UserId),
    /// Theirs, but an Admin disabled them.
    Disabled,
    Nobody,
}

/// The User bound to a Google identity, by its `sub`. Email counts only for a
/// User an Admin moved to another account: the first identity carrying their
/// `email` becomes theirs, unless they are disabled.
///
/// The User stays locked until `tx` ends, so that no Admin disables or moves
/// them while a Session is being started.
pub(crate) async fn recognise(
    tx: &mut PgConnection,
    sub: &str,
    email: Option<&str>,
    google_name: Option<&str>,
) -> Result<Recognised, sqlx::Error> {
    let Some(user) = sqlx::query!(
        r#"SELECT id, disabled_at IS NOT NULL AS "disabled!", google_sub IS NULL AS "awaiting!"
           FROM users
           WHERE google_sub = $1 OR (google_sub IS NULL AND email = $2)
           ORDER BY google_sub IS NULL
           LIMIT 1
           FOR NO KEY UPDATE"#,
        sub,
        email as Option<&str>,
    )
    .fetch_optional(&mut *tx)
    .await?
    else {
        return Ok(Recognised::Nobody);
    };
    if user.disabled {
        return Ok(Recognised::Disabled);
    }
    if user.awaiting {
        sqlx::query!(
            "UPDATE users SET google_sub = $2, google_name = $3 WHERE id = $1",
            user.id,
            sub,
            google_name,
        )
        .execute(&mut *tx)
        .await?;
    }
    Ok(Recognised::User(user.id.into()))
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Me {
    id: Uuid,
    email: String,
    /// Chosen by the User; null until they pick one.
    display_name: Option<String>,
    /// The name on the Google account, offered as the display-name choice.
    google_name: Option<String>,
    role: Role,
    /// Whether they may create Book clubs. Every Admin may.
    organiser: bool,
    /// What Shelf writes to them in; French until they choose.
    language: Language,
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
pub(crate) async fn me(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Me>, ApiError> {
    let mut conn = state.db.acquire().await?;
    Ok(Json(read_me(&mut conn, &user).await?))
}

async fn read_me(conn: &mut PgConnection, user: &AuthUser) -> Result<Me, ApiError> {
    let row = sqlx::query!(
        r#"SELECT email::text AS "email!", display_name::text AS display_name, google_name,
                  language AS "language: Language",
                  (organiser OR role = 'admin') AS "organiser!"
           FROM users WHERE id = $1"#,
        user.id.get()
    )
    .fetch_optional(conn)
    .await?
    // Deleted since authentication: their Session went with them.
    .ok_or(ApiError::Unauthenticated)?;
    Ok(Me {
        organiser: row.organiser,
        id: user.id.get(),
        email: row.email,
        display_name: row.display_name,
        google_name: row.google_name,
        role: user.role,
        language: row.language,
    })
}

/// At least one of the two; an absent field keeps what is there.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpdateMe {
    /// 1 to 40 characters, unique case-insensitively among Users.
    #[serde(default)]
    #[schema(value_type = Option<String>, nullable = false)]
    display_name: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<Language>, nullable = false)]
    language: Patch<Language>,
}

/// Change your display name, your language or both.
///
/// A display name is never assigned automatically: Users pick one after first
/// login (the Google name is offered as `google_name`). Another User's name,
/// compared case-insensitively, is a conflict, and then nothing changes.
#[utoipa::path(
    patch,
    path = "/me",
    tag = "auth",
    request_body = UpdateMe,
    responses(
        (status = 200, description = "The signed-in User with the changes", body = Me),
        (status = 409, description = "Another User already has this name", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Neither field, `null`, an unknown language, or a name that is empty, too long or containing control characters", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn update_me(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<UpdateMe>,
) -> Result<Json<Me>, ApiError> {
    let name = input.display_name.required("display_name")?;
    let language = input.language.required("language")?;
    if name.is_none() && language.is_none() {
        return Err(ApiError::Validation(
            "display_name or language is required".into(),
        ));
    }
    let name = name.as_deref().map(str::trim);
    if let Some(name) = name
        && (name.is_empty()
            || name.chars().count() > MAX_NAME_CHARS
            || name.chars().any(char::is_control))
    {
        return Err(ApiError::Validation(format!(
            "display_name must be 1 to {MAX_NAME_CHARS} characters, without control characters"
        )));
    }
    // One statement: a taken name leaves the language as it was too.
    let mut tx = state.db.begin().await?;
    sqlx::query!(
        "UPDATE users
         SET display_name = COALESCE($1::text, display_name), language = COALESCE($2, language)
         WHERE id = $3",
        name,
        language as Option<Language>,
        user.id.get()
    )
    .execute(&mut *tx)
    .await
    .map_err(error::taken(
        "users_display_name_key",
        "this display name is taken",
    ))?;
    let me = read_me(&mut tx, &user).await?;
    tx.commit().await?;
    Ok(Json(me))
}

/// A User as an Admin sees one.
#[derive(Serialize, ToSchema)]
pub(crate) struct UserSummary {
    id: Uuid,
    email: String,
    /// Null until they pick one.
    display_name: Option<String>,
    role: Role,
    /// Whether they may create Book clubs. Every Admin may.
    organiser: bool,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    /// An Admin locked them out.
    disabled: bool,
    /// An Admin changed their email, and they have not signed in since.
    awaiting_sign_in: bool,
}

/// List every User, oldest first.
///
/// Admin only.
#[utoipa::path(
    get,
    operation_id = "list_users",
    path = "/users",
    tag = "users",
    responses(
        (status = 200, description = "All Users, oldest first", body = Vec<UserSummary>),
    )
)]
pub(crate) async fn list(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<UserSummary>>, ApiError> {
    let users = sqlx::query_as!(
        UserSummary,
        r#"SELECT id, email::text AS "email!", display_name::text AS display_name,
                  role AS "role: Role", created_at,
                  (organiser OR role = 'admin') AS "organiser!",
                  disabled_at IS NOT NULL AS "disabled!",
                  google_sub IS NULL AS "awaiting_sign_in!"
           FROM users ORDER BY created_at, id"#
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(users))
}

/// A User as any other User may see them: enough to name them.
#[derive(Serialize, ToSchema)]
pub(crate) struct UserName {
    pub(crate) id: Uuid,
    pub(crate) display_name: String,
}

/// `viewer` and their Circle, those with a display name, sorted by it.
pub(crate) async fn names(db: &sqlx::PgPool, viewer: UserId) -> Result<Vec<UserName>, sqlx::Error> {
    // citext: sorted without regard to case.
    sqlx::query_as!(
        UserName,
        r#"SELECT u.id, u.display_name::text AS "display_name!"
           FROM users u
           WHERE u.display_name IS NOT NULL AND in_circle($1, u.id)
           ORDER BY u.display_name, u.id"#,
        viewer.get(),
    )
    .fetch_all(db)
    .await
}

/// The User a typed name means: the one of that whole display name, whatever
/// its case, else the only one whose name it is by `typeahead`'s rule, accents
/// aside. None when that rule leaves nothing of it, or fits several.
pub(crate) async fn named(
    db: &sqlx::PgPool,
    viewer: UserId,
    typed: &str,
) -> Result<Option<UserId>, sqlx::Error> {
    let found = sqlx::query!(
        r#"SELECT u.id, lower(u.display_name::text) = lower($1) AS "exact!"
           FROM users u
           WHERE in_circle($2, u.id)
             AND (lower(u.display_name::text) = lower($1)
                  OR (match_key($1) <> '' AND match_key(u.display_name::text) = match_key($1)))
           ORDER BY 2 DESC
           LIMIT 2"#,
        typed,
        viewer.get(),
    )
    .fetch_all(db)
    .await?;
    Ok(match found.as_slice() {
        [one] => Some(one.id),
        [first, second] if first.exact && !second.exact => Some(first.id),
        _ => None,
    }
    .map(UserId::from))
}

/// List the Users who can be named.
///
/// You and your Circle, those with a display name, sorted by name.
#[utoipa::path(
    get,
    operation_id = "list_user_names",
    path = "/users/names",
    tag = "users",
    responses(
        (status = 200, description = "Each User's id and display name, sorted by name", body = Vec<UserName>),
    )
)]
pub(crate) async fn list_names(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<UserName>>, ApiError> {
    Ok(Json(names(&state.db, user.id).await?))
}

/// Remove a User.
///
/// Admin only, and Admins cannot be removed. Their Sessions, Library, Readings,
/// Quotes, Reading goals, Meeting Answers and Tag Suggestions are deleted and
/// their Invitation is revoked; Editions, those they typed in included, and the
/// Meetings they announced stay. A Loan another User made to them stays, naming
/// them by their last display name. It cannot be undone. A User who wrote Blog
/// Posts (an Admin since demoted) is kept until those are deleted.
#[utoipa::path(
    delete,
    operation_id = "remove_user",
    path = "/users/{id}",
    tag = "users",
    params(("id" = Uuid, Path, description = "User id")),
    responses(
        (status = 204, description = "Removed"),
        (status = 404, description = "No User with this id", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "They wrote Blog Posts (`user_has_blog_posts`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn remove(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    let user = sqlx::query!(
        r#"SELECT email::text AS "email!", role AS "role: Role"
           FROM users WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    if matches!(user.role, Role::Admin) {
        return Err(ApiError::Forbidden);
    }
    // Before the delete, which empties `accepted_by`. The CHECK ties
    // `accepted_at` to the `accepted` status.
    sqlx::query!(
        "UPDATE invitations SET status = 'revoked', accepted_at = NULL
         WHERE (accepted_by = $1 OR email = $2) AND status <> 'revoked'",
        id,
        &user.email,
    )
    .execute(&mut *tx)
    .await?;
    // Everything else they own goes with the row (ON DELETE CASCADE).
    // Meetings only forget who announced them (ON DELETE SET NULL). Blog Posts
    // do not go: their foreign key refuses.
    sqlx::query!("DELETE FROM users WHERE id = $1", id)
        .execute(&mut *tx)
        .await
        .map_err(error::on_constraint(
            "blog_posts_author_id_fkey",
            ApiError::USER_HAS_BLOG_POSTS,
        ))?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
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
        let printed = format!("{new:?}");
        for secret in ["ada@", "sub-12345", "Ada"] {
            assert!(!printed.contains(secret), "{printed}");
        }
    }
}

#[cfg(test)]
mod me_tests {
    use std::sync::Arc;

    use sqlx::PgPool;

    use super::*;
    use crate::{clock::Clock, config::Config, db};

    /// Authentication and the handler are two reads, so the User can go in
    /// between. Over HTTP their Session goes too, and authentication refuses
    /// first: the handler has to be called directly.
    #[sqlx::test(migrator = "db::MIGRATOR")]
    async fn a_user_deleted_mid_request_is_unauthenticated(pool: PgPool) {
        // Only what has no default.
        let config = Config::from_lookup(&|name| {
            let value = match name {
                "DATABASE_URL" => "postgres://unused@localhost/unused",
                "PUBLIC_API_URL" | "WEB_ORIGIN" => "http://localhost",
                "ADMIN_EMAILS" | "OPEN_LIBRARY_CONTACT_EMAIL" => "admin@example.com",
                "GOOGLE_CLIENT_ID"
                | "GOOGLE_CLIENT_SECRET"
                | "GOOGLE_MOBILE_AUD"
                | "GOOGLE_BOOKS_API_KEY" => "unused",
                _ => return None,
            };
            Some(value.to_string())
        })
        .unwrap();
        let state = AppState::new(Arc::new(config), pool, Clock::real());
        let gone = AuthUser {
            id: UserId::new(),
            role: Role::Member,
            session_id: Uuid::now_v7(),
        };

        let refused = me(gone, State(state)).await;

        assert!(matches!(refused, Err(ApiError::Unauthenticated)));
    }
}
