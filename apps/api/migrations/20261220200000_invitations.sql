-- Invitations (GLOSSARY.md): an email an Admin has allowed to join.
-- Expand-only: a new table. Redeemed at first Google login (see auth::signin).

CREATE TABLE invitations (
    id          uuid PRIMARY KEY,
    email       citext NOT NULL,
    status      text   NOT NULL CHECK (status IN ('pending', 'accepted', 'revoked')),
    invited_at  timestamptz NOT NULL,
    -- Both survive the Admin's or User's removal as NULL.
    invited_by  uuid REFERENCES users (id) ON DELETE SET NULL,
    accepted_at timestamptz,
    accepted_by uuid REFERENCES users (id) ON DELETE SET NULL,
    CHECK ((status = 'accepted') = (accepted_at IS NOT NULL))
);

-- At most one live (pending) Invitation per email; revoked and accepted rows
-- are history, so re-inviting after a revoke inserts a fresh row.
CREATE UNIQUE INDEX invitations_one_pending_per_email
    ON invitations (email) WHERE status = 'pending';
