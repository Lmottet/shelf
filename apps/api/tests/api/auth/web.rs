//! Web sign-in against a fake Google.

use super::*;

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn admin_from_admin_emails_signs_in_without_an_invitation(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let res = web_login(
        &app,
        &google,
        IdToken::new("sub-admin", "Admin@Example.com"),
    )
    .await;
    assert_signed_in(&res);

    let cookie = cookie_pair(&res, "shelf_session").unwrap();
    let me = get_with(&app, "/me", ("cookie", &cookie)).await;
    assert_eq!(me.status(), 200);
    let me = json_body(me).await;
    assert_eq!(me["role"], "admin");
    assert_eq!(me["email"], ADMIN_EMAIL);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn session_cookie_is_httponly_lax_and_scoped(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let res = web_login(&app, &google, IdToken::new("sub-admin", ADMIN_EMAIL)).await;
    let cookie = set_cookies(&res)
        .into_iter()
        .find(|c| c.starts_with("shelf_session="))
        .unwrap();
    for attr in ["HttpOnly", "SameSite=Lax", "Path=/", "Max-Age="] {
        assert!(cookie.contains(attr), "{attr} missing in {cookie}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_stranger_is_refused_and_nothing_is_created(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let res = web_login(&app, &google, IdToken::new("sub-x", "stranger@example.com")).await;
    assert_sign_in_refused(&res);
    assert_eq!(count(&app, "users").await, 0);
    assert_eq!(count(&app, "sessions").await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn bad_id_tokens_are_refused(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let cases: Vec<(&str, IdToken, bool)> = vec![
        (
            "wrong aud",
            IdToken::new("s", ADMIN_EMAIL).aud("someone-else"),
            false,
        ),
        (
            "wrong iss",
            IdToken::new("s", ADMIN_EMAIL).iss("https://evil.example"),
            false,
        ),
        ("expired", IdToken::new("s", ADMIN_EMAIL).expired(), false),
        (
            "unverified email",
            IdToken::new("s", ADMIN_EMAIL).unverified(),
            false,
        ),
        (
            "wrong nonce",
            IdToken::new("s", ADMIN_EMAIL).nonce("not-the-nonce"),
            false,
        ),
        ("bad signature", IdToken::new("s", ADMIN_EMAIL), true),
    ];
    for (name, token, mangle) in cases {
        let attempt = start(&app, None).await;
        let mut token = token;
        if token.nonce.is_none() {
            token.nonce = Some(attempt.nonce.clone());
        }
        let signed = if mangle {
            token.sign_badly()
        } else {
            token.sign()
        };
        let code = google.authorize(&attempt.challenge, signed);
        let res = callback(&app, Some(&attempt.cookie), &code, &attempt.state).await;
        assert_sign_in_refused(&res);
        assert_eq!(count(&app, "users").await, 0, "{name} created a user");
    }
    // Sanity: the same flow with a good token works, so the above failed for the stated reason.
    assert_signed_in(&web_login(&app, &google, IdToken::new("s", ADMIN_EMAIL)).await);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn state_mismatch_missing_cookie_and_replay_are_refused(pool: PgPool) {
    let (app, google) = setup(pool).await;

    // state mismatch
    let a = start(&app, None).await;
    let code = google.authorize(
        &a.challenge,
        IdToken::new("s", ADMIN_EMAIL).nonce(&a.nonce).sign(),
    );
    assert_sign_in_refused(&callback(&app, Some(&a.cookie), &code, "forged-state").await);

    // the attempt was consumed by that failure: even the right state is dead now
    assert_sign_in_refused(&callback(&app, Some(&a.cookie), &code, &a.state).await);

    // no attempt cookie at all
    let b = start(&app, None).await;
    let code = google.authorize(
        &b.challenge,
        IdToken::new("s", ADMIN_EMAIL).nonce(&b.nonce).sign(),
    );
    assert_sign_in_refused(&callback(&app, None, &code, &b.state).await);

    // single use: a successful callback cannot be replayed
    let c = start(&app, None).await;
    let res = complete(&app, &google, &c, IdToken::new("s", ADMIN_EMAIL)).await;
    assert_signed_in(&res);
    let code = google.authorize(
        &c.challenge,
        IdToken::new("s", ADMIN_EMAIL).nonce(&c.nonce).sign(),
    );
    assert_sign_in_refused(&callback(&app, Some(&c.cookie), &code, &c.state).await);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn pkce_mismatch_is_refused(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let first = start(&app, None).await;
    let second = start(&app, None).await;
    // A code issued against the first attempt's challenge, presented with the
    // second attempt's cookie and state: Google rejects the code_verifier.
    let code = google.authorize(
        &first.challenge,
        IdToken::new("s", ADMIN_EMAIL).nonce(&second.nonce).sign(),
    );
    assert_sign_in_refused(&callback(&app, Some(&second.cookie), &code, &second.state).await);
    assert_eq!(count(&app, "users").await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn login_attempts_expire_after_ten_minutes(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let inside = start(&app, None).await;
    app.clock
        .advance(time::Duration::minutes(9) + time::Duration::seconds(50));
    let res = complete(&app, &google, &inside, IdToken::new("s", ADMIN_EMAIL)).await;
    assert_signed_in(&res);

    let outside = start(&app, None).await;
    app.clock
        .advance(time::Duration::minutes(10) + time::Duration::seconds(10));
    let res = complete(&app, &google, &outside, IdToken::new("s", ADMIN_EMAIL)).await;
    assert_sign_in_refused(&res);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn start_redirects_to_google_with_pkce_and_only_allowlisted_return_paths(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let a = start(&app, None).await;
    let q: std::collections::HashMap<_, _> = a.location.query_pairs().into_owned().collect();
    assert_eq!(a.location.host_str(), Some("accounts.google.com"));
    assert_eq!(q["response_type"], "code");
    assert_eq!(q["client_id"], CLIENT_ID);
    assert_eq!(
        q["redirect_uri"],
        "http://localhost:8080/auth/google/callback"
    );
    assert_eq!(q["scope"], "openid email profile");
    assert_eq!(q["code_challenge_method"], "S256");
    let set = a.cookie.clone();
    assert!(set.starts_with("shelf_login="));

    // allow-listed path is honoured, anything else (open redirect) falls back to "/"
    let ok = start(&app, Some("/library")).await;
    let res = complete(&app, &google, &ok, IdToken::new("s", ADMIN_EMAIL)).await;
    assert_eq!(location(&res), "http://localhost:5173/library");
    let profile = start(&app, Some("/profile")).await;
    let res = complete(&app, &google, &profile, IdToken::new("s", ADMIN_EMAIL)).await;
    assert_eq!(location(&res), "http://localhost:5173/profile");
    for evil in [
        // Once listed, never an address of the web app.
        "/settings",
        "/libraries",
        "https://evil.example/",
        "//evil.example",
        "/not-allowed",
        "javascript:alert(1)",
    ] {
        let bad = start(&app, Some(evil)).await;
        let res = complete(&app, &google, &bad, IdToken::new("s", ADMIN_EMAIL)).await;
        assert_eq!(location(&res), "http://localhost:5173/", "{evil}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn later_sign_ins_match_the_google_sub_not_the_email(pool: PgPool) {
    let (app, google) = setup(pool).await;
    assert_signed_in(&web_login(&app, &google, IdToken::new("sub-admin", ADMIN_EMAIL)).await);
    // Same Google identity, changed email (not an Admin email any more).
    let res = web_login(
        &app,
        &google,
        IdToken::new("sub-admin", "renamed@example.com"),
    )
    .await;
    assert_signed_in(&res);
    assert_eq!(count(&app, "users").await, 1);
    let cookie = cookie_pair(&res, "shelf_session").unwrap();
    let me = json_body(get_with(&app, "/me", ("cookie", &cookie)).await).await;
    assert_eq!(me["role"], "admin", "role is not re-evaluated");
    // Every login gets a fresh Session.
    assert_eq!(count(&app, "sessions").await, 2);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_email_already_bound_to_another_identity_is_refused(pool: PgPool) {
    let (app, google) = setup(pool).await;
    assert_signed_in(&web_login(&app, &google, IdToken::new("sub-1", ADMIN_EMAIL)).await);
    assert_sign_in_refused(&web_login(&app, &google, IdToken::new("sub-2", ADMIN_EMAIL)).await);
    assert_eq!(count(&app, "users").await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_callback_failures_are_byte_identical_and_slow(pool: PgPool) {
    let (app, google) = setup(pool).await;
    let mut seen = Vec::new();
    for token in [
        IdToken::new("s", "stranger@example.com"),
        IdToken::new("s", ADMIN_EMAIL).unverified(),
        IdToken::new("s", ADMIN_EMAIL).aud("other"),
        IdToken::new("s", ADMIN_EMAIL).expired(),
    ] {
        let attempt = start(&app, None).await;
        let started = Instant::now();
        let res = complete(&app, &google, &attempt, token).await;
        assert!(
            started.elapsed() >= Duration::from_millis(250),
            "no failure floor"
        );
        seen.push(describe_failure(res).await);
    }
    // forged state too
    let attempt = start(&app, None).await;
    let res = callback(&app, Some(&attempt.cookie), "x", "forged").await;
    seen.push(describe_failure(res).await);
    for other in &seen[1..] {
        assert_eq!(&seen[0], other);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_successful_sign_in_is_not_delayed(pool: PgPool) {
    // Loose on purpose: the fastest of a few tries, so a loaded CI box cannot fail it.
    let (app, google) = setup(pool).await;
    let mut fastest = Duration::MAX;
    for _ in 0..3 {
        let attempt = start(&app, None).await;
        let token = IdToken::new("s", ADMIN_EMAIL).nonce(&attempt.nonce).sign();
        let code = google.authorize(&attempt.challenge, token);
        let started = Instant::now();
        let res = callback(&app, Some(&attempt.cookie), &code, &attempt.state).await;
        fastest = fastest.min(started.elapsed());
        assert_signed_in(&res);
    }
    assert!(
        fastest < Duration::from_millis(250),
        "success was padded: {fastest:?}"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn cookies_are_secure_only_when_the_api_is_served_over_https(pool: PgPool) {
    for (url, secure) in [
        ("https://api.example.com", true),
        ("http://localhost:8080", false),
    ] {
        let app = TestApp::with_env(pool.clone(), &[("PUBLIC_API_URL", url)]).await;
        let google = FakeGoogle::mount(&app).await;
        let started = send(
            app.router.clone(),
            Request::get("/auth/google/start")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        let signed_in = web_login(&app, &google, IdToken::new("sub-admin", ADMIN_EMAIL)).await;
        assert_signed_in(&signed_in);
        let session = cookie_pair(&signed_in, "shelf_session").unwrap();
        let out = post_with(
            &app,
            "/auth/logout",
            &[("cookie", &session), ("origin", WEB_ORIGIN)],
        )
        .await;
        assert_eq!(out.status(), 204);

        let cookies: Vec<String> = [&started, &signed_in, &out]
            .into_iter()
            .flat_map(set_cookies)
            .collect();
        assert!(cookies.len() >= 3, "{cookies:?}");
        for cookie in cookies {
            let has = cookie.split("; ").any(|a| a == "Secure");
            assert_eq!(has, secure, "{url}: {cookie}");
        }
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn starting_a_sign_in_forgets_expired_login_attempts(pool: PgPool) {
    let (app, _google) = setup(pool.clone()).await;
    start(&app, None).await;
    app.clock.advance(time::Duration::minutes(5));
    start(&app, None).await;
    app.clock.advance(time::Duration::minutes(6));
    start(&app, None).await;

    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM login_attempts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 2, "the first expired, the second is still live");
}
