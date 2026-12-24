-- Meetings of the book club, written by Admins and read by everyone.
-- Expand-only: a new table the previous release never reads.

CREATE TABLE meetings (
    id              uuid PRIMARY KEY,
    starts_at       timestamptz NOT NULL,
    ends_at         timestamptz CONSTRAINT meetings_ends_after_start CHECK (ends_at > starts_at),
    place           text
                    CONSTRAINT meetings_place_not_blank CHECK (btrim(place) <> '')
                    CONSTRAINT meetings_place_length CHECK (char_length(place) <= 200),
    -- An absolute http(s) URL; the API checks its shape.
    link            text CONSTRAINT meetings_link_length CHECK (char_length(link) <= 2000),
    description     text
                    CONSTRAINT meetings_description_length CHECK (char_length(description) <= 2000),
    -- Who announced it, so the announcement skips them. Not an owner: the
    -- Meeting outlives them, and NULL skips nobody.
    created_by      uuid REFERENCES users (id) ON DELETE SET NULL,
    -- The announcement instant.
    created_at      timestamptz NOT NULL,
    -- When the current start was set.
    schedule_set_at timestamptz NOT NULL,
    -- The last change of start, place or link, and which of them it touched.
    changed_at      timestamptz,
    changed_start   boolean NOT NULL DEFAULT false,
    changed_place   boolean NOT NULL DEFAULT false,
    changed_link    boolean NOT NULL DEFAULT false,
    cancelled_at    timestamptz,
    updated_at      timestamptz NOT NULL
);

CREATE INDEX meetings_starts_at_idx ON meetings (starts_at);
