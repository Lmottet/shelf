//! A Post's images: the upload an Admin's browser makes straight to storage,
//! the check that records it, how the Poster and the images are shown, and
//! when they are removed. [`crate::storage`] does the talking; this is the only
//! place that says what an image of a Post is.
//! A stored body names them by the tokens of [`super::tokens`].

use crate::error::log_failure;
use std::{
    collections::{BTreeMap, HashMap},
    time::Duration,
};

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::OffsetDateTime;
use tracing::Instrument as _;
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

use super::tokens::{TOKEN, TYPES, tokens_to_urls, urls_to_tokens};

/// The database's CHECK says the same.
const MAX_BYTES: u64 = crate::limits::IMAGE_BYTES;
const MAX_ALT_CHARS: usize = crate::limits::IMAGE_ALT_CHARS;
const UPLOAD_TTL: Duration = Duration::from_mins(10);
/// How old an upload never confirmed, or an object no image names, is before a
/// save may remove it, so that an upload still on its way survives.
const GRACE: time::Duration = time::Duration::HOUR;
/// How long an image stays once nothing in its Post uses it, so that it can be
/// put back, and a page read from a cache still finds it.
const UNUSED_KEPT: time::Duration = time::Duration::days(30);
/// How long a save spends sweeping: the next one carries on.
const SWEEP_BUDGET: Duration = Duration::from_secs(8);

/// A Post's headline image, as readers get it.
#[derive(Serialize, ToSchema)]
pub(crate) struct Poster {
    url: String,
    alt: String,
}

/// The Poster as it is stored.
#[derive(Clone, PartialEq)]
pub(super) struct StoredPoster {
    pub(super) image_id: Uuid,
    pub(super) alt: String,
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
    /// The choice as it is stored.
    pub(super) fn checked(self) -> Result<StoredPoster, ApiError> {
        let alt = text::typed(&self.alt, MAX_ALT_CHARS).ok_or_else(|| {
            ApiError::Validation(format!("alt must be 1 to {MAX_ALT_CHARS} characters"))
        })?;
        Ok(StoredPoster {
            image_id: self.image_id,
            alt,
        })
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

/// The Poster of each of these Posts; one without has no entry, and there is
/// none without storage to serve it from.
pub(super) async fn posters(
    db: &mut sqlx::PgConnection,
    storage: Option<&Storage>,
    posts: &[Uuid],
) -> Result<HashMap<Uuid, Poster>, ApiError> {
    let Some(storage) = storage else {
        return Ok(HashMap::new());
    };
    // The database's CHECK keeps an alt text with every Poster.
    let rows = sqlx::query!(
        r#"SELECT p.id, i.object_key, p.poster_alt AS "alt!"
           FROM blog_posts p JOIN blog_images i ON i.id = p.poster_image_id
           WHERE p.id = ANY($1)"#,
        posts,
    )
    .fetch_all(&mut *db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let url = storage.public_url(&row.object_key);
            (row.id, Poster { url, alt: row.alt })
        })
        .collect())
}

/// The images of each of these Posts, oldest first.
pub(super) async fn of_posts(
    db: &mut sqlx::PgConnection,
    storage: Option<&Storage>,
    posts: &[Uuid],
) -> Result<HashMap<Uuid, Vec<BlogImage>>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT post_id, id, object_key, confirmed_at IS NOT NULL AS "confirmed!"
           FROM blog_images WHERE post_id = ANY($1) ORDER BY id"#,
        posts,
    )
    .fetch_all(&mut *db)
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
        detail: "the Poster must be a confirmed image of this Post".into(),
    })?;
    Ok(())
}

/// The start of every key of this Post's images.
fn prefix(post: BlogPostId) -> String {
    format!("blog/{post}/")
}

/// The body as readers get it: each token as the image's URL. Without storage
/// there is none to give, and the tokens stay.
pub(super) fn with_urls(storage: Option<&Storage>, post: BlogPostId, body: String) -> String {
    match storage {
        Some(storage) if body.contains(TOKEN) => {
            tokens_to_urls(&body, &storage.public_url(&prefix(post)))
        }
        _ => body,
    }
}

/// The names (`<image id>.<ext>`) of the Post's images that can be used.
pub(super) async fn confirmed_names(
    tx: &mut PgConnection,
    post: BlogPostId,
) -> Result<Vec<String>, ApiError> {
    let names = sqlx::query_scalar!(
        r#"SELECT split_part(object_key, '/', 3) AS "name!" FROM blog_images
           WHERE post_id = $1 AND confirmed_at IS NOT NULL"#,
        post.get(),
    )
    .fetch_all(tx)
    .await?;
    Ok(names)
}

/// The body as it is stored: each Markdown image naming one of `names` under
/// the current base URL gets its token. Anything else stays as typed.
pub(super) fn with_tokens(
    storage: Option<&Storage>,
    post: BlogPostId,
    names: &[String],
    body: &str,
) -> String {
    match storage {
        Some(storage) => urls_to_tokens(body, &storage.public_url(&prefix(post)), names),
        None => body.to_string(),
    }
}

/// [`sweep`] on its own, so that the save it follows does not wait for storage.
pub(super) fn sweep_later(state: &AppState, post: BlogPostId) {
    let owned = state.clone();
    state.spawn(
        "blog image sweep",
        async move { sweep(&owned, post).await }.instrument(tracing::Span::current()),
    );
}

/// Remove the images the Post has not used for [`UNUSED_KEPT`], and, once older
/// than [`GRACE`], its uploads never confirmed and the objects under its prefix
/// that no image of it names. A save has already happened: a failure is only
/// logged, and the next save tries again.
async fn sweep(state: &AppState, post: BlogPostId) {
    let Some(storage) = state.storage.as_deref() else {
        return;
    };
    let swept = tokio::time::timeout(SWEEP_BUDGET, try_sweep(state, storage, post)).await;
    // What storage says of a failure holds no signed URL and none of its bodies.
    match swept {
        Ok(Ok(())) => {}
        Ok(Err(e)) => log_failure!(&e, post_id = %post, "the blog image sweep failed"),
        Err(_) => tracing::warn!(post_id = %post, "the blog image sweep ran out of time"),
    }
}

async fn try_sweep(state: &AppState, storage: &Storage, post: BlogPostId) -> Result<(), ApiError> {
    let now = state.clock.now();
    let before = now - GRACE;
    // Rows go first, under the Post's lock, so no save can start using one.
    // An object that then stays is one without a row.
    let mut tx = state.db.begin().await?;
    sqlx::query!(
        "SELECT id FROM blog_posts WHERE id = $1 FOR UPDATE",
        post.get()
    )
    .fetch_optional(&mut *tx)
    .await?;
    // The body uses an image by its token, or by a link to it: both hold its id.
    sqlx::query!(
        "UPDATE blog_images i
         SET unused_since = CASE
                 WHEN p.poster_image_id IS NOT DISTINCT FROM i.id OR strpos(p.body, i.id::text) > 0
                     THEN NULL
                 ELSE COALESCE(i.unused_since, $2)
             END
         FROM blog_posts p
         WHERE p.id = $1 AND i.post_id = p.id AND i.confirmed_at IS NOT NULL",
        post.get(),
        now,
    )
    .execute(&mut *tx)
    .await?;
    let unused = sqlx::query_scalar!(
        "DELETE FROM blog_images
         WHERE post_id = $1
           AND ((confirmed_at IS NULL AND created_at < $2) OR unused_since < $3)
         RETURNING object_key",
        post.get(),
        before,
        now - UNUSED_KEPT,
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    // No connection is held while storage answers.
    for key in unused {
        storage.delete(&key, state.clock.now()).await?;
    }
    // Listed before the rows are read: an upload has its row before its object.
    let listed = storage.list(&prefix(post), state.clock.now()).await?;
    let known = sqlx::query_scalar!(
        "SELECT object_key FROM blog_images WHERE post_id = $1",
        post.get(),
    )
    .fetch_all(&state.db)
    .await?;
    for object in listed {
        if known.contains(&object.key) {
            continue;
        }
        let modified = object
            .last_modified
            .ok_or_else(|| ApiError::StorageFailed("LIST: no readable LastModified".into()))?;
        if modified < before {
            storage.delete(&object.key, state.clock.now()).await?;
        }
    }
    Ok(())
}

/// Remove every object of a Post that is being deleted, uploads that were never
/// confirmed included.
pub(super) async fn remove_all(
    state: &AppState,
    storage: &Storage,
    post: BlogPostId,
) -> Result<(), ApiError> {
    for object in storage.list(&prefix(post), state.clock.now()).await? {
        storage.delete(&object.key, state.clock.now()).await?;
    }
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
            detail: "an image is a PNG, a JPEG or a WebP".into(),
        })?;
    let bytes = u64::try_from(input.bytes)
        .ok()
        .filter(|b| (1..=MAX_BYTES).contains(b))
        .ok_or(ApiError::Refused {
            code: ProblemCode::ImageSize,
            detail: "an image is at most 5 MiB".into(),
        })?;
    let id = BlogImageId::new();
    let key = format!("{}{id}.{extension}", prefix(post));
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

/// The width and height in pixels of a file that is of this type.
fn dimensions(file: &[u8], content_type: &str) -> Option<(i32, i32)> {
    let found = match imagesize::image_type(file).ok()? {
        imagesize::ImageType::Png => "image/png",
        imagesize::ImageType::Jpeg => "image/jpeg",
        imagesize::ImageType::Webp => "image/webp",
        _ => return None,
    };
    if found != content_type {
        return None;
    }
    let size = imagesize::blob_size(file).ok()?;
    Some((
        i32::try_from(size.width).ok()?,
        i32::try_from(size.height).ok()?,
    ))
}

/// An image that can now be used.
#[derive(Serialize, ToSchema)]
pub(crate) struct ConfirmedBlogImage {
    image_id: Uuid,
    url: String,
}

/// Confirm an image upload.
///
/// Checks that storage holds what was announced, and that the file is an image
/// of that type. Anything else is removed, and its upload with it.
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
            detail: "nothing has been uploaded for this image".into(),
        })?;
    // Within the cap, since what was declared is.
    let announced = object.content_type == row.content_type
        && i64::try_from(object.bytes) == Ok(row.declared_bytes);
    // Its type is only what the upload claimed: the file itself is read.
    let size = if announced {
        let file = storage.get(&row.object_key, state.clock.now()).await?;
        dimensions(&file, &row.content_type)
    } else {
        None
    };
    let Some((width, height)) = size else {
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
            detail: "the uploaded file is not of the announced type and size".into(),
        });
    };
    let kept = sqlx::query!(
        "UPDATE blog_images
         SET confirmed_at = COALESCE(confirmed_at, $2), width = $3, height = $4
         WHERE id = $1",
        image.get(),
        state.clock.now(),
        width,
        height,
    )
    .execute(&state.db)
    .await?;
    if kept.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(done))
}
