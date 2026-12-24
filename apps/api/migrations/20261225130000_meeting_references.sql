-- References of Meetings (spec #177: expand). A new table only: the previous
-- release never reads it.

CREATE TABLE meeting_references (
    meeting_id uuid NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    -- A deleted target takes its Reference with it, so positions can have gaps.
    position   int NOT NULL CHECK (position >= 1),
    edition_id uuid REFERENCES editions (id) ON DELETE CASCADE,
    series_id  uuid REFERENCES series (id) ON DELETE CASCADE,
    CONSTRAINT meeting_references_one_target
        CHECK (num_nonnulls(edition_id, series_id) = 1),
    -- Deferrable, so one statement may renumber a Meeting's References.
    CONSTRAINT meeting_references_position_key UNIQUE (meeting_id, position)
        DEFERRABLE INITIALLY IMMEDIATE
);

-- One Meeting never repeats a target. Target first: cascades and merges look it
-- up.
CREATE UNIQUE INDEX meeting_references_edition_key
    ON meeting_references (edition_id, meeting_id) WHERE edition_id IS NOT NULL;
CREATE UNIQUE INDEX meeting_references_series_key
    ON meeting_references (series_id, meeting_id) WHERE series_id IS NOT NULL;
