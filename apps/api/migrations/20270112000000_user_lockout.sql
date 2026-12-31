-- An Admin can disable a User and move them to another Google account.
-- Expand only, and every existing row stays as it is: enabled, with the Google
-- account it signed in with. The previous release reads neither change; it
-- ignores `disabled_at`, so rolling back lets disabled Users sign in again.

ALTER TABLE users ADD COLUMN disabled_at timestamptz;

-- Null once an Admin changes the User's email, until they sign in with the
-- account of the new one.
-- The previous release never reads google_sub out of a row, it only searches by it.
-- squawk-ignore ban-drop-not-null
ALTER TABLE users ALTER COLUMN google_sub DROP NOT NULL;
