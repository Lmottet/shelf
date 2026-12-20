-- Readings: one pass through a Library Item. Expand-only: a new table and a
-- view the previous release never reads.

CREATE TABLE readings (
    id              uuid PRIMARY KEY,
    library_item_id uuid NOT NULL REFERENCES library_items (id) ON DELETE CASCADE,
    started_on      date,
    -- No finish date means the Reading is in progress.
    finished_on     date,
    -- How a finished or abandoned Reading ended; set exactly when finished_on is.
    outcome         text CHECK (outcome IN ('finished', 'abandoned')),
    created_at      timestamptz NOT NULL,
    updated_at      timestamptz NOT NULL,
    CONSTRAINT outcome_iff_finish_date CHECK ((finished_on IS NULL) = (outcome IS NULL)),
    CONSTRAINT finish_not_before_start CHECK (started_on IS NULL OR finished_on IS NULL OR finished_on >= started_on)
);

CREATE INDEX readings_item_idx ON readings (library_item_id);

-- The single definition of "latest Reading" and Reading status.
--
-- Latest: the Reading with the newest start date (or finish date when it has
-- no start date); a Reading with no dates at all counts as newest, since it
-- was logged as "reading now". Ties go to the most recently created.
--
-- Status: no Readings, or the latest was abandoned -> not_started; the latest
-- has no finish date -> reading; otherwise finished.
CREATE VIEW library_item_reading_status AS
SELECT i.id AS library_item_id,
       CASE
           WHEN r.id IS NULL THEN 'not_started'
           WHEN r.finished_on IS NULL THEN 'reading'
           WHEN r.outcome = 'finished' THEN 'finished'
           ELSE 'not_started'
       END AS status
FROM library_items i
LEFT JOIN LATERAL (
    SELECT id, finished_on, outcome
    FROM readings
    WHERE library_item_id = i.id
    ORDER BY COALESCE(started_on, finished_on) DESC NULLS FIRST, created_at DESC, id DESC
    LIMIT 1
) r ON true;
