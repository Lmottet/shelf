//! Image storage: Cloudflare R2 through its S3 API (ADR 0005). It takes object
//! keys and knows nothing about what they belong to. Every request is signed at
//! a time the caller gives, so from the app's `Clock`.

use std::{fmt, time::Duration};

use jiff::Timestamp;
use reqwest::{Method, StatusCode, header};
use rusty_s3::{Bucket, Credentials, S3Action, UrlStyle, actions::ListObjectsV2};
use secrecy::ExposeSecret;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use url::Url;

use crate::{config::ImageStorageConfig, error::ApiError};

/// R2's one region name.
const REGION: &str = "auto";
/// How long one call to R2 may take, well under the request's own timeout.
const TIMEOUT: Duration = Duration::from_secs(5);
/// How long the signature of a call made right away stays good.
const OWN_CALL_TTL: Duration = Duration::from_secs(60);

pub(crate) struct Storage {
    bucket: Bucket,
    credentials: Credentials,
    public_base_url: Url,
    http: reqwest::Client,
}

impl fmt::Debug for Storage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Storage").finish_non_exhaustive()
    }
}

/// What storage says about one object.
pub(crate) struct Object {
    /// Empty when it has none.
    pub content_type: String,
    pub bytes: u64,
}

/// One object of a listing.
pub(crate) struct Listed {
    pub key: String,
    /// `None` when storage wrote it in a way not understood.
    pub last_modified: Option<OffsetDateTime>,
}

/// The cause is logged, never sent; it holds no signed URL and nothing storage
/// answered but a status.
fn failed(what: &str, cause: impl fmt::Display) -> ApiError {
    ApiError::StorageFailed(format!("{what}: {cause}"))
}

/// A call storage did not answer. `reqwest` leaves a timeout out of what it
/// displays.
fn unanswered(what: &str, e: reqwest::Error) -> ApiError {
    if e.is_timeout() {
        failed(what, "timed out")
    } else if e.is_connect() {
        failed(what, "could not connect")
    } else {
        failed(what, e.without_url())
    }
}

fn timestamp(at: OffsetDateTime) -> Result<Timestamp, ApiError> {
    Timestamp::from_second(at.unix_timestamp()).map_err(|e| anyhow::Error::new(e).into())
}

impl Storage {
    pub(crate) fn new(config: &ImageStorageConfig) -> Self {
        #[allow(
            clippy::expect_used,
            reason = "`Config` only takes an http(s) endpoint with a host"
        )]
        let bucket = Bucket::new(
            config.endpoint.clone(),
            UrlStyle::Path,
            config.bucket.clone(),
            REGION,
        )
        .expect("validated R2 endpoint");
        #[allow(
            clippy::expect_used,
            reason = "the builder fails only if TLS cannot start"
        )]
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(TIMEOUT)
            .build()
            .expect("static reqwest client configuration");
        Self {
            bucket,
            credentials: Credentials::new(
                config.access_key_id.expose_secret(),
                config.secret_access_key.expose_secret(),
            ),
            public_base_url: config.public_base_url.clone(),
            http,
        }
    }

    /// Where anyone reads the object.
    pub(crate) fn public_url(&self, key: &str) -> String {
        format!("{}{key}", self.public_base_url)
    }

    /// A URL that takes a `PUT` of exactly `bytes` bytes sent as
    /// `content_type`, as often as asked, for `ttl` from `at`. Both headers are signed, so storage
    /// refuses any other.
    pub(crate) fn presigned_put(
        &self,
        key: &str,
        content_type: &str,
        bytes: u64,
        at: OffsetDateTime,
        ttl: Duration,
    ) -> Result<Url, ApiError> {
        let mut put = self.bucket.put_object(Some(&self.credentials), key);
        put.headers_mut()
            .insert("content-length", bytes.to_string());
        put.headers_mut().insert("content-type", content_type);
        Ok(put.sign_with_time(ttl, &timestamp(at)?))
    }

    /// The object at `key`, or `None` when there is none.
    pub(crate) async fn head(
        &self,
        key: &str,
        at: OffsetDateTime,
    ) -> Result<Option<Object>, ApiError> {
        let url = self
            .bucket
            .head_object(Some(&self.credentials), key)
            .sign_with_time(OWN_CALL_TTL, &timestamp(at)?);
        let res = self.send(Method::HEAD, url, "HEAD").await?;
        if res.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !res.status().is_success() {
            return Err(failed("HEAD", res.status()));
        }
        let header = |name| res.headers().get(name).and_then(|v| v.to_str().ok());
        // The header: `content_length()` is the size of the body, which a HEAD
        // has none of.
        let bytes = header(header::CONTENT_LENGTH)
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| failed("HEAD", "no readable Content-Length"))?;
        Ok(Some(Object {
            content_type: header(header::CONTENT_TYPE).unwrap_or_default().to_string(),
            bytes,
        }))
    }

    /// The bytes of the object at `key`. Only for one known to be small.
    pub(crate) async fn get(&self, key: &str, at: OffsetDateTime) -> Result<Vec<u8>, ApiError> {
        let url = self
            .bucket
            .get_object(Some(&self.credentials), key)
            .sign_with_time(OWN_CALL_TTL, &timestamp(at)?);
        let res = self.send(Method::GET, url, "GET").await?;
        if !res.status().is_success() {
            return Err(failed("GET", res.status()));
        }
        let bytes = res.bytes().await.map_err(|e| unanswered("GET", e))?;
        Ok(bytes.into())
    }

    /// Remove the object at `key`. One that is not there is already removed.
    pub(crate) async fn delete(&self, key: &str, at: OffsetDateTime) -> Result<(), ApiError> {
        let url = self
            .bucket
            .delete_object(Some(&self.credentials), key)
            .sign_with_time(OWN_CALL_TTL, &timestamp(at)?);
        let res = self.send(Method::DELETE, url, "DELETE").await?;
        if res.status().is_success() || res.status() == StatusCode::NOT_FOUND {
            return Ok(());
        }
        Err(failed("DELETE", res.status()))
    }

    /// Every object whose key starts with `prefix`, over as many pages as storage
    /// answers.
    pub(crate) async fn list(
        &self,
        prefix: &str,
        at: OffsetDateTime,
    ) -> Result<Vec<Listed>, ApiError> {
        let mut objects = Vec::new();
        let mut token: Option<String> = None;
        loop {
            let mut list = self.bucket.list_objects_v2(Some(&self.credentials));
            list.with_prefix(prefix);
            if let Some(token) = token {
                list.with_continuation_token(token);
            }
            let url = list.sign_with_time(OWN_CALL_TTL, &timestamp(at)?);
            let res = self.send(Method::GET, url, "LIST").await?;
            if !res.status().is_success() {
                return Err(failed("LIST", res.status()));
            }
            let xml = res.text().await.map_err(|e| unanswered("LIST", e))?;
            // The parser's error may quote what storage answered.
            let page = ListObjectsV2::parse_response(&xml)
                .map_err(|_| failed("LIST", "unreadable listing"))?;
            // Callers delete what is listed: nothing outside what was asked.
            objects.extend(
                page.contents
                    .into_iter()
                    .filter(|o| o.key.starts_with(prefix))
                    .map(|o| Listed {
                        last_modified: o
                            .last_modified
                            .and_then(|at| OffsetDateTime::parse(&at, &Rfc3339).ok()),
                        key: o.key,
                    }),
            );
            token = page.next_continuation_token;
            if token.is_none() {
                return Ok(objects);
            }
        }
    }

    async fn send(
        &self,
        method: Method,
        url: Url,
        what: &str,
    ) -> Result<reqwest::Response, ApiError> {
        self.http
            .request(method, url)
            .send()
            .await
            .map_err(|e| unanswered(what, e))
    }
}
