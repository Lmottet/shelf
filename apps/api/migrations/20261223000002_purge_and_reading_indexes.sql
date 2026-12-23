-- The purges of expired Login attempts and idle Sessions.
CREATE INDEX login_attempts_expires_at_idx ON login_attempts (expires_at);
CREATE INDEX sessions_last_used_at_idx ON sessions (last_used_at);

-- The Readings of one Library Item in the order reading_rank numbers them,
-- latest first.
CREATE INDEX readings_latest_idx ON readings
    (library_item_id, (COALESCE(started_on, finished_on)) DESC NULLS FIRST, created_at DESC, id DESC);
