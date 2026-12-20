//! Helpers that drive the sign-in flows over HTTP, as a browser or the mobile
//! app would.

use axum::{body::Body, http::Request, response::Response};
use serde_json::json;

use super::{
    TestApp,
    google::{FakeGoogle, IdToken},
    send,
};

pub const WEB_ORIGIN: &str = "http://localhost:5173";

/// What the browser keeps after `/auth/google/start`.
pub struct Attempt {
    /// `shelf_login=<value>` as a Cookie header value.
    pub cookie: String,
    pub state: String,
    pub nonce: String,
    pub challenge: String,
    pub location: url::Url,
}

pub fn set_cookies(res: &Response) -> Vec<String> {
    res.headers()
        .get_all("set-cookie")
        .iter()
        .map(|v| v.to_str().unwrap().to_string())
        .collect()
}

/// `name=value` of the first Set-Cookie with this name, as a Cookie header value.
pub fn cookie_pair(res: &Response, name: &str) -> Option<String> {
    set_cookies(res)
        .into_iter()
        .find(|c| c.starts_with(&format!("{name}=")))
        .map(|c| c.split(';').next().unwrap().to_string())
}

pub fn location(res: &Response) -> String {
    res.headers()["location"].to_str().unwrap().to_string()
}

pub async fn start(app: &TestApp, redirect: Option<&str>) -> Attempt {
    let uri = match redirect {
        Some(r) => format!("/auth/google/start?redirect={}", urlencode(r)),
        None => "/auth/google/start".to_string(),
    };
    let res = send(
        app.router.clone(),
        Request::get(uri).body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(res.status(), 303, "start should redirect to Google");
    let location = url::Url::parse(&location(&res)).unwrap();
    let q = |k: &str| {
        location
            .query_pairs()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.into_owned())
            .unwrap_or_else(|| panic!("no {k} in {location}"))
    };
    Attempt {
        cookie: cookie_pair(&res, "shelf_login").expect("login attempt cookie"),
        state: q("state"),
        nonce: q("nonce"),
        challenge: q("code_challenge"),
        location,
    }
}

fn urlencode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

pub async fn callback(app: &TestApp, cookie: Option<&str>, code: &str, state: &str) -> Response {
    let mut req = Request::get(format!(
        "/auth/google/callback?code={}&state={}",
        urlencode(code),
        urlencode(state)
    ));
    if let Some(c) = cookie {
        req = req.header("cookie", c);
    }
    send(app.router.clone(), req.body(Body::empty()).unwrap()).await
}

/// start -> Google approves `token` -> callback. The token gets the attempt's
/// nonce unless it already carries one.
pub async fn web_login(app: &TestApp, google: &FakeGoogle, token: IdToken) -> Response {
    let attempt = start(app, None).await;
    complete(app, google, &attempt, token).await
}

pub async fn complete(
    app: &TestApp,
    google: &FakeGoogle,
    attempt: &Attempt,
    mut token: IdToken,
) -> Response {
    if token.nonce.is_none() {
        token.nonce = Some(attempt.nonce.clone());
    }
    let code = google.authorize(&attempt.challenge, token.sign());
    callback(app, Some(&attempt.cookie), &code, &attempt.state).await
}

pub async fn mobile_login(app: &TestApp, id_token: &str) -> Response {
    send(
        app.router.clone(),
        Request::post("/auth/google/mobile")
            .header("content-type", "application/json")
            .header("x-request-id", "fixed-id")
            .body(Body::from(json!({ "id_token": id_token }).to_string()))
            .unwrap(),
    )
    .await
}

pub async fn get_with(app: &TestApp, path: &str, header: (&str, &str)) -> Response {
    send(
        app.router.clone(),
        Request::get(path)
            .header(header.0, header.1)
            .body(Body::empty())
            .unwrap(),
    )
    .await
}

pub async fn post_with(app: &TestApp, path: &str, headers: &[(&str, &str)]) -> Response {
    let mut req = Request::post(path);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    send(app.router.clone(), req.body(Body::empty()).unwrap()).await
}

/// Sign in a User over the web and return the `shelf_session=...` cookie.
pub async fn session_for(app: &TestApp, google: &FakeGoogle, sub: &str, email: &str) -> String {
    let res = web_login(app, google, IdToken::new(sub, email)).await;
    cookie_pair(&res, "shelf_session").expect("sign-in should set a session cookie")
}

/// Insert a plain member directly, then sign in as them over mobile; returns
/// a bearer token. Stands in for the Invitation flow (#9).
pub async fn member_with_bearer(app: &TestApp, sub: &str, email: &str) -> String {
    sqlx::query(
        "INSERT INTO users (id, email, google_sub, role, created_at) VALUES ($1, $2, $3, 'member', now())",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(email)
    .bind(sub)
    .execute(&app.db)
    .await
    .unwrap();
    let google_token = IdToken::new(sub, email)
        .aud(super::google::MOBILE_AUD)
        .sign();
    let res = mobile_login(app, &google_token).await;
    assert_eq!(res.status(), 200);
    super::json_body(res).await["token"]
        .as_str()
        .unwrap()
        .to_string()
}
