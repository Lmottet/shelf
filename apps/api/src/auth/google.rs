//! Google sign-in: [`GoogleSignIn`] owns the HTTP client, the cached signing
//! keys (JWKS), Google's endpoints and our client credentials, and turns what
//! the browser or the app brings back into a verified [`Identity`]: the
//! authorization-code exchange, then the ID token check (signature, `iss`,
//! `aud`, `exp`, `email_verified`, nonce).
//!
//! Uses `jsonwebtoken` rather than `openidconnect`: the same verifier must
//! accept raw mobile ID tokens, and the fallback named in the spec avoids
//! discovery and a heavier OAuth stack. `exp` is checked against the app
//! `Clock`, not the system time.

use jsonwebtoken::{Algorithm, DecodingKey, Validation, jwk::JwkSet};
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use subtle::ConstantTimeEq;
use time::{Duration, OffsetDateTime};
use tokio::sync::Mutex;
use url::Url;

use crate::{
    capped::{self, Unread},
    clock::Clock,
    config::Config,
};

const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const ISSUERS: [&str; 2] = ["https://accounts.google.com", "accounts.google.com"];
/// Allowed clock skew when checking `exp`.
const LEEWAY_SECS: i64 = 30;
const JWKS_MAX_AGE: Duration = Duration::hours(1);
/// A key id we don't know triggers a refetch, at most this often.
const JWKS_MIN_REFETCH: Duration = Duration::minutes(1);

/// Why a token or exchange was refused. Logged internally, never sent to clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    MalformedToken,
    UnknownKey,
    BadSignature,
    WrongIssuerOrAudience,
    Expired,
    NonceMismatch,
    EmailUnverified,
    /// Not the caller's fault: Google did not answer.
    GoogleUnavailable,
    ExchangeFailed,
    StateMismatch,
    NoAttempt,
    NotInvited,
    /// The one refusal the client is told about: the Google account is theirs.
    Disabled,
    AdminEmailTaken,
    BadRequest,
}

impl Refusal {
    pub fn as_str(self) -> &'static str {
        match self {
            Refusal::MalformedToken => "malformed_token",
            Refusal::UnknownKey => "unknown_key",
            Refusal::BadSignature => "bad_signature",
            Refusal::WrongIssuerOrAudience => "wrong_issuer_or_audience",
            Refusal::Expired => "expired",
            Refusal::NonceMismatch => "nonce_mismatch",
            Refusal::EmailUnverified => "email_unverified",
            Refusal::GoogleUnavailable => "google_unavailable",
            Refusal::ExchangeFailed => "exchange_failed",
            Refusal::StateMismatch => "state_mismatch",
            Refusal::NoAttempt => "no_login_attempt",
            Refusal::NotInvited => "not_invited",
            Refusal::Disabled => "user_disabled",
            Refusal::AdminEmailTaken => "admin_email_taken",
            Refusal::BadRequest => "bad_request",
        }
    }
}

/// What we trust after verification.
pub struct Identity {
    pub sub: String,
    pub email: String,
    pub name: Option<String>,
}

/// Written by hand: every field is personal data.
impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Identity").finish_non_exhaustive()
    }
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
    email: Option<String>,
    /// Google sends a bool; some tokens carry the string "true".
    email_verified: Option<serde_json::Value>,
    name: Option<String>,
    nonce: Option<String>,
    exp: i64,
}

#[derive(Default)]
struct Cache {
    set: Option<JwkSet>,
    fetched: Option<OffsetDateTime>,
}

/// Google as our identity provider. Two adapters sit behind it: Google itself,
/// and the tests' `FakeGoogle`, reached through the configured URLs.
pub struct GoogleSignIn {
    /// Redirects are disabled: an unexpected redirect from an identity
    /// provider is never followed.
    http: reqwest::Client,
    clock: Clock,
    keys: Mutex<Cache>,
    jwks_url: Url,
    token_url: Url,
    client_id: String,
    client_secret: SecretString,
    /// The audience a native app's ID token is issued for.
    mobile_aud: String,
    /// Where Google sends the browser back: built once, used by the
    /// authorization request and the code exchange alike.
    redirect_uri: Url,
}

impl std::fmt::Debug for GoogleSignIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GoogleSignIn")
    }
}

impl GoogleSignIn {
    pub fn new(config: &Config, clock: Clock) -> Self {
        #[allow(
            clippy::expect_used,
            reason = "the builder fails only if TLS cannot start"
        )]
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(5))
            .build()
            .expect("static reqwest client configuration");
        #[allow(
            clippy::expect_used,
            reason = "Config accepts only http(s) URLs with a host"
        )]
        let redirect_uri = config
            .public_api_url
            .join("auth/google/callback")
            .expect("an http(s) URL takes a relative path");
        Self {
            http,
            clock,
            keys: Mutex::default(),
            jwks_url: config.google_jwks_url.clone(),
            token_url: config.google_token_url.clone(),
            client_id: config.google_client_id.clone(),
            client_secret: config.google_client_secret.clone(),
            mobile_aud: config.google_mobile_aud.clone(),
            redirect_uri,
        }
    }

    /// Where to send the browser to sign in, for this attempt's `state`,
    /// `nonce` and PKCE `challenge`.
    pub fn authorize_url(&self, state: &str, nonce: &str, challenge: &str) -> Url {
        #[allow(clippy::expect_used, reason = "a constant URL always parses")]
        let mut url = Url::parse(AUTH_URL).expect("static URL");
        url.query_pairs_mut()
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", self.redirect_uri.as_str())
            .append_pair("response_type", "code")
            .append_pair("scope", "openid email profile")
            .append_pair("state", state)
            .append_pair("nonce", nonce)
            .append_pair("code_challenge", challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("prompt", "select_account");
        url
    }

    /// The browser came back with `code`: exchange it (with the attempt's PKCE
    /// verifier) and verify the ID token, which must carry the attempt's nonce.
    pub async fn web_identity(
        &self,
        code: &str,
        pkce_verifier: &str,
        nonce: &str,
    ) -> Result<Identity, Refusal> {
        let id_token = self.exchange_code(code, pkce_verifier).await?;
        self.verify(&id_token, &self.client_id, Some(nonce)).await
    }

    /// A native app sent an ID token, with the nonce it asked for if any.
    pub async fn mobile_identity(
        &self,
        id_token: &str,
        nonce: Option<&str>,
    ) -> Result<Identity, Refusal> {
        self.verify(id_token, &self.mobile_aud, nonce).await
    }

    async fn key(&self, kid: &str) -> Result<DecodingKey, Refusal> {
        let mut cache = self.keys.lock().await;
        let now = self.clock.now();
        let age = cache.fetched.map(|at| now - at);
        let mut jwk = find(cache.set.as_ref(), kid);
        let due = match &jwk {
            Some(_) => age.is_none_or(|a| a >= JWKS_MAX_AGE),
            None => age.is_none_or(|a| a >= JWKS_MIN_REFETCH),
        };
        if due {
            match self.fetch_jwks().await {
                Ok(set) => {
                    cache.set = Some(set);
                    cache.fetched = Some(now);
                    jwk = find(cache.set.as_ref(), kid);
                }
                // A key we already trust stays good while Google is down.
                Err(e) if jwk.is_none() => return Err(e),
                Err(_) => tracing::warn!("signing keys not refreshed; using the cached ones"),
            }
        }
        let jwk = jwk.ok_or(Refusal::UnknownKey)?;
        DecodingKey::from_jwk(&jwk).map_err(|_| Refusal::UnknownKey)
    }

    async fn fetch_jwks(&self) -> Result<JwkSet, Refusal> {
        let res = self
            .http
            .get(self.jwks_url.clone())
            .send()
            .await
            .map_err(|e| unreachable("signing keys", e))?;
        if !res.status().is_success() {
            let status = res.status().as_u16();
            tracing::warn!(status, "Google refused the signing keys request");
            return Err(Refusal::GoogleUnavailable);
        }
        let body = capped::read(res)
            .await
            .map_err(|e| unread("signing keys", e))?;
        serde_json::from_slice(&body).map_err(|error| {
            tracing::warn!(%error, "Google's signing keys are unreadable");
            Refusal::GoogleUnavailable
        })
    }

    /// Verify `token` for `audience`. When `nonce` is given the token must
    /// carry exactly that nonce.
    async fn verify(
        &self,
        token: &str,
        audience: &str,
        nonce: Option<&str>,
    ) -> Result<Identity, Refusal> {
        let header = jsonwebtoken::decode_header(token).map_err(|_| Refusal::MalformedToken)?;
        if header.alg != Algorithm::RS256 {
            return Err(Refusal::MalformedToken);
        }
        let kid = header.kid.ok_or(Refusal::MalformedToken)?;
        let key = self.key(&kid).await?;

        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_audience(&[audience]);
        validation.set_issuer(&ISSUERS);
        validation.set_required_spec_claims(&["exp", "aud", "iss", "sub"]);
        validation.validate_exp = false; // checked below against the app Clock
        let claims = jsonwebtoken::decode::<Claims>(token, &key, &validation)
            .map_err(|e| {
                use jsonwebtoken::errors::ErrorKind;
                match e.kind() {
                    ErrorKind::InvalidAudience
                    | ErrorKind::InvalidIssuer
                    | ErrorKind::MissingRequiredClaim(_) => Refusal::WrongIssuerOrAudience,
                    ErrorKind::InvalidSignature
                    | ErrorKind::InvalidRsaKey(_)
                    | ErrorKind::InvalidAlgorithm => Refusal::BadSignature,
                    _ => Refusal::MalformedToken,
                }
            })?
            .claims;

        if claims.exp + LEEWAY_SECS <= self.clock.now().unix_timestamp() {
            return Err(Refusal::Expired);
        }
        if let Some(expected) = nonce {
            let got = claims.nonce.as_deref().unwrap_or("");
            if !bool::from(got.as_bytes().ct_eq(expected.as_bytes())) {
                return Err(Refusal::NonceMismatch);
            }
        }
        let verified = match &claims.email_verified {
            Some(serde_json::Value::Bool(b)) => *b,
            Some(serde_json::Value::String(s)) => s == "true",
            _ => false,
        };
        if !verified {
            return Err(Refusal::EmailUnverified);
        }
        let email = claims
            .email
            .filter(|e| !e.is_empty())
            .ok_or(Refusal::EmailUnverified)?;
        Ok(Identity {
            sub: claims.sub,
            email,
            name: claims.name,
        })
    }

    /// Exchange the authorization code (with the PKCE verifier) for an ID token.
    async fn exchange_code(&self, code: &str, pkce_verifier: &str) -> Result<String, Refusal> {
        let res = self
            .http
            .post(self.token_url.clone())
            .form(&[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("redirect_uri", self.redirect_uri.as_str()),
                ("client_id", self.client_id.as_str()),
                ("client_secret", self.client_secret.expose_secret()),
                ("code_verifier", pkce_verifier),
            ])
            .send()
            .await
            .map_err(|e| unreachable("code exchange", e))?;
        let status = res.status();
        // 401 is Google not knowing our client: no sign-in can work.
        if status == reqwest::StatusCode::UNAUTHORIZED {
            let status = status.as_u16();
            tracing::error!(status, error_kind = status, "Google refused our client");
        } else if !status.is_success() {
            let status = status.as_u16();
            tracing::warn!(status, "Google refused the code exchange");
        }
        if status.is_server_error() {
            return Err(Refusal::GoogleUnavailable);
        }
        if !status.is_success() {
            return Err(Refusal::ExchangeFailed);
        }
        let body = capped::read(res)
            .await
            .map_err(|e| unread("code exchange", e))?;
        // The parser's error is not logged: it may quote the tokens.
        Ok(serde_json::from_slice::<TokenResponse>(&body)
            .map_err(|_| Refusal::ExchangeFailed)?
            .id_token)
    }
}

/// A call Google did not answer, or not with what was asked.
fn unreachable(call: &'static str, error: reqwest::Error) -> Refusal {
    tracing::warn!(call, error = %error.without_url(), "Google could not be reached");
    Refusal::GoogleUnavailable
}

/// An answer of Google's that was not read whole.
fn unread(call: &'static str, why: Unread) -> Refusal {
    match why {
        Unread::Failed(error) => unreachable(call, error),
        Unread::TooLarge => {
            tracing::warn!(call, "Google's answer is too large");
            Refusal::GoogleUnavailable
        }
    }
}

fn find(set: Option<&JwkSet>, kid: &str) -> Option<jsonwebtoken::jwk::Jwk> {
    set?.find(kid).cloned()
}

#[derive(Deserialize)]
struct TokenResponse {
    id_token: String,
}
