-- Progress entries: where a User stands in a Reading on a given day (spec
-- #168). Expand only: a new table the previous release never reads.

CREATE TABLE progress_entries (
    id         uuid PRIMARY KEY,
    reading_id uuid NOT NULL REFERENCES readings (id) ON DELETE CASCADE,
    -- Fixed when the entry is written, from the Edition's Format.
    unit       text NOT NULL CHECK (unit IN ('page', 'chapter', 'remaining_minutes')),
    position   integer NOT NULL CHECK (position >= 0),
    -- `on` on the wire; ON is reserved in SQL.
    logged_on  date NOT NULL,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL
);

CREATE INDEX progress_entries_reading_idx
    ON progress_entries (reading_id, logged_on DESC, created_at DESC);
