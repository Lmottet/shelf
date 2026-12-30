-- Sittings can be paused, and stopping one says where you are.
-- Expand only: new tables the previous release never reads.

-- One row per Pause, kept so that they can be counted later.
CREATE TABLE sitting_pauses (
    id         uuid PRIMARY KEY,
    sitting_id uuid NOT NULL REFERENCES sittings (id) ON DELETE CASCADE,
    paused_at  timestamptz NOT NULL,
    -- Null while paused.
    resumed_at timestamptz,
    CONSTRAINT sitting_pauses_times_check CHECK (resumed_at >= paused_at)
);

CREATE UNIQUE INDEX sitting_pauses_open_key ON sitting_pauses (sitting_id)
    WHERE resumed_at IS NULL;
CREATE INDEX sitting_pauses_sitting_idx ON sitting_pauses (sitting_id);

-- The Progress entry saved when a Sitting ended.
CREATE TABLE sitting_entries (
    sitting_id uuid PRIMARY KEY REFERENCES sittings (id) ON DELETE CASCADE,
    entry_id   uuid NOT NULL REFERENCES progress_entries (id) ON DELETE CASCADE
);

CREATE INDEX sitting_entries_entry_idx ON sitting_entries (entry_id);

-- Progress entries that finishing a Reading added by itself: they go again
-- when the Reading is no longer finished.
CREATE TABLE finish_entries (
    entry_id uuid PRIMARY KEY REFERENCES progress_entries (id) ON DELETE CASCADE
);
