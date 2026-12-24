-- Expo push tokens, one per mobile Session: the token goes when its Session
-- does. Expand-only: a new table the previous release never reads.

CREATE TABLE push_tokens (
    session_id uuid PRIMARY KEY REFERENCES sessions (id) ON DELETE CASCADE,
    -- On one Session at most: a phone never gets a push twice.
    token      text NOT NULL
               CONSTRAINT push_tokens_token_key UNIQUE
               CONSTRAINT push_tokens_token_length CHECK (char_length(token) <= 255),
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL
);
