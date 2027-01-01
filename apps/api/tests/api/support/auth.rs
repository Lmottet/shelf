//! Helpers that drive the sign-in flows over HTTP, as a browser or the mobile
//! app would.

use axum::{body::Body, http::Request, response::Response};

use super::{
    TestApp, body_bytes,
    google::{FakeGoogle, IdToken},
    send,
};

pub(crate) const WEB_ORIGIN: &str = "http://localhost:5173";

/// What the browser keeps after `/auth/google/start`.
pub(crate) struct Attempt {
    /// `shelf_login=<value>` as a Cookie header value.
    pub cookie: String,
    pub state: String,
    pub nonce: String,
    pub challenge: String,
    pub location: url::Url,
}

pub(crate) fn set_cookies(res: &Response) -> Vec<String> {
    res.headers()
        .get_all("set-cookie")
        .iter()
        .map(|v| v.to_str().unwrap().to_string())
        .collect()
}

/// `name=value` of the first Set-Cookie with this name, as a Cookie header value.
pub(crate) fn cookie_pair(res: &Response, name: &str) -> Option<String> {
    set_cookies(res)
        .into_iter()
        .find(|c| c.starts_with(&format!("{name}=")))
        .map(|c| c.split(';').next().unwrap().to_string())
}

pub(crate) fn location(res: &Response) -> String {
    res.headers()["location"].to_str().unwrap().to_string()
}

pub(crate) async fn start(app: &TestApp, redirect: Option<&str>) -> Attempt {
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
            .map_or_else(|| panic!("no {k} in {location}"), |(_, v)| v.into_owned())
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

pub(crate) async fn callback(
    app: &TestApp,
    cookie: Option<&str>,
    code: &str,
    state: &str,
) -> Response {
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
pub(crate) async fn web_login(app: &TestApp, google: &FakeGoogle, token: IdToken) -> Response {
    let attempt = start(app, None).await;
    complete(app, google, &attempt, token).await
}

pub(crate) async fn complete(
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

pub(crate) async fn get_with(app: &TestApp, path: &str, header: (&str, &str)) -> Response {
    send(
        app.router.clone(),
        Request::get(path)
            .header(header.0, header.1)
            .body(Body::empty())
            .unwrap(),
    )
    .await
}

pub(crate) async fn post_with(app: &TestApp, path: &str, headers: &[(&str, &str)]) -> Response {
    let mut req = Request::post(path);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    send(app.router.clone(), req.body(Body::empty()).unwrap()).await
}

/// Sign in a User over the web and return the `shelf_session=...` cookie.
pub(crate) async fn session_for(
    app: &TestApp,
    google: &FakeGoogle,
    sub: &str,
    email: &str,
) -> String {
    let res = web_login(app, google, IdToken::new(sub, email)).await;
    cookie_pair(&res, "shelf_session").expect("sign-in should set a session cookie")
}

/// Create a User through the production `users::create` (skipping only the
/// Invitation and Google steps) and give them a bearer-token Session; returns
/// the raw token.
pub(crate) async fn bearer_for(app: &TestApp, sub: &str, email: &str, role: &str) -> String {
    let role = match role {
        "admin" => shelf_api::auth::Role::Admin,
        "member" => shelf_api::auth::Role::Member,
        other => panic!("unknown role {other}"),
    };
    let mut tx = app.db.begin().await.unwrap();
    let new = shelf_api::users::NewUser {
        email,
        google_sub: sub,
        google_name: None,
        role,
    };
    let id = shelf_api::users::create(&mut tx, new, app.state.clock.now())
        .await
        .unwrap()
        .expect("the test User's email and sub are free");
    tx.commit().await.unwrap();
    join_test_club(
        app,
        id.to_string().parse().unwrap(),
        role == shelf_api::auth::Role::Admin,
    )
    .await;
    shelf_api::auth::sessions::create(&app.state, id, shelf_api::auth::sessions::Kind::Mobile)
        .await
        .unwrap()
        .token
}

/// The Book club every User [`bearer_for`] makes is in, organised by the
/// Admins: their Circle, unless a test takes them out of it.
pub(crate) const TEST_CLUB: &str = "01900000-0000-7000-8000-00000000c10b";

pub(crate) async fn join_test_club(app: &TestApp, user: uuid::Uuid, organiser: bool) {
    sqlx::query(
        "INSERT INTO book_clubs (id, name, created_at, updated_at)
         VALUES ($1::uuid, 'Test club', $2, $2) ON CONFLICT (id) DO NOTHING",
    )
    .bind(TEST_CLUB)
    .bind(app.state.clock.now())
    .execute(&app.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO book_club_people (club_id, user_id, organiser, joined_at)
         VALUES ($1::uuid, $2, $3, $4)",
    )
    .bind(TEST_CLUB)
    .bind(user)
    .bind(organiser)
    .bind(app.state.clock.now())
    .execute(&app.db)
    .await
    .unwrap();
}

/// The web sign-in was refused: back to the sign-in page, without a Session.
pub(crate) fn assert_sign_in_refused(res: &Response) {
    assert_eq!(res.status(), 303);
    assert_eq!(location(res), "http://localhost:5173/login?error=1");
    assert!(
        cookie_pair(res, "shelf_session").is_none(),
        "session issued"
    );
}

/// Everything a client can observe about a failure, minus per-request noise.
pub(crate) async fn describe_failure(res: Response) -> (u16, Vec<(String, String)>, Vec<u8>) {
    let status = res.status().as_u16();
    let mut headers: Vec<(String, String)> = res
        .headers()
        .iter()
        .filter(|(k, _)| !matches!(k.as_str(), "date" | "x-request-id"))
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap().to_string()))
        .collect();
    headers.sort();
    (status, headers, body_bytes(res).await)
}

/// The contract's paths starting with `prefix` that answer `method`.
pub(crate) fn openapi_paths(method: &str, prefix: &str) -> Vec<String> {
    let contract: serde_json::Value =
        serde_json::from_str(include_str!("../../../../../openapi.json")).unwrap();
    contract["paths"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(path, item)| {
            path.starts_with(prefix) && item.get(method.to_lowercase()).is_some()
        })
        .map(|(path, _)| path.clone())
        .collect()
}
