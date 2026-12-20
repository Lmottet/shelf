//! Libraries: the one collection of Library Items that belongs to a User,
//! `private` or `visible` to other logged-in Users.
//!
//! Every read of a Library goes through [`read`], which is the only place that
//! decides who may see what. Another User's private Library is simply absent
//! from its result, for Admins too, so the caller's 404 is the same as for a
//! Library that does not exist.

use axum::{
    Json,
    extract::{Path, State},
};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, sessions::internal},
    error::ApiError,
    openapi::Problem,
    state::AppState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    /// Only the owner can see it.
    Private,
    /// Every logged-in User can see it.
    Visible,
}

impl Visibility {
    fn parse(s: &str) -> Result<Self, ApiError> {
        match s {
            "private" => Ok(Self::Private),
            "visible" => Ok(Self::Visible),
            other => Err(ApiError::Internal(format!("library visibility {other:?}"))),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Visible => "visible",
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct Owner {
    id: Uuid,
    /// Null until the owner has chosen one.
    display_name: Option<String>,
}

/// A Library's header: who owns it and who can see it.
#[derive(Serialize, ToSchema)]
pub struct Library {
    id: Uuid,
    owner: Owner,
    visibility: Visibility,
    /// Whether the requesting User owns this Library.
    is_own: bool,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

/// One Library Item as another User sees it: Edition metadata, ownership,
/// Reading status, rating and Tags, and never notes. Library Items do not
/// exist yet, so only the id is defined; the Library Items ticket adds the
/// rest here, and `tests/libraries.rs` asserts the shape never has notes.
#[derive(Serialize, ToSchema)]
pub struct LibraryItemView {
    id: Uuid,
}

/// A Library as seen by another User: the header and its items.
#[derive(Serialize, ToSchema)]
pub struct LibraryView {
    library: Library,
    items: Vec<LibraryItemView>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateLibrary {
    visibility: Visibility,
}

/// Which Libraries a read is after. Whatever the scope, the result only holds
/// Libraries the viewer may see.
pub enum Scope {
    /// The viewer's own Library.
    Own,
    /// One Library by id.
    One(Uuid),
    /// Every visible Library, the viewer's own included.
    Directory,
}

/// The single read path for Libraries. `viewer` sees their own Library and
/// every `visible` one; role plays no part, so Admins get no extra access.
pub async fn read(db: &PgPool, viewer: Uuid, scope: Scope) -> Result<Vec<Library>, ApiError> {
    let (id, own_only, visible_only) = match scope {
        Scope::Own => (None, true, false),
        Scope::One(id) => (Some(id), false, false),
        Scope::Directory => (None, false, true),
    };
    let rows = sqlx::query!(
        r#"SELECT l.id, l.visibility, l.created_at,
                  u.id AS owner_id, u.display_name::text AS display_name
           FROM libraries l
           JOIN users u ON u.id = l.user_id
           WHERE (l.user_id = $1 OR l.visibility = 'visible')
             AND ($2::uuid IS NULL OR l.id = $2)
             AND (NOT $3 OR l.user_id = $1)
             AND (NOT $4 OR l.visibility = 'visible')
           ORDER BY l.created_at, l.id"#,
        viewer,
        id,
        own_only,
        visible_only,
    )
    .fetch_all(db)
    .await
    .map_err(internal)?;
    rows.into_iter()
        .map(|r| {
            Ok(Library {
                id: r.id,
                owner: Owner {
                    id: r.owner_id,
                    display_name: r.display_name,
                },
                visibility: Visibility::parse(&r.visibility)?,
                is_own: r.owner_id == viewer,
                created_at: r.created_at,
            })
        })
        .collect()
}

/// Give a new User their private Library. Callers run it in the same
/// transaction as the User insert.
pub async fn create_for(
    tx: &mut PgConnection,
    user_id: Uuid,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO libraries (id, user_id, visibility, created_at)
         VALUES ($1, $2, 'private', $3)",
        Uuid::now_v7(),
        user_id,
        now,
    )
    .execute(tx)
    .await?;
    Ok(())
}

async fn one(db: &PgPool, viewer: Uuid, scope: Scope) -> Result<Library, ApiError> {
    read(db, viewer, scope)
        .await?
        .into_iter()
        .next()
        .ok_or(ApiError::NotFound)
}

/// Get your own Library.
///
/// Created at first login, private until you change it.
#[utoipa::path(
    get,
    path = "/me/library",
    tag = "libraries",
    security(("bearer" = []), ("cookie" = [])),
    responses(
        (status = 200, description = "Your Library", body = Library),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get_own(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Library>, ApiError> {
    Ok(Json(one(&state.db, user.id, Scope::Own).await?))
}

/// Make your Library private or visible.
///
/// Visible means every logged-in User can browse it; private means only you.
#[utoipa::path(
    patch,
    path = "/me/library",
    tag = "libraries",
    security(("bearer" = []), ("cookie" = [])),
    request_body = UpdateLibrary,
    responses(
        (status = 200, description = "Your Library with its new visibility", body = Library),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Unknown visibility", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update_own(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<UpdateLibrary>,
) -> Result<Json<Library>, ApiError> {
    let done = sqlx::query!(
        "UPDATE libraries SET visibility = $2 WHERE user_id = $1",
        user.id,
        input.visibility.as_str(),
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(one(&state.db, user.id, Scope::Own).await?))
}

/// List the visible Libraries.
///
/// Every Library whose owner made it visible, yours included when it is.
/// Private Libraries never appear.
#[utoipa::path(
    get,
    path = "/libraries",
    tag = "libraries",
    security(("bearer" = []), ("cookie" = [])),
    responses(
        (status = 200, description = "Visible Libraries, oldest first", body = Vec<Library>),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn directory(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Library>>, ApiError> {
    Ok(Json(read(&state.db, user.id, Scope::Directory).await?))
}

/// View a Library.
///
/// Read-only, never with notes. Another User's private Library, for Admins
/// too, answers 404 exactly like a Library that does not exist.
#[utoipa::path(
    get,
    path = "/libraries/{id}",
    tag = "libraries",
    security(("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Library id")),
    responses(
        (status = 200, description = "The Library and its items", body = LibraryView),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Library, or it is private and not yours", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn view(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<LibraryView>, ApiError> {
    let library = one(&state.db, user.id, Scope::One(id)).await?;
    Ok(Json(LibraryView {
        library,
        items: Vec::new(),
    }))
}
