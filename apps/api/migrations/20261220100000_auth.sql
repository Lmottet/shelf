-- Users, Sessions and Login attempts (GLOSSARY.md). Expand-only: new tables.
-- Invitations (#9) and Libraries (#11) reference users and arrive later.

CREATE TABLE users (
    id           uuid PRIMARY KEY,
    -- Verified Google email at first sign-in; lookups afterwards use google_sub.
    email        citext NOT NULL UNIQUE,
    google_sub   text   NOT NULL UNIQUE,
    -- Google profile name, only used to pre-fill the display-name choice.
    google_name  text,
    -- Chosen by the User, never auto-assigned; unique case-insensitively.
    display_name citext UNIQUE,
    role         text   NOT NULL CHECK (role IN ('admin', 'member')),
    created_at   timestamptz NOT NULL
);

-- Admin accounts cannot be removed or demoted through the app. Operators who
-- really must (e.g. an email dropped from ADMIN_EMAILS) disable this trigger
-- in a manual SQL session.
CREATE FUNCTION protect_admin_users() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'admin users cannot be removed' USING ERRCODE = 'restrict_violation';
    END IF;
    IF NEW.role <> 'admin' THEN
        RAISE EXCEPTION 'admin users cannot be demoted' USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER users_protect_admin_update
    BEFORE UPDATE OF role ON users
    FOR EACH ROW WHEN (OLD.role = 'admin')
    EXECUTE FUNCTION protect_admin_users();
CREATE TRIGGER users_protect_admin_delete
    BEFORE DELETE ON users
    FOR EACH ROW WHEN (OLD.role = 'admin')
    EXECUTE FUNCTION protect_admin_users();

-- One table for web cookies and mobile bearer tokens. Only the SHA-256 of the
-- 32-byte token is stored. Idle (30 d from last_used_at) and absolute (180 d
-- from created_at) expiry are computed against the app Clock; revoking a
-- Session deletes its row.
CREATE TABLE sessions (
    id           uuid PRIMARY KEY,
    user_id      uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    token_hash   bytea NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
    kind         text  NOT NULL CHECK (kind IN ('web', 'mobile')),
    created_at   timestamptz NOT NULL,
    last_used_at timestamptz NOT NULL
);
CREATE INDEX sessions_user_id_idx ON sessions (user_id);

-- A started Google sign-in: single use, ~10 minutes. The browser holds only a
-- random id (hashed here) in a small HttpOnly cookie.
CREATE TABLE login_attempts (
    id            uuid PRIMARY KEY,
    token_hash    bytea NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
    state         text  NOT NULL,
    nonce         text  NOT NULL,
    pkce_verifier text  NOT NULL,
    redirect_path text  NOT NULL,
    created_at    timestamptz NOT NULL,
    expires_at    timestamptz NOT NULL
);
