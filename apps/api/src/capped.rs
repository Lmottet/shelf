//! Reading what another service answers without taking whatever it sends.

/// The most read of one answer; real ones are a few tens of KiB.
const MAX_BODY_BYTES: usize = 1024 * 1024;

/// Why a body was not read. The caller logs it: what it means is theirs.
pub(crate) enum Unread {
    TooLarge,
    Failed(reqwest::Error),
}

/// The body, if it is at most [`MAX_BODY_BYTES`]. Counted as it arrives: a
/// chunked answer declares no length.
pub(crate) async fn read(mut res: reqwest::Response) -> Result<Vec<u8>, Unread> {
    let mut body = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(Unread::Failed)? {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(Unread::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}
