//! A Post's images: the upload an Admin's browser makes straight to storage,
//! the check that records it, and how the Poster and the images are shown.
//! [`crate::storage`] does the talking; this is the only place that says what
//! an image of a Post is.

use std::{
    collections::{BTreeMap, HashMap},
    time::Duration,
};

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AdminUser,
    error::{ApiError, Problem, ProblemCode},
    extract::{Json, Path},
    ids::{BlogImageId, BlogPostId},
    state::AppState,
    storage::Storage,
    text,
};

/// The database's CHECK says the same.
const MAX_BYTES: u64 = 5 * 1024 * 1024;
const MAX_ALT_CHARS: usize = 300;
const UPLOAD_TTL: Duration = Duration::from_mins(10);

/// The content types taken, each with its key's extension.
const TYPES: [(&str, &str); 3] = [
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/webp", "webp"),
];

/// A Post's headline image, as readers get it.
#[derive(Serialize, ToSchema)]
pub(crate) struct Poster {
    url: String,
    alt: String,
}

/// Which image is the Poster, and what it shows.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PosterChoice {
    /// A confirmed image of this Post.
    pub(super) image_id: Uuid,
    /// Not blank, at most 300 characters.
    alt: String,
}

impl PosterChoice {
    /// The image and its alt text as they are stored.
    pub(super) fn checked(self) -> Result<(Uuid, String), ApiError> {
        let alt = text::typed(&self.alt, MAX_ALT_CHARS).ok_or_else(|| {
            ApiError::Validation(format!("alt must be 1 to {MAX_ALT_CHARS} characters"))
        })?;
        Ok((self.image_id, alt))
    }
}

/// An image of a Post, as Admins see it.
#[derive(Serialize, ToSchema)]
pub(crate) struct BlogImage {
    image_id: Uuid,
    /// Null when the server has no image storage.
    url: Option<String>,
    /// Uploaded and checked, so it can be used.
    confirmed: bool,
}

/// The Poster of a Post, from what its row and its image's say. `None` without
/// one, and when there is no storage to serve it from.
pub(super) fn poster(
    storage: Option<&Storage>,
    key: Option<String>,
    alt: Option<String>,
) -> Option<Poster> {
    Some(Poster {
        url: storage?.public_url(&key?),
        alt: alt?,
    })
}

/// The images of each of these Posts, oldest first.
pub(super) async fn of_posts(
    db: &PgPool,
    storage: Option<&Storage>,
    posts: &[Uuid],
) -> Result<HashMap<Uuid, Vec<BlogImage>>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT post_id, id, object_key, confirmed_at IS NOT NULL AS "confirmed!"
           FROM blog_images WHERE post_id = ANY($1) ORDER BY id"#,
        posts,
    )
    .fetch_all(db)
    .await?;
    let mut images: HashMap<Uuid, Vec<BlogImage>> = HashMap::new();
    for row in rows {
        images.entry(row.post_id).or_default().push(BlogImage {
            image_id: row.id,
            url: storage.map(|s| s.public_url(&row.object_key)),
            confirmed: row.confirmed,
        });
    }
    Ok(images)
}

/// Refuse a Poster that is not a confirmed image of this Post.
pub(super) async fn require_confirmed(
    tx: &mut PgConnection,
    post: BlogPostId,
    image: Uuid,
) -> Result<(), ApiError> {
    sqlx::query_scalar!(
        "SELECT id FROM blog_images
         WHERE id = $1 AND post_id = $2 AND confirmed_at IS NOT NULL",
        image,
        post.get(),
    )
    .fetch_optional(tx)
    .await?
    .ok_or(ApiError::Refused {
        code: ProblemCode::PosterImage,
        detail: "the Poster must be a confirmed image of this Post",
    })?;
    Ok(())
}

fn storage(state: &AppState) -> Result<&Storage, ApiError> {
    state.storage.as_deref().ok_or(ApiError::StorageUnavailable)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewBlogImage {
    /// `image/png`, `image/jpeg` or `image/webp`.
    content_type: String,
    /// The file's exact size, at most 5 MiB.
    bytes: i64,
}

/// Where to upload one image.
#[derive(Serialize, ToSchema)]
pub(crate) struct BlogImageUpload {
    image_id: Uuid,
    /// Send the file here with `PUT`.
    upload_url: String,
    /// The headers to send with it. The size, which a browser sets by itself,
    /// is signed too.
    headers: BTreeMap<String, String>,
    /// The URL takes nothing after this.
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

/// Start an image upload.
///
/// Answers a URL the browser uploads the file to, straight to storage. The
/// image counts once it is confirmed.
#[utoipa::path(
    post,
    operation_id = "sign_blog_image_upload",
    path = "/admin/blog/posts/{id}/images",
    tag = "blog",
    params(("id" = Uuid, Path, description = "Blog Post id")),
    request_body = NewBlogImage,
    responses(
        (status = 201, description = "Where to upload", body = BlogImageUpload),
        (status = 404, description = "No such Post", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Not a type taken (`image_type`), or not a size taken (`image_size`)", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "No image storage (`image_storage_unavailable`), too slow (`timeout`), or no database connection was free (`unavailable`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn sign(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(post): Path<BlogPostId>,
    Json(input): Json<NewBlogImage>,
) -> Result<(StatusCode, Json<BlogImageUpload>), ApiError> {
    let storage = storage(&state)?;
    let (content_type, extension) = TYPES
        .into_iter()
        .find(|(t, _)| *t == input.content_type)
        .ok_or(ApiError::Refused {
            code: ProblemCode::ImageType,
            detail: "an image is a PNG, a JPEG or a WebP",
        })?;
    let bytes = u64::try_from(input.bytes)
        .ok()
        .filter(|b| (1..=MAX_BYTES).contains(b))
        .ok_or(ApiError::Refused {
            code: ProblemCode::ImageSize,
            detail: "an image is at most 5 MiB",
        })?;
    let id = BlogImageId::new();
    let key = format!("blog/{post}/{id}.{extension}");
    // To the second, as a signature is dated.
    let now = state
        .clock
        .now()
        .replace_nanosecond(0)
        .map_err(anyhow::Error::new)?;
    let url = storage.presigned_put(&key, content_type, bytes, now, UPLOAD_TTL)?;
    let inserted = sqlx::query!(
        "INSERT INTO blog_images (id, post_id, object_key, content_type, declared_bytes, created_at)
         SELECT $1, p.id, $3, $4, $5, $6 FROM blog_posts p WHERE p.id = $2",
        id.get(),
        post.get(),
        key,
        content_type,
        input.bytes,
        now,
    )
    .execute(&state.db)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    let upload = BlogImageUpload {
        image_id: id.get(),
        upload_url: url.into(),
        headers: BTreeMap::from([("Content-Type".into(), content_type.into())]),
        expires_at: now + UPLOAD_TTL,
    };
    Ok((StatusCode::CREATED, Json(upload)))
}

/// An image that can now be used.
#[derive(Serialize, ToSchema)]
pub(crate) struct ConfirmedBlogImage {
    image_id: Uuid,
    url: String,
}

/// Confirm an image upload.
///
/// Checks that storage holds what was announced. An object of another type or
/// size is removed, and its upload with it.
#[utoipa::path(
    post,
    operation_id = "confirm_blog_image",
    path = "/admin/blog/posts/{id}/images/{image_id}/confirm",
    tag = "blog",
    params(
        ("id" = Uuid, Path, description = "Blog Post id"),
        ("image_id" = Uuid, Path, description = "Image id"),
    ),
    responses(
        (status = 200, description = "The image", body = ConfirmedBlogImage),
        (status = 404, description = "This Post has no such image", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Nothing was uploaded (`image_missing`), or not what was announced (`image_mismatch`)", body = Problem, content_type = "application/problem+json"),
        (status = 502, description = "Image storage failed (`image_storage_failed`)", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "No image storage (`image_storage_unavailable`), too slow (`timeout`), or no database connection was free (`unavailable`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn confirm(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path((post, image)): Path<(BlogPostId, BlogImageId)>,
) -> Result<Json<ConfirmedBlogImage>, ApiError> {
    let storage = storage(&state)?;
    let row = sqlx::query!(
        r#"SELECT object_key, content_type, declared_bytes,
                  confirmed_at IS NOT NULL AS "confirmed!"
           FROM blog_images WHERE id = $1 AND post_id = $2"#,
        image.get(),
        post.get(),
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let done = ConfirmedBlogImage {
        image_id: image.get(),
        url: storage.public_url(&row.object_key),
    };
    // Confirming again must never remove an image that may be in use.
    if row.confirmed {
        return Ok(Json(done));
    }
    // No connection is held while storage answers.
    let object = storage
        .head(&row.object_key, state.clock.now())
        .await?
        .ok_or(ApiError::Refused {
            code: ProblemCode::ImageMissing,
            detail: "nothing has been uploaded for this image",
        })?;
    // Within the cap, since what was declared is.
    let announced = object.content_type == row.content_type
        && i64::try_from(object.bytes) == Ok(row.declared_bytes);
    if !announced {
        // The object first: should that fail, the row still names it.
        storage.delete(&row.object_key, state.clock.now()).await?;
        sqlx::query!(
            "DELETE FROM blog_images WHERE id = $1 AND confirmed_at IS NULL",
            image.get(),
        )
        .execute(&state.db)
        .await?;
        return Err(ApiError::Refused {
            code: ProblemCode::ImageMismatch,
            detail: "the uploaded file is not of the announced type and size",
        });
    }
    let kept = sqlx::query!(
        "UPDATE blog_images SET confirmed_at = COALESCE(confirmed_at, $2) WHERE id = $1",
        image.get(),
        state.clock.now(),
    )
    .execute(&state.db)
    .await?;
    if kept.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(done))
}
