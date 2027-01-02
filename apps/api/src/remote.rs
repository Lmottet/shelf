//! Calling another service: the client, an answer read without taking whatever
//! it sends, and a failure that is safe to log.
//!
//! Timeouts, redirects, statuses and retries differ from one service to the
//! next, and stay with who calls it.

use std::fmt;

/// The most read of one JSON or XML answer; real ones are a few tens of KiB.
pub(crate) const ANSWER_BYTES: usize = 1024 * 1024;

/// The client `builder` describes.
#[allow(
    clippy::expect_used,
    reason = "the builder fails only if TLS cannot start"
)]
pub(crate) fn client(builder: reqwest::ClientBuilder) -> reqwest::Client {
    builder
        .build()
        .expect("static reqwest client configuration")
}

/// A call that got no answer, or not all of one. It never shows the URL, which
/// may hold a key or a signature, and it says when the cause is a timeout or
/// the connection, which `reqwest` leaves out of what it displays.
#[derive(Debug)]
pub(crate) struct Unanswered(reqwest::Error);

impl Unanswered {
    /// The service never had the request.
    pub(crate) fn never_connected(&self) -> bool {
        self.0.is_connect()
    }
}

impl From<reqwest::Error> for Unanswered {
    fn from(e: reqwest::Error) -> Self {
        Self(e.without_url())
    }
}

impl fmt::Display for Unanswered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_timeout() {
            f.write_str("timed out")
        } else if self.0.is_connect() {
            f.write_str("could not connect")
        } else {
            self.0.fmt(f)
        }
    }
}

pub(crate) async fn send(
    request: reqwest::RequestBuilder,
) -> Result<reqwest::Response, Unanswered> {
    Ok(request.send().await?)
}

/// Why a body was not read. The caller logs it: what it means is theirs.
#[derive(Debug)]
pub(crate) enum Unread {
    TooLarge,
    Failed(Unanswered),
}

impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => f.write_str("too large"),
            Self::Failed(cause) => cause.fmt(f),
        }
    }
}

/// The body, if it is at most `max` bytes. Counted as it arrives: a chunked
/// answer declares no length.
pub(crate) async fn read(mut res: reqwest::Response, max: usize) -> Result<Vec<u8>, Unread> {
    let mut body = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|e| Unread::Failed(e.into()))? {
        if body.len() + chunk.len() > max {
            return Err(Unread::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_failure_says_what_happened_and_never_the_url() {
        // Bound then dropped: nothing listens there.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .unwrap()
            .port();
        let request =
            client(reqwest::Client::builder()).get(format!("http://127.0.0.1:{port}/?key=s3cr3t"));
        let failure = send(request).await.unwrap_err();
        assert!(failure.never_connected());
        assert_eq!(failure.to_string(), "could not connect");
        assert!(!format!("{failure:?}").contains("s3cr3t"));
    }
}
