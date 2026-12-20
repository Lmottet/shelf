-- Libraries (GLOSSARY.md): exactly one per User, private by default.
-- Expand-only: a new table the previous release never reads. A User first
-- signing in while the old release still serves gets no Library from it; the
-- backfill below is idempotent, so re-running it after the deploy fixes that.

CREATE TABLE libraries (
    id         uuid PRIMARY KEY,
    -- Removing a User hard-deletes their Library.
    user_id    uuid NOT NULL UNIQUE REFERENCES users (id) ON DELETE CASCADE,
    visibility text NOT NULL DEFAULT 'private' CHECK (visibility IN ('private', 'visible')),
    created_at timestamptz NOT NULL
);

-- Existing Users get their Library. Ids are UUID v7 (48-bit millisecond
-- timestamp from the User's created_at, version nibble 7, random rest), built
-- by hand because uuidv7() only exists from Postgres 18.
INSERT INTO libraries (id, user_id, visibility, created_at)
SELECT
    encode(
        set_byte(
            overlay(
                uuid_send(gen_random_uuid())
                PLACING substring(int8send((extract(epoch FROM u.created_at) * 1000)::bigint) FROM 3 FOR 6)
                FROM 1 FOR 6
            ),
            6,
            (get_byte(uuid_send(gen_random_uuid()), 6) & 15) | 112
        ),
        'hex'
    )::uuid,
    u.id,
    'private',
    u.created_at
FROM users u
ON CONFLICT (user_id) DO NOTHING;
