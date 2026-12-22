//! Libraries: the one collection of Library Items that belongs to a User,
//! `private` or `visible` to other logged-in Users.
//!
//! Every read of a Library goes through [`read`], which is the only place that
//! decides who may see what. Another User's private Library is simply absent
//! from its result, for Admins too, so the caller's 404 is the same as for a
//! Library that does not exist.

use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::{LibraryId, UserId},
    state::AppState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum Visibility {
    /// Only the owner can see it.
    Private,
    /// Every logged-in User can see it.
    Visible,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Owner {
    id: Uuid,
    /// Null until the owner has chosen one.
    display_name: Option<String>,
}

/// A Library's header: who owns it and who can see it.
#[derive(Serialize, ToSchema)]
pub(crate) struct Library {
    id: Uuid,
    owner: Owner,
    visibility: Visibility,
    /// Whether the requesting User owns this Library.
    is_own: bool,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

/// A Library as seen by another User: the header and its items.
#[derive(Serialize, ToSchema)]
pub(crate) struct LibraryView {
    library: Library,
    items: Vec<crate::items::LibraryItemView>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpdateLibrary {
    visibility: Visibility,
}

/// Which Libraries a read is after. Whatever the scope, the result only holds
/// Libraries the viewer may see.
pub(crate) enum Scope {
    /// The viewer's own Library.
    Own,
    /// One Library by id.
    One(LibraryId),
    /// Every visible Library, the viewer's own included.
    Directory,
}

/// The single read path for Libraries. `viewer` sees their own Library and
/// every `visible` one; role plays no part, so Admins get no extra access.
pub(crate) async fn read(
    db: &PgPool,
    viewer: UserId,
    scope: Scope,
) -> Result<Vec<Library>, ApiError> {
    let (id, own_only, visible_only) = match scope {
        Scope::Own => (None, true, false),
        Scope::One(id) => (Some(id.get()), false, false),
        Scope::Directory => (None, false, true),
    };
    let rows = sqlx::query!(
        r#"SELECT l.id, l.visibility AS "visibility: Visibility", l.created_at,
                  u.id AS owner_id, u.display_name::text AS display_name
           FROM libraries l
           JOIN users u ON u.id = l.user_id
           WHERE (l.user_id = $1 OR l.visibility = 'visible')
             AND ($2::uuid IS NULL OR l.id = $2)
             AND (NOT $3 OR l.user_id = $1)
             AND (NOT $4 OR l.visibility = 'visible')
           ORDER BY l.created_at, l.id"#,
        viewer.get(),
        id,
        own_only,
        visible_only,
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Library {
            id: r.id,
            owner: Owner {
                id: r.owner_id,
                display_name: r.display_name,
            },
            visibility: r.visibility,
            is_own: r.owner_id == viewer.get(),
            created_at: r.created_at,
        })
        .collect())
}

/// Give a new User their private Library; only [`crate::users::create`]
/// calls it, in the transaction that inserts the User.
pub(crate) async fn create_for(
    tx: &mut PgConnection,
    user_id: UserId,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO libraries (id, user_id, visibility, created_at)
         VALUES ($1, $2, 'private', $3)",
        LibraryId::new().get(),
        user_id.get(),
        now,
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Proof that the viewer may read a Library's items: only [`read_one`] hands
/// one out, after the visibility check. Anything that shows a Library's
/// contents to a viewer takes one, so it cannot skip the check.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ReadableLibrary(LibraryId);

impl ReadableLibrary {
    pub(crate) fn id(self) -> LibraryId {
        self.0
    }
}

/// One Library `viewer` may see, with the proof that they may read it; the
/// usual 404 otherwise.
pub(crate) async fn read_one(
    db: &PgPool,
    viewer: UserId,
    id: LibraryId,
) -> Result<(Library, ReadableLibrary), ApiError> {
    let library = one(db, viewer, Scope::One(id)).await?;
    Ok((library, ReadableLibrary(id)))
}

async fn one(db: &PgPool, viewer: UserId, scope: Scope) -> Result<Library, ApiError> {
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
    operation_id = "get_own_library",
    path = "/me/library",
    tag = "libraries",
    responses(
        (status = 200, description = "Your Library", body = Library),
    )
)]
pub(crate) async fn get_own(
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
    operation_id = "update_own_library",
    path = "/me/library",
    tag = "libraries",
    request_body = UpdateLibrary,
    responses(
        (status = 200, description = "Your Library with its new visibility", body = Library),
        (status = 422, description = "Unknown visibility", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn update_own(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<UpdateLibrary>,
) -> Result<Json<Library>, ApiError> {
    let done = sqlx::query!(
        "UPDATE libraries SET visibility = $2 WHERE user_id = $1",
        user.id.get(),
        input.visibility as Visibility,
    )
    .execute(&state.db)
    .await?;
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
    operation_id = "list_libraries",
    path = "/libraries",
    tag = "libraries",
    responses(
        (status = 200, description = "Visible Libraries, oldest first", body = Vec<Library>),
    )
)]
pub(crate) async fn directory(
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
    operation_id = "view_library",
    path = "/libraries/{id}",
    tag = "libraries",
    params(("id" = Uuid, Path, description = "Library id")),
    responses(
        (status = 200, description = "The Library and its items", body = LibraryView),
        (status = 404, description = "No such Library, or it is private and not yours", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn view(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LibraryId>,
) -> Result<Json<LibraryView>, ApiError> {
    let (library, readable) = read_one(&state.db, user.id, id).await?;
    let items = crate::items::view_items(&state.db, readable).await?;
    Ok(Json(LibraryView { library, items }))
}
