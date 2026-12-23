//! A Post's images: the upload an Admin's browser makes straight to storage,
//! the check that records it, how the Poster and the images are shown, and
//! when they are removed. [`crate::storage`] does the talking; this is the only
//! place that says what an image of a Post is.
//!
//! A body never holds where an image is served from, which changes with the
//! image domain: it is stored with a token and read back with a URL.

use std::{
    collections::{BTreeMap, HashMap},
    ops::Range,
    time::Duration,
};

use axum::{extract::State, http::StatusCode};
use pulldown_cmark::{Event, LinkType, Parser, Tag, TagEnd};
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

use super::excerpt;

/// The database's CHECK says the same.
const MAX_BYTES: u64 = 5 * 1024 * 1024;
const MAX_ALT_CHARS: usize = 300;
const UPLOAD_TTL: Duration = Duration::from_mins(10);
/// How an image of the Post is written in its stored body, before the name of
/// its object.
const TOKEN: &str = "shelf-image:";
/// How old an image is before a save may remove it, so that an upload survives
/// until the body names it.
const GRACE: time::Duration = time::Duration::HOUR;
/// How long a save spends sweeping: the next one carries on.
const SWEEP_BUDGET: Duration = Duration::from_secs(8);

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

/// `folder` is the URL the Post's images are directly under.
fn urls_to_tokens(body: &str, folder: &str, names: &[String]) -> String {
    let name_of = |url: &str| {
        let name = url.strip_prefix(folder)?;
        names.iter().find(|n| *n == name)
    };
    let parser = Parser::new_ext(body, excerpt::OPTIONS);
    // Where each URL to replace is written.
    let mut found: Vec<(Range<usize>, String)> = Vec::new();
    let mut find = |within: Range<usize>, url: &str| {
        if let Some(name) = name_of(url)
            && let Some(at) = body[within.clone()].find(url)
        {
            let start = within.start + at;
            found.push((start..start + url.len(), format!("{TOKEN}{name}")));
        }
    };
    // The images open at this point: where each one's alt text ends so far.
    let mut open: Vec<(usize, String, LinkType, String)> = Vec::new();
    let mut events = parser.into_offset_iter();
    while let Some((event, range)) = events.next() {
        match event {
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                id,
                ..
            }) => open.push((
                range.start + 2,
                dest_url.into_string(),
                link_type,
                id.into_string(),
            )),
            Event::End(TagEnd::Image) => {
                let Some((alt_end, url, link_type, label)) = open.pop() else {
                    continue;
                };
                // An image in an alt text is part of that text.
                if let Some(outer) = open.last_mut() {
                    outer.0 = outer.0.max(range.end);
                }
                if link_type == LinkType::Inline {
                    find(alt_end..range.end, &url);
                } else if let Some(definition) = events.reference_definitions().get(&label) {
                    let span = definition.span.clone();
                    // Past the label, which may hold anything.
                    if let Some(colon) = body[span.clone()].find("]:") {
                        find(span.start + colon..span.end, &url);
                    }
                }
            }
            _ => {
                if let Some(image) = open.last_mut() {
                    image.0 = image.0.max(range.end);
                }
            }
        }
    }
    found.sort_by_key(|(at, _)| at.start);
    // One definition may serve several images.
    found.dedup_by_key(|(at, _)| at.start);
    let mut stored = body.to_string();
    for (at, token) in found.into_iter().rev() {
        stored.replace_range(at, &token);
    }
    stored
}

fn tokens_to_urls(body: &str, folder: &str) -> String {
    let mut pieces = body.split(TOKEN);
    let mut shown = pieces.next().unwrap_or_default().to_string();
    for piece in pieces {
        shown.push_str(if starts_with_name(piece) {
            folder
        } else {
            TOKEN
        });
        shown.push_str(piece);
    }
    shown
}

/// Whether `text` starts as `<image id>.<ext>`.
fn starts_with_name(text: &str) -> bool {
    let id = text.get(..36).is_some_and(|id| Uuid::try_parse(id).is_ok());
    id && TYPES.iter().any(|(_, extension)| {
        text[36..]
            .strip_prefix('.')
            .is_some_and(|rest| rest.starts_with(extension))
    })
}

/// Remove the images the Post no longer uses, and the objects under its prefix
/// that no image of it names, once older than [`GRACE`]. A save has already
/// happened: a failure is only logged, and the next save tries again.
pub(super) async fn sweep(state: &AppState, post: BlogPostId) {
    let Some(storage) = state.storage.as_deref() else {
        return;
    };
    let swept = tokio::time::timeout(SWEEP_BUDGET, try_sweep(state, storage, post)).await;
    if !matches!(swept, Ok(Ok(()))) {
        tracing::warn!(post_id = %post, "the blog image sweep failed");
    }
}

async fn try_sweep(state: &AppState, storage: &Storage, post: BlogPostId) -> Result<(), ApiError> {
    let before = state.clock.now() - GRACE;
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
    let unused = sqlx::query_scalar!(
        "DELETE FROM blog_images i USING blog_posts p
         WHERE p.id = $1 AND i.post_id = p.id AND i.created_at < $2
           AND (i.confirmed_at IS NULL
                OR (p.poster_image_id IS DISTINCT FROM i.id AND strpos(p.body, i.id::text) = 0))
         RETURNING i.object_key",
        post.get(),
        before,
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

#[cfg(test)]
mod tests {
    use super::{tokens_to_urls, urls_to_tokens};

    const FOLDER: &str = "https://img.example.test/blog/p/";
    const ONE: &str = "01890a5d-ac96-774b-bcce-b302099a8057.png";
    const TWO: &str = "01890a5d-ac96-774b-bcce-b302099a8058.webp";

    fn to_tokens(body: &str) -> String {
        urls_to_tokens(body, FOLDER, &[ONE.to_string(), TWO.to_string()])
    }

    #[test]
    fn markdown_images_become_tokens_and_back() {
        let url = format!("{FOLDER}{ONE}");
        let other = format!("{FOLDER}{TWO}");
        for (typed, stored) in [
            (
                format!("é ![a]({url}) b"),
                format!("é ![a](shelf-image:{ONE}) b"),
            ),
            (
                format!("![]( <{url}> \"{url}\")"),
                format!("![]( <shelf-image:{ONE}> \"{url}\")"),
            ),
            (
                format!("![{url}]({url})![y]({other})"),
                format!("![{url}](shelf-image:{ONE})![y](shelf-image:{TWO})"),
            ),
            (
                format!("[![a]({url})]({other})"),
                format!("[![a](shelf-image:{ONE})]({other})"),
            ),
            (
                format!("![x ![b]({other})]({url})"),
                format!("![x ![b](shelf-image:{TWO})](shelf-image:{ONE})"),
            ),
            (
                format!("![a][r] ![b][r]\n\n[r]: {url}\n"),
                format!("![a][r] ![b][r]\n\n[r]: shelf-image:{ONE}\n"),
            ),
        ] {
            assert_eq!(to_tokens(&typed), stored, "{typed}");
            assert_eq!(tokens_to_urls(&stored, FOLDER), typed, "{stored}");
        }
    }

    #[test]
    fn anything_else_stays_as_typed() {
        for typed in [
            format!("[lien]({FOLDER}{ONE}) et {FOLDER}{ONE}"),
            format!("`![a]({FOLDER}{ONE})`"),
            format!("![a]({FOLDER}{ONE}?w=1)"),
            format!("![a](https://img.example.test/blog/q/{ONE})"),
            format!("![a]({FOLDER}unconfirmed.png)"),
        ] {
            assert_eq!(to_tokens(&typed), typed);
        }
        for stored in ["shelf-image:", "shelf-image:x.png", "le mot shelf-image: é"] {
            assert_eq!(tokens_to_urls(stored, FOLDER), stored);
        }
    }
}
