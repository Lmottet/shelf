-- Sittings: one stretch of reading or listening within a Reading (#563).
-- Expand only: a new table the previous release never reads.

CREATE TABLE sittings (
    id         uuid PRIMARY KEY,
    -- The Reading's owner, repeated here for the one-running-timer index.
    user_id    uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    reading_id uuid NOT NULL REFERENCES readings (id) ON DELETE CASCADE,
    started_at timestamptz NOT NULL,
    -- Null while the timer runs.
    ended_at   timestamptz,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL,
    CONSTRAINT sittings_times_check CHECK (
        ended_at >= started_at AND ended_at - started_at <= interval '24 hours'
    )
);

CREATE UNIQUE INDEX sittings_running_key ON sittings (user_id) WHERE ended_at IS NULL;
CREATE INDEX sittings_user_idx ON sittings (user_id, started_at DESC);
CREATE INDEX sittings_reading_idx ON sittings (reading_id, started_at DESC);
