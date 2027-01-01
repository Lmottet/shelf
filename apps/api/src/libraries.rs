//! Libraries: the one collection of Library Items that belongs to a User.
//! A Library is read by its owner and their Circle (ADR 0019).

use axum::extract::State;
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    error::ApiError,
    extract::Json,
    ids::{LibraryId, UserId},
    state::AppState,
};

#[derive(Serialize, ToSchema)]
pub(crate) struct Owner {
    id: Uuid,
    /// Null until the owner has chosen one.
    display_name: Option<String>,
}

impl Owner {
    pub(crate) fn new(id: Uuid, display_name: Option<String>) -> Self {
        Self { id, display_name }
    }

    pub(crate) fn id(&self) -> UserId {
        UserId::from(self.id)
    }

    pub(crate) fn display_name(&self) -> Option<&str> {
        self.display_name.as_deref()
    }
}

/// A Library's header: who owns it.
#[derive(Serialize, ToSchema)]
pub(crate) struct Library {
    id: Uuid,
    owner: Owner,
    /// Whether the requesting User owns this Library.
    is_own: bool,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

impl Library {
    pub(crate) fn id(&self) -> LibraryId {
        LibraryId::from(self.id)
    }

    pub(crate) fn owner(&self) -> &Owner {
        &self.owner
    }

    pub(crate) fn is_own(&self) -> bool {
        self.is_own
    }

    pub(crate) fn owner_id(&self) -> UserId {
        UserId::from(self.owner.id)
    }
}

/// Which Libraries a read is after.
pub(crate) enum Scope {
    /// The viewer's own Library.
    Own,
    /// One Library by id.
    One(LibraryId),
    /// Every Library, the viewer's own included.
    Directory,
    /// One User's Library.
    Of(UserId),
}

/// The single read path for Libraries, and so the gate on them: only those of
/// `viewer` and their Circle are found (ADR 0019).
pub(crate) async fn read(
    db: &PgPool,
    viewer: UserId,
    scope: Scope,
) -> Result<Vec<Library>, ApiError> {
    let (id, owner) = match scope {
        Scope::Own => (None, Some(viewer)),
        Scope::One(id) => (Some(id.get()), None),
        Scope::Directory => (None, None),
        Scope::Of(owner) => (None, Some(owner)),
    };
    let rows = sqlx::query!(
        r#"SELECT l.id, l.created_at,
                  u.id AS owner_id, u.display_name::text AS display_name
           FROM libraries l
           JOIN users u ON u.id = l.user_id
           WHERE in_circle($3, u.id)
             AND ($1::uuid IS NULL OR l.id = $1)
             AND ($2::uuid IS NULL OR l.user_id = $2)
           ORDER BY l.created_at, l.id"#,
        id,
        owner.map(UserId::get),
        viewer.get(),
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Library {
            id: r.id,
            owner: Owner::new(r.owner_id, r.display_name),
            is_own: r.owner_id == viewer.get(),
            created_at: r.created_at,
        })
        .collect())
}

/// Give a new User their Library; only [`crate::users::create`] calls it, in
/// the transaction that inserts the User.
pub(crate) async fn create_for(
    tx: &mut PgConnection,
    user_id: UserId,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO libraries (id, user_id, created_at) VALUES ($1, $2, $3)",
        LibraryId::new().get(),
        user_id.get(),
        now,
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// One User's Library, or the usual 404.
pub(crate) async fn of_owner(
    db: &PgPool,
    viewer: UserId,
    owner: UserId,
) -> Result<Library, ApiError> {
    one(db, viewer, Scope::Of(owner)).await
}

/// One Library by id, or the usual 404.
pub(crate) async fn read_one(
    db: &PgPool,
    viewer: UserId,
    id: LibraryId,
) -> Result<Library, ApiError> {
    one(db, viewer, Scope::One(id)).await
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
/// Created at first login.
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

/// List the Libraries.
///
/// Yours, and those of your Circle.
#[utoipa::path(
    get,
    operation_id = "list_libraries",
    path = "/libraries",
    tag = "libraries",
    responses(
        (status = 200, description = "Those Libraries, oldest first", body = Vec<Library>),
    )
)]
pub(crate) async fn directory(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Library>>, ApiError> {
    Ok(Json(read(&state.db, user.id, Scope::Directory).await?))
}
