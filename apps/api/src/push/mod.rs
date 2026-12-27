//! Push notifications: the tokens phones register, one per mobile Session. A
//! token goes when its Session ends (the foreign key cascades), or when a
//! ticket or a receipt says its phone is gone. Tokens are never logged and
//! never returned by a route. `send` pushes to Users through Expo; this module
//! knows nothing of what it is told to say.

mod expo;
mod receipts;

pub(crate) use expo::Expo;
pub(crate) use receipts::read_receipts;

use crate::error::Cause;
use axum::{extract::State, http::StatusCode};
use serde::Deserialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::{
    auth::{
        AuthUser,
        sessions::{self, Kind},
    },
    error::{self, ApiError, Problem},
    extract::Json,
    ids::UserId,
    language::Language,
    state::AppState,
};

const MAX_CHARS: usize = 255;

/// The two shapes Expo hands out, around a non-empty id.
fn is_expo_token(token: &str) -> bool {
    token.len() <= MAX_CHARS
        && ["ExponentPushToken[", "ExpoPushToken["]
            .iter()
            .filter_map(|prefix| token.strip_prefix(prefix)?.strip_suffix(']'))
            .any(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_graphic()))
}

// No `Debug`: the token is what reaches someone's phone.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RegisterPushToken {
    /// `ExponentPushToken[…]` or `ExpoPushToken[…]`, at most 255 characters.
    token: String,
}

/// Register this phone's Expo push token for the current Session.
///
/// For mobile Sessions, at sign-in and at every app start: it replaces the
/// Session's token. A token registered by another Session, of this User or
/// another, moves to this one. It goes when the Session ends.
#[utoipa::path(
    put,
    path = "/me/push-token",
    operation_id = "register_push_token",
    tag = "push",
    request_body = RegisterPushToken,
    responses(
        (status = 204, description = "Registered"),
        (status = 403, description = "A web Session (`mobile_session_required`), or a cookie-authenticated call without the web Origin", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Another Session registered the same token at the same time", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Not an Expo push token of at most 255 characters", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn register_push_token(
    user: AuthUser,
    State(state): State<AppState>,
    Json(body): Json<RegisterPushToken>,
) -> Result<StatusCode, ApiError> {
    if !is_expo_token(&body.token) {
        return Err(ApiError::Validation(format!(
            "token must be ExponentPushToken[…] or ExpoPushToken[…], at most {MAX_CHARS} characters."
        )));
    }
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    match sessions::hold(&mut tx, user.session_id).await? {
        Some(Kind::Mobile) => {}
        Some(Kind::Web) => return Err(ApiError::MobileSessionRequired),
        None => return Err(ApiError::Unauthenticated),
    }
    sqlx::query!(
        "DELETE FROM push_tokens WHERE token = $1 AND session_id <> $2",
        body.token,
        user.session_id,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO push_tokens (session_id, token, created_at, updated_at)
         VALUES ($1, $2, $3, $3)
         ON CONFLICT (session_id)
         DO UPDATE SET token = excluded.token, updated_at = excluded.updated_at",
        user.session_id,
        body.token,
        now,
    )
    .execute(&mut *tx)
    .await
    .map_err(error::taken(
        "push_tokens_token_key",
        "Another Session is registering this token.",
    ))?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A phone to push to.
pub struct Recipient {
    user_id: UserId,
    pub token: String,
    /// What the User reads.
    pub(crate) language: Language,
    /// When the token was last registered.
    registered_at: OffsetDateTime,
}

/// Written by hand: never the token.
impl std::fmt::Debug for Recipient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Recipient")
            .field("user_id", &self.user_id)
            .finish_non_exhaustive()
    }
}

/// The phones of `users`: the tokens of their Sessions that are still live. An
/// expired Session not yet swept gives none.
pub async fn recipients(state: &AppState, users: &[UserId]) -> Result<Vec<Recipient>, ApiError> {
    let ids: Vec<_> = users.iter().map(|id| id.get()).collect();
    let (used_after, created_after) = sessions::live_after(state.clock.now());
    let rows = sqlx::query!(
        r#"SELECT s.user_id, p.token, p.updated_at, u.language AS "language: Language"
           FROM push_tokens p
           JOIN sessions s ON s.id = p.session_id
           JOIN users u ON u.id = s.user_id
           WHERE s.user_id = ANY($1) AND s.last_used_at > $2 AND s.created_at > $3
           ORDER BY p.session_id"#,
        &ids,
        used_after,
        created_after,
    )
    .fetch_all(&state.db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Recipient {
            user_id: r.user_id.into(),
            token: r.token,
            language: r.language,
            registered_at: r.updated_at,
        })
        .collect())
}

/// A title and a body, in one language.
pub(crate) struct Text {
    pub(crate) title: String,
    pub(crate) body: String,
}

/// One push, in every language: each phone gets its User's.
pub(crate) struct Message {
    pub(crate) fr: Text,
    pub(crate) en: Text,
    /// The Android channel, which a User can switch off.
    pub(crate) channel_id: &'static str,
    /// What the app reads when the notification is tapped.
    pub(crate) data: serde_json::Value,
}

/// How a send ended.
#[derive(Clone, Copy)]
pub(crate) enum Sent {
    /// Expo may have accepted a message, or has refused every one for good:
    /// sending again would double it or do nothing.
    Done,
    /// None of the Users has a phone registered, so nothing was sent.
    NoPhone,
    /// Expo accepted none and refused one that may pass, so it may be sent
    /// again.
    Nothing,
}

/// Push `message` to the phones of `users`. Does nothing when push is
/// unconfigured. No transaction may be held across it.
pub(crate) async fn send(
    state: &AppState,
    users: &[UserId],
    message: &Message,
) -> Result<Sent, ApiError> {
    let Some(expo) = &state.push else {
        return Ok(Sent::Nothing);
    };
    let phones = recipients(state, users).await?;
    if phones.is_empty() {
        return Ok(Sent::NoPhone);
    }
    let envelopes: Vec<_> = phones
        .iter()
        .map(|phone| {
            let text = match phone.language {
                Language::Fr => &message.fr,
                Language::En => &message.en,
            };
            expo::Envelope {
                to: &phone.token,
                title: &text.title,
                body: &text.body,
                channel_id: message.channel_id,
                priority: "normal",
                data: &message.data,
            }
        })
        .collect();
    // One per envelope, so per phone, in the same order.
    let outcomes = expo.send(&envelopes).await;
    drop(envelopes);
    let sent_at = state.clock.now();
    let (mut may_have_it, mut may_pass) = (false, false);
    let mut tickets = Vec::new();
    let mut gone = Vec::new();
    for (phone, outcome) in phones.into_iter().zip(outcomes) {
        match outcome {
            expo::Outcome::Accepted(id) => {
                may_have_it = true;
                tickets.extend(id.map(|id| receipts::Ticket { id, sent_at, phone }));
            }
            expo::Outcome::Unknown => may_have_it = true,
            expo::Outcome::Gone => gone.push(phone),
            expo::Outcome::Refused(code) => {
                may_pass = true;
                if let Some(code) = code {
                    if code.ours() {
                        tracing::error!(
                            user_id = %phone.user_id,
                            error_kind = ?code,
                            "Expo refused a message"
                        );
                    } else {
                        tracing::warn!(user_id = %phone.user_id, error = ?code, "Expo refused a message");
                    }
                }
            }
        }
    }
    expo.awaiting.add(tickets);
    forget(state, &gone).await;
    if may_pass && !may_have_it {
        Ok(Sent::Nothing)
    } else {
        Ok(Sent::Done)
    }
}

/// Delete the tokens of phones Expo says are gone, unless registered again
/// since they were sent to. A failure is only logged: an error from here would
/// have an accepted push sent again, and the next one will say so again.
async fn forget(state: &AppState, gone: &[Recipient]) {
    if gone.is_empty() {
        return;
    }
    let tokens: Vec<_> = gone.iter().map(|p| p.token.clone()).collect();
    let registered: Vec<_> = gone.iter().map(|p| p.registered_at).collect();
    let deleted = sqlx::query!(
        "DELETE FROM push_tokens p
         USING UNNEST($1::text[], $2::timestamptz[]) AS gone (token, updated_at)
         WHERE p.token = gone.token AND p.updated_at = gone.updated_at",
        &tokens,
        &registered,
    )
    .execute(&state.db)
    .await;
    if let Err(error) = deleted {
        tracing::error!(
            error_kind = %error.kind(),
            %error,
            "cannot forget the phones that are gone"
        );
    }
}
