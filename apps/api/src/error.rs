//! One error type for every handler, rendered as RFC 9457 problem+json.

use std::{borrow::Cow, fmt};

use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;

tokio::task_local! {
    /// Request ID of the request currently being handled (set by middleware).
    pub static REQUEST_ID: String;
}

fn current_request_id() -> String {
    REQUEST_ID
        .try_with(Clone::clone)
        .unwrap_or_else(|_| "unknown".to_string())
}

/// How long a client is asked to wait when no database connection was free.
const POOL_RETRY_AFTER_SECS: u64 = 5;

/// Every `code` a Problem can carry. The contract publishes this list; clients
/// keep accepting codes they do not know, since older apps outlive it.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProblemCode {
    Validation,
    BadRequest,
    MalformedJson,
    UnsupportedMediaType,
    PayloadTooLarge,
    Unauthenticated,
    Forbidden,
    NotFound,
    MethodNotAllowed,
    /// The request took too long.
    Timeout,
    /// No database connection was free; see `Retry-After`.
    Unavailable,
    Conflict,
    /// Someone already accepted or rejected it.
    AlreadyDecided,
    /// An Edition still lists the Author.
    AuthorListed,
    /// The bot is still in the Guild.
    GuildJoined,
    /// The User or the Discord identity already has a Discord link.
    DiscordAlreadyLinked,
    /// The Discord bot has been disconnected for several minutes.
    BotDisconnected,
    /// The User wrote Blog Posts, which keep their byline.
    UserHasBlogPosts,
    /// An Admin disabled the User signing in.
    UserDisabled,
    /// Another User has this email.
    EmailOfUser,
    /// The email is kept for an Admin.
    EmailOfAdmin,
    /// The email has a pending Invitation.
    EmailInvited,
    /// A finished or abandoned Reading takes no new Progress entry.
    ReadingClosed,
    /// A position outside what the Edition and its unit allow.
    ProgressOutOfBounds,
    /// A Progress entry dated in the future or outside its Reading.
    EntryDateOutOfRange,
    /// A timer is already running; it is one at a time.
    SittingRunning,
    /// The timer was already stopped.
    SittingStopped,
    /// Two of a User's Sittings cannot cover the same time.
    SittingOverlap,
    /// A Sitting cannot be in the future.
    SittingInFuture,
    /// A Sitting cannot end before it starts.
    SittingBackwards,
    /// A Sitting lasts 24 hours at most.
    SittingTooLong,
    /// The timer is already paused.
    SittingPaused,
    /// The timer is not paused.
    SittingNotPaused,
    /// A Sitting's times cannot cut into its Pauses.
    SittingPauseOutside,
    /// The slug of a published Blog Post no longer changes.
    SlugFrozen,
    /// A Blog Post with a blank body cannot be published.
    PostBodyBlank,
    /// The Blog Post's author has no display name to sign it with.
    AuthorUnnamed,
    /// A Reference of a Blog Post names nothing in the shared catalogue.
    ReferenceNotFound,
    /// An image must be a PNG, a JPEG or a WebP.
    ImageType,
    /// An image is larger than what is taken, or empty.
    ImageSize,
    /// Nothing was uploaded for the image.
    ImageMissing,
    /// What was uploaded is not of the announced type and size.
    ImageMismatch,
    /// The Poster is not a confirmed image of the Blog Post.
    PosterImage,
    /// The server has no image storage.
    ImageStorageUnavailable,
    /// Image storage did not do what was asked.
    ImageStorageFailed,
    /// The text of a Quote is blank or too long.
    QuoteText,
    /// The Meeting is cancelled, which is final.
    MeetingCancelled,
    /// The Meeting has started, which freezes a User's Answer.
    MeetingStarted,
    /// They are already in the Book club.
    AlreadyInClub,
    /// They do not have the Organiser permission.
    NotAnOrganiser,
    /// A Book club's only Organiser cannot walk away from it.
    LastOrganiser,
    /// Only the mobile app's Sessions may do this.
    MobileSessionRequired,
    /// The Library Item already has an open Loan.
    LoanOpen,
    /// The Library Item's ownership does not allow the Loan.
    LoanNeedsOwnership,
    /// The User named as lender does not own the Edition.
    LenderNotOwner,
    /// The Loan is already returned.
    LoanReturned,
    /// You already own the Edition lent to you.
    AlreadyOwned,
    RateLimited,
    Upstream,
    Internal,
}

/// The wire string, the same one serde writes.
impl fmt::Display for ProblemCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(f)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("validation failed: {0}")]
    Validation(String),
    /// The body or path could not be read at all (see `extract`).
    #[error("unreadable request: {detail}")]
    Unreadable {
        status: StatusCode,
        code: ProblemCode,
        detail: String,
    },
    #[error("authentication required")]
    Unauthenticated,
    #[error("forbidden")]
    Forbidden,
    #[error("a mobile Session is required")]
    MobileSessionRequired,
    #[error("not found")]
    NotFound,
    #[error("conflict: {0}")]
    Conflict(String),
    /// A 409 of its own: "already exists" would be the wrong thing to say.
    #[error("already decided: {0}")]
    AlreadyDecided(String),
    #[error("the Reading is closed")]
    ReadingClosed,
    #[error("a timer is already running")]
    SittingRunning,
    #[error("the timer was already stopped")]
    SittingStopped,
    #[error("the Meeting is cancelled")]
    MeetingCancelled,
    #[error("the Meeting has started")]
    MeetingStarted,
    #[error("already in the Book club")]
    AlreadyInClub,
    #[error("not an Organiser")]
    NotAnOrganiser,
    #[error("the Book club's last Organiser")]
    LastOrganiser,
    #[error("the Library Item has an open Loan")]
    LoanOpen,
    #[error("the ownership does not allow the Loan")]
    LoanNeedsOwnership,
    #[error("the lender does not own the Edition")]
    LenderNotOwner,
    #[error("the Loan is already returned")]
    LoanReturned,
    #[error("the Edition is already owned")]
    AlreadyOwned,
    #[error("an Edition still lists the Author")]
    AuthorListed,
    #[error("the bot is still in the Guild")]
    GuildJoined,
    #[error("already linked to Discord")]
    DiscordAlreadyLinked,
    #[error("the Discord bot is disconnected")]
    BotDisconnected,
    #[error("the User wrote Blog Posts")]
    UserHasBlogPosts,
    #[error("the User is disabled")]
    UserDisabled,
    #[error("another User has this email")]
    EmailOfUser,
    #[error("the email is kept for an Admin")]
    EmailOfAdmin,
    #[error("the email has a pending Invitation")]
    EmailInvited,
    /// A 422 that clients tell apart from a field that does not fit. The
    /// detail may name a field and its bound, never what was sent.
    #[error("refused: {detail}")]
    Refused {
        code: ProblemCode,
        detail: Cow<'static, str>,
    },
    #[error("no image storage is configured")]
    StorageUnavailable,
    /// The cause is logged, never sent.
    #[error("image storage failure: {0}")]
    StorageFailed(String),
    #[error("rate limited")]
    RateLimited { retry_after_secs: u64 },
    /// No database connection became free in time: worth retrying.
    #[error("no database connection was free")]
    Unavailable,
    #[error("upstream failure: {0}")]
    Upstream(String),
    /// The whole chain of causes is logged; the client only ever sees a
    /// generic body.
    #[error("internal error: {0:#}")]
    Internal(#[from] anyhow::Error),
}

/// A failed query is a bug in our SQL or an outage: a 500, unless the pool
/// had no connection to give, which is a 503. A constraint a
/// User can run into is mapped where the statement is written, with
/// [`taken`].
impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        match e {
            sqlx::Error::PoolTimedOut => ApiError::Unavailable,
            e => anyhow::Error::new(e).context("database").into(),
        }
    }
}

/// For `.map_err` on a statement that can break the unique `constraint`: a
/// 409 saying `detail`, and any other failure as usual.
pub(crate) fn taken(
    constraint: &'static str,
    detail: &'static str,
) -> impl Fn(sqlx::Error) -> ApiError {
    move |e| on_constraint(constraint, ApiError::Conflict(detail.to_string()))(e)
}

/// For `.map_err` on a statement that can break `constraint`: `refusal`, and
/// any other failure as usual.
pub(crate) fn on_constraint(
    constraint: &'static str,
    refusal: ApiError,
) -> impl FnOnce(sqlx::Error) -> ApiError {
    move |e| on_constraints([constraint], refusal)(e)
}

/// [`on_constraint`] where the statement can break any of `constraints`.
pub(crate) fn on_constraints<const N: usize>(
    constraints: [&'static str; N],
    refusal: ApiError,
) -> impl FnOnce(sqlx::Error) -> ApiError {
    move |e| {
        let broken = e.as_database_error().and_then(|d| d.constraint());
        if broken.is_some_and(|broken| constraints.contains(&broken)) {
            refusal
        } else {
            e.into()
        }
    }
}

/// What tells apart two failures logged under one message, and whether one is
/// expected now and then (`warn!`) or someone should look at it (`error!`).
pub(crate) trait Cause {
    /// Stable, with no id or value in it: failures are grouped by it.
    fn kind(&self) -> String;
    fn expected(&self) -> bool;
    /// The whole chain of causes, for the log line.
    fn detail(&self) -> String;
}

impl Cause for sqlx::Error {
    fn kind(&self) -> String {
        let kind = match self {
            // A constraint's and a column's name are the schema's: stable.
            sqlx::Error::Database(e) => {
                let code = e.code().unwrap_or_default();
                return match e.constraint() {
                    Some(constraint) => format!("database:{code}:{constraint}"),
                    None => format!("database:{code}"),
                };
            }
            sqlx::Error::ColumnDecode { index, .. } => return format!("database:decode:{index}"),
            sqlx::Error::PoolTimedOut => "pool_timed_out",
            sqlx::Error::PoolClosed => "pool_closed",
            sqlx::Error::Io(_) => "io",
            sqlx::Error::Tls(_) => "tls",
            sqlx::Error::Protocol(_) => "protocol",
            sqlx::Error::RowNotFound => "row_not_found",
            sqlx::Error::Decode(_) => "decode",
            _ => "other",
        };
        format!("database:{kind}")
    }

    /// The database being away: no connection, or Postgres closing it (SQLSTATE
    /// classes 08 and 57P, as when the host suspends).
    fn expected(&self) -> bool {
        match self {
            sqlx::Error::PoolTimedOut | sqlx::Error::PoolClosed | sqlx::Error::Io(_) => true,
            sqlx::Error::Database(e) => e
                .code()
                .is_some_and(|code| code.starts_with("08") || code.starts_with("57P")),
            _ => false,
        }
    }

    fn detail(&self) -> String {
        self.to_string()
    }
}

impl Cause for ApiError {
    fn kind(&self) -> String {
        match self {
            ApiError::Unavailable => sqlx::Error::PoolTimedOut.kind(),
            // What is not the database's is one of our own fixed sentences.
            ApiError::Internal(e) => e
                .downcast_ref::<sqlx::Error>()
                .map_or_else(|| e.to_string(), Cause::kind),
            // Built from the call and a status: no key or URL.
            ApiError::StorageFailed(cause) | ApiError::Upstream(cause) => cause.clone(),
            // A refusal of what was asked, whose text may quote it.
            _ => "refusal".into(),
        }
    }

    fn expected(&self) -> bool {
        match self {
            ApiError::Internal(e) => e.downcast_ref::<sqlx::Error>().is_some_and(Cause::expected),
            ApiError::StorageFailed(_) => false,
            _ => true,
        }
    }

    fn detail(&self) -> String {
        self.to_string()
    }
}

/// Log a failure that no Problem answers for: `warn!` when it is expected now
/// and then, else `error!` with its `error_kind`. Takes the failure, then what
/// `tracing::warn!` takes, ending with a fixed message.
macro_rules! log_failure {
    ($failure:expr, $($rest:tt)+) => {{
        use $crate::error::Cause as _;
        let failure = $failure;
        if failure.expected() {
            tracing::warn!(error = %failure.detail(), $($rest)+);
        } else {
            tracing::error!(error_kind = %failure.kind(), error = %failure.detail(), $($rest)+);
        }
    }};
}
pub(crate) use log_failure;

/// RFC 9457 problem+json body returned for every error.
#[derive(Serialize, ToSchema)]
pub(crate) struct Problem {
    /// Stable URN identifying the problem type.
    #[serde(rename = "type")]
    type_: String,
    title: String,
    status: u16,
    detail: String,
    /// Stable machine-readable error code.
    code: ProblemCode,
    /// Matches the `x-request-id` response header.
    request_id: String,
}

pub(crate) fn problem_response(
    status: StatusCode,
    code: ProblemCode,
    title: &str,
    detail: &str,
) -> Response {
    let body = Problem {
        type_: format!("urn:shelf:problem:{code}"),
        title: title.to_string(),
        status: status.as_u16(),
        detail: detail.to_string(),
        code,
        request_id: current_request_id(),
    };
    let mut res = (status, Json(body)).into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    res
}

/// Generic problem for a bare status produced outside our handlers
/// (router 404/405, body-limit 413, timeout 503, ...).
pub(crate) fn problem_for_status(status: StatusCode) -> Response {
    let (code, detail) = match status {
        StatusCode::NOT_FOUND => (
            ProblemCode::NotFound,
            "The requested resource was not found.",
        ),
        StatusCode::METHOD_NOT_ALLOWED => (
            ProblemCode::MethodNotAllowed,
            "This method is not allowed for the resource.",
        ),
        StatusCode::SERVICE_UNAVAILABLE => (
            ProblemCode::Timeout,
            "The request took too long to complete.",
        ),
        StatusCode::PAYLOAD_TOO_LARGE => (
            ProblemCode::PayloadTooLarge,
            "The request body is too large.",
        ),
        StatusCode::TOO_MANY_REQUESTS => (ProblemCode::RateLimited, "Too many requests."),
        s if s.is_server_error() => (ProblemCode::Internal, "An internal error occurred."),
        _ => (
            ProblemCode::BadRequest,
            "The request could not be processed.",
        ),
    };
    let title = status.canonical_reason().unwrap_or("Error");
    problem_response(status, code, title, detail)
}

fn forbidden(code: ProblemCode, detail: &str) -> Response {
    problem_response(StatusCode::FORBIDDEN, code, "Forbidden", detail)
}

fn conflict(code: ProblemCode, detail: &str) -> Response {
    problem_response(StatusCode::CONFLICT, code, "Conflict", detail)
}

fn unavailable(code: ProblemCode, detail: &str) -> Response {
    let status = StatusCode::SERVICE_UNAVAILABLE;
    problem_response(status, code, "Service Unavailable", detail)
}

fn retry_after(mut res: Response, secs: impl Into<HeaderValue>) -> Response {
    res.headers_mut().insert(header::RETRY_AFTER, secs.into());
    res
}

impl IntoResponse for ApiError {
    #[allow(clippy::too_many_lines, reason = "a flat match, one arm per error")]
    fn into_response(self) -> Response {
        match &self {
            ApiError::Validation(d) => problem_response(
                StatusCode::UNPROCESSABLE_ENTITY,
                ProblemCode::Validation,
                "Validation failed",
                d,
            ),
            ApiError::Unreadable {
                status,
                code,
                detail,
            } => {
                let title = status.canonical_reason().unwrap_or("Error");
                problem_response(*status, *code, title, detail)
            }
            ApiError::Unauthenticated => problem_response(
                StatusCode::UNAUTHORIZED,
                ProblemCode::Unauthenticated,
                "Unauthenticated",
                "Authentication is required.",
            ),
            ApiError::Forbidden => {
                forbidden(ProblemCode::Forbidden, "You are not allowed to do this.")
            }
            ApiError::MobileSessionRequired => forbidden(
                ProblemCode::MobileSessionRequired,
                "Only the mobile app may do this.",
            ),
            ApiError::NotFound => problem_for_status(StatusCode::NOT_FOUND),
            ApiError::Conflict(d) => conflict(ProblemCode::Conflict, d),
            ApiError::AlreadyDecided(d) => conflict(ProblemCode::AlreadyDecided, d),
            ApiError::ReadingClosed => conflict(
                ProblemCode::ReadingClosed,
                "This Reading is finished or abandoned.",
            ),
            ApiError::MeetingCancelled => {
                conflict(ProblemCode::MeetingCancelled, "This Meeting is cancelled.")
            }
            ApiError::SittingRunning => {
                conflict(ProblemCode::SittingRunning, "A timer is already running.")
            }
            ApiError::SittingStopped => conflict(
                ProblemCode::SittingStopped,
                "The timer was already stopped.",
            ),
            ApiError::MeetingStarted => {
                conflict(ProblemCode::MeetingStarted, "This Meeting has started.")
            }
            ApiError::AlreadyInClub => conflict(
                ProblemCode::AlreadyInClub,
                "They are already in this Book club.",
            ),
            ApiError::NotAnOrganiser => {
                conflict(ProblemCode::NotAnOrganiser, "They are not an Organiser.")
            }
            ApiError::LastOrganiser => conflict(
                ProblemCode::LastOrganiser,
                "You are the last Organiser of this Book club.",
            ),
            ApiError::LoanOpen => {
                conflict(ProblemCode::LoanOpen, "This Library Item has an open Loan.")
            }
            ApiError::LoanNeedsOwnership => conflict(
                ProblemCode::LoanNeedsOwnership,
                "This Library Item's ownership does not allow the Loan.",
            ),
            ApiError::LenderNotOwner => conflict(
                ProblemCode::LenderNotOwner,
                "This User does not own the Edition.",
            ),
            ApiError::LoanReturned => {
                conflict(ProblemCode::LoanReturned, "This Loan is already returned.")
            }
            ApiError::AlreadyOwned => {
                conflict(ProblemCode::AlreadyOwned, "You already own this Edition.")
            }
            ApiError::AuthorListed => conflict(
                ProblemCode::AuthorListed,
                "An Edition still lists this Author.",
            ),
            ApiError::GuildJoined => {
                conflict(ProblemCode::GuildJoined, "The bot is still in this Guild.")
            }
            ApiError::DiscordAlreadyLinked => conflict(
                ProblemCode::DiscordAlreadyLinked,
                "The User or the Discord identity already has a Discord link.",
            ),
            // Not logged: a monitor asks every few minutes, and the gateway
            // already logs why the connection dropped.
            ApiError::BotDisconnected => unavailable(
                ProblemCode::BotDisconnected,
                "The Discord bot is disconnected.",
            ),
            ApiError::UserDisabled => {
                forbidden(ProblemCode::UserDisabled, "This User is disabled.")
            }
            ApiError::EmailOfUser => {
                conflict(ProblemCode::EmailOfUser, "Another User has this email.")
            }
            ApiError::EmailOfAdmin => conflict(
                ProblemCode::EmailOfAdmin,
                "This email is kept for an Admin.",
            ),
            ApiError::EmailInvited => conflict(
                ProblemCode::EmailInvited,
                "This email has a pending Invitation.",
            ),
            ApiError::UserHasBlogPosts => {
                conflict(ProblemCode::UserHasBlogPosts, "This User wrote Blog Posts.")
            }
            ApiError::Refused { code, detail } => {
                problem_response(StatusCode::UNPROCESSABLE_ENTITY, *code, "Refused", detail)
            }
            ApiError::StorageUnavailable => {
                tracing::warn!("image storage is not configured");
                unavailable(
                    ProblemCode::ImageStorageUnavailable,
                    "Image storage is not configured.",
                )
            }
            ApiError::StorageFailed(_) => {
                tracing::error!(error_kind = %self.kind(), error = %self, "image storage failure");
                problem_response(
                    StatusCode::BAD_GATEWAY,
                    ProblemCode::ImageStorageFailed,
                    "Bad Gateway",
                    "Image storage failed.",
                )
            }
            ApiError::RateLimited { retry_after_secs } => retry_after(
                problem_for_status(StatusCode::TOO_MANY_REQUESTS),
                *retry_after_secs,
            ),
            // An error, although it may pass: `/healthz` stays green without
            // a database, so nothing else tells of an outage.
            ApiError::Unavailable => {
                tracing::error!(
                    error_kind = %self.kind(),
                    error = %self,
                    "database pool exhausted or unreachable"
                );
                let res = unavailable(
                    ProblemCode::Unavailable,
                    "The service is temporarily unavailable.",
                );
                retry_after(res, POOL_RETRY_AFTER_SECS)
            }
            // Someone else's outage, which passes without us.
            ApiError::Upstream(_) => {
                tracing::warn!(error = %self, "upstream failure");
                problem_response(
                    StatusCode::BAD_GATEWAY,
                    ProblemCode::Upstream,
                    "Bad Gateway",
                    "An upstream service failed.",
                )
            }
            ApiError::Internal(_) => {
                log_failure!(&self, "internal error");
                problem_for_status(StatusCode::INTERNAL_SERVER_ERROR)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::response::IntoResponse;
    use tracing_subscriber::{Layer, layer::Context, layer::SubscriberExt};

    use super::ApiError;

    #[derive(Clone, Default)]
    struct Levels(Arc<Mutex<Vec<tracing::Level>>>);

    impl<S: tracing::Subscriber> Layer<S> for Levels {
        fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
            self.0.lock().unwrap().push(*event.metadata().level());
        }
    }

    #[test]
    fn a_database_that_goes_away_mid_request_is_only_a_warning() {
        let levels = Levels::default();
        let subscriber = tracing_subscriber::registry().with(levels.clone());
        tracing::subscriber::with_default(subscriber, || {
            let gone = sqlx::Error::Io(std::io::ErrorKind::ConnectionReset.into());
            assert_eq!(ApiError::from(gone).into_response().status(), 500);
        });
        assert_eq!(*levels.0.lock().unwrap(), [tracing::Level::WARN]);
    }
}
