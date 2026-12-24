-- Who is coming to a Meeting. No row is no Answer. Expand-only: a new table the
-- previous release never reads.

CREATE TABLE meeting_answers (
    meeting_id   uuid NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    user_id      uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    going        boolean NOT NULL,
    -- Whether an Admin set it last, on the User's behalf.
    set_by_admin boolean NOT NULL,
    updated_at   timestamptz NOT NULL,
    PRIMARY KEY (meeting_id, user_id)
);

-- For the cascade from a removed User.
CREATE INDEX meeting_answers_user_id_idx ON meeting_answers (user_id);
