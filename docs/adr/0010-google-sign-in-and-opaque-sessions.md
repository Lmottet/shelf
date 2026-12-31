---
status: accepted
---

# Google sign-in by invitation, and opaque Sessions kept in Postgres

**Context**: Only invited people may join, a Session must be revocable at once, and one API serves a
web app and a mobile app.

**Decision**:

- **Web**: the API drives the authorization-code flow with PKCE, `state` and `nonce`. A single-use
  Login attempt (10 minutes) holds them behind an `HttpOnly` cookie. The callback sets the Session
  cookie and returns only to an allow-listed path of the web app.
- **Mobile**: the app signs in natively and posts Google's ID token to `POST /auth/google/mobile`,
  which answers with a bearer token. The token's audience is the **web** client ID. The library in
  use cannot send a nonce, so the endpoint takes one only when offered.
- **Verification**: `jsonwebtoken` with a cached JWKS (`apps/api/src/auth/google.rs`) for both:
  signature, `iss`, `aud`, `exp` against the app `Clock`, `email_verified`, nonce.
- **Sessions**: 32 random bytes; only their SHA-256 is stored. Cookie (`SameSite=Lax`, `Secure`,
  host-only) and bearer header are two transports for the same row, and a bearer header wins. 30
  days idle, 180 days at most. Revoking deletes the row. No JWTs of our own.
- **Who gets in**: the Google `sub` identifies a User. Email matters only when no User has the `sub`:
  at first sign-in, a verified address listed in `ADMIN_EMAILS` (two at most) becomes an Admin, any
  other needs a pending Invitation, redeemed in the same transaction that creates the User.
- **Lock-out**: an Admin can disable a User who is not an Admin, which ends their Sessions and
  refuses sign-in and the bot, and can change their email, which releases the `sub`: the first
  sign-in carrying the new address takes over the same User. Sign-in and both changes lock the
  User row, so no Session is started behind a change. This is the answer to a hijacked or lost
  Google account that keeps what the User recorded, where removal would not.
- **Closed by default**: every route is registered under a `Policy` (`access.rs`) saying who may
  call it; a route without one answers 500.
- **CSRF**: unsafe methods must carry the web `Origin`, except bearer calls and the mobile exchange,
  which have no ambient credentials to abuse. CORS allows only the web origin. No CSRF tokens.
- **Uniform failures**: every sign-in refusal (not invited, revoked, unverified email, bad token)
  looks the same and takes at least 300 ms, so nobody can probe who is invited. Google being
  unreachable is not a refusal and says so. Nor is a disabled User told the same: their own Google
  account, already proven, gets "disabled".
- **Admins** cannot be removed or demoted, and a database trigger enforces it. Taking an address out
  of `ADMIN_EMAILS` does not demote; that needs manual SQL with the trigger disabled.

**Why**: an opaque token looked up in the database can be revoked immediately, and the lookup costs
nothing at this scale. `jsonwebtoken` replaced the planned `openidconnect` because a mobile ID token
comes from the native app, not from a login this server started, and needs no discovery.

**Considered**: `openidconnect`; a Google button posting an ID token on the web (needs client
JavaScript); JWT Sessions (no instant revocation); hosted auth such as Clerk or Auth0 (another
vendor, and its own invitation model).

**Consequences**: PKCE, `state`, `nonce` and `email_verified` are our code to keep right; tests
cover them against a fake Google (`apps/api/tests/api/support/google.rs`). Every authenticated
request reads the database. Local development uses its own Google OAuth client.

## How to evaluate this yourself

Walk Google's "Verify the Google ID token" checklist (signature, `aud`, `iss`, `exp`) and RFC 9700
(state, PKCE, exact redirect URIs) against the code. The tests must reject a wrong `aud`, an expired
token and a bad signature. To compare, read `openidconnect`'s `examples/google.rs`, adding PKCE and
`email_verified`, and check that crate's maintainers and last release (ADR 0008 says how).
