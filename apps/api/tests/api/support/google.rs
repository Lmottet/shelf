//! A fake Google: signs ID tokens with a throwaway RSA key (fixture files
//! beside this module; not a secret), serves the matching JWKS and plays the
//! token endpoint, including the PKCE check Google really performs.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use wiremock::{
    Mock, Request, Respond, ResponseTemplate,
    matchers::{method, path},
};

use super::TestApp;

const PRIVATE_KEY_PEM: &str = include_str!("test_rsa_key.pem");
const PUBLIC_MODULUS: &str = include_str!("test_rsa_n.txt");
const KID: &str = "test-key-1";

pub(crate) const CLIENT_ID: &str = "test-client-id";

/// Builder for the claims of a test ID token. Defaults are a valid, verified
/// token for the web client.
#[derive(Clone)]
pub(crate) struct IdToken {
    pub sub: String,
    pub email: String,
    pub email_verified: Value,
    pub aud: String,
    pub iss: String,
    /// Seconds from now (negative = already expired).
    pub exp_in: i64,
    pub nonce: Option<String>,
}

impl IdToken {
    pub(crate) fn new(sub: &str, email: &str) -> Self {
        Self {
            sub: sub.into(),
            email: email.into(),
            email_verified: json!(true),
            aud: CLIENT_ID.into(),
            iss: "https://accounts.google.com".into(),
            exp_in: 3600,
            nonce: None,
        }
    }
    pub(crate) fn aud(mut self, aud: &str) -> Self {
        self.aud = aud.into();
        self
    }
    pub(crate) fn iss(mut self, iss: &str) -> Self {
        self.iss = iss.into();
        self
    }
    pub(crate) fn expired(mut self) -> Self {
        self.exp_in = -3600;
        self
    }
    pub(crate) fn unverified(mut self) -> Self {
        self.email_verified = json!(false);
        self
    }
    pub(crate) fn nonce(mut self, nonce: &str) -> Self {
        self.nonce = Some(nonce.into());
        self
    }

    pub(crate) fn sign(&self) -> String {
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        let mut claims = json!({
            "sub": self.sub,
            "email": self.email,
            "email_verified": self.email_verified,
            "name": "Test Person",
            "aud": self.aud,
            "iss": self.iss,
            "iat": now,
            "exp": now + self.exp_in,
        });
        if let Some(n) = &self.nonce {
            claims["nonce"] = json!(n);
        }
        let mut header = Header::new(Algorithm::RS256);
        header.kid = Some(KID.into());
        let key = EncodingKey::from_rsa_pem(PRIVATE_KEY_PEM.as_bytes()).unwrap();
        jsonwebtoken::encode(&header, &claims, &key).unwrap()
    }

    /// Signed, then with the signature mangled so it no longer verifies.
    pub(crate) fn sign_badly(&self) -> String {
        let good = self.sign();
        let (head, sig) = good.rsplit_once('.').unwrap();
        let mut sig: Vec<u8> = sig.bytes().collect();
        for b in sig.iter_mut().take(8) {
            *b = if *b == b'A' { b'B' } else { b'A' };
        }
        format!("{head}.{}", String::from_utf8(sig).unwrap())
    }
}

/// Maps an authorization code to the PKCE challenge it was issued for and the
/// ID token the token endpoint will return.
#[derive(Clone, Default)]
pub(crate) struct FakeGoogle {
    codes: Arc<Mutex<HashMap<String, (String, String)>>>,
    /// The only `redirect_uri` the token endpoint accepts, as registered at Google.
    redirect_uri: String,
}

impl FakeGoogle {
    /// Serve the JWKS and the token endpoint on `app`'s mock server.
    pub(crate) async fn mount(app: &TestApp) -> Self {
        let mock = &app.mock;
        let redirect_uri = app
            .config
            .public_api_url
            .join("auth/google/callback")
            .unwrap();
        let fake = FakeGoogle {
            redirect_uri: redirect_uri.to_string(),
            ..FakeGoogle::default()
        };
        Mock::given(method("GET"))
            .and(path("/google/jwks"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"keys": [{
                "kty": "RSA", "alg": "RS256", "use": "sig", "kid": KID,
                "n": PUBLIC_MODULUS.trim(), "e": "AQAB",
            }]})))
            .mount(mock)
            .await;
        Mock::given(method("POST"))
            .and(path("/google/token"))
            .respond_with(TokenEndpoint(fake.clone()))
            .mount(mock)
            .await;
        fake
    }

    /// The user "approves" at Google: returns the `code` it redirects back with.
    pub(crate) fn authorize(&self, code_challenge: &str, id_token: String) -> String {
        let mut codes = self.codes.lock().unwrap();
        let code = format!("code-{}", codes.len() + 1);
        codes.insert(code.clone(), (code_challenge.to_string(), id_token));
        code
    }
}

struct TokenEndpoint(FakeGoogle);

impl Respond for TokenEndpoint {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        let form: HashMap<String, String> = url::form_urlencoded::parse(&req.body)
            .into_owned()
            .collect();
        let invalid =
            || ResponseTemplate::new(400).set_body_json(json!({"error": "invalid_grant"}));
        let secret_ok = form.get("client_secret").map(String::as_str) == Some("test-client-secret")
            && form.get("client_id").map(String::as_str) == Some(CLIENT_ID)
            && form.get("grant_type").map(String::as_str) == Some("authorization_code")
            && form.get("redirect_uri") == Some(&self.0.redirect_uri);
        let Some((challenge, id_token)) = form
            .get("code")
            .and_then(|c| self.0.codes.lock().unwrap().get(c).cloned())
        else {
            return invalid();
        };
        let verifier = form.get("code_verifier").cloned().unwrap_or_default();
        let computed = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        if !secret_ok || computed != challenge {
            return invalid();
        }
        ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "unused", "token_type": "Bearer", "expires_in": 3599,
            "id_token": id_token,
        }))
    }
}
