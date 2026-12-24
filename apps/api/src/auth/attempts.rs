//! Login attempts: the single-use record a web sign-in leaves between the
//! redirect to Google and the callback. It holds the OAuth `state`, the
//! nonce, the PKCE verifier and where to return, behind a cookie token of
//! which only the hash is stored.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::{hash_token, random_token};

/// How long a Login attempt waits for Google to send the browser back.
pub(crate) const TTL: Duration = Duration::minutes(10);

/// A Login attempt's secrets, as the callback checks them.
pub(crate) struct Attempt {
    pub state: String,
    pub nonce: String,
    pub pkce_verifier: String,
    pub redirect_path: String,
}

/// A Login attempt just begun.
pub(crate) struct Begun {
    /// For the browser's login cookie.
    pub cookie_token: String,
    pub state: String,
    pub nonce: String,
    /// The PKCE challenge for Google: SHA-256 of the stored verifier.
    pub challenge: String,
}

/// Begin a Login attempt that returns to `redirect_path`. Anyone can, so this
/// also forgets the expired ones: waiting for a sign-in to do it would let the
/// table grow for as long as nobody signs in.
pub(crate) async fn begin(
    db: &PgPool,
    redirect_path: &str,
    now: OffsetDateTime,
) -> Result<Begun, sqlx::Error> {
    purge_expired(db, now).await?;
    let cookie_token = random_token();
    let (state, nonce, verifier) = (random_token(), random_token(), random_token());
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    sqlx::query!(
        "INSERT INTO login_attempts
            (id, token_hash, state, nonce, pkce_verifier, redirect_path, created_at, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        Uuid::now_v7(),
        hash_token(&cookie_token),
        state,
        nonce,
        verifier,
        redirect_path,
        now,
        now + TTL,
    )
    .execute(db)
    .await?;
    Ok(Begun {
        cookie_token,
        state,
        nonce,
        challenge,
    })
}

/// Consume the live Login attempt behind `cookie_token`: single use, even
/// when the sign-in then fails.
pub(crate) async fn take(
    db: &PgPool,
    cookie_token: &str,
    now: OffsetDateTime,
) -> Result<Option<Attempt>, sqlx::Error> {
    let row = sqlx::query!(
        "DELETE FROM login_attempts WHERE token_hash = $1 AND expires_at > $2
         RETURNING state, nonce, pkce_verifier, redirect_path",
        hash_token(cookie_token),
        now,
    )
    .fetch_optional(db)
    .await?;
    Ok(row.map(|r| Attempt {
        state: r.state,
        nonce: r.nonce,
        pkce_verifier: r.pkce_verifier,
        redirect_path: r.redirect_path,
    }))
}

/// Forget the Login attempts nobody came back for.
pub(crate) async fn purge_expired(db: &PgPool, now: OffsetDateTime) -> Result<(), sqlx::Error> {
    sqlx::query!("DELETE FROM login_attempts WHERE expires_at <= $1", now)
        .execute(db)
        .await?;
    Ok(())
}
