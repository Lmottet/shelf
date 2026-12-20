-- DNF is a first-class status: an `abandoned` Reading no longer needs a finish
-- date. `finished` still does, and a finish date with no outcome still means
-- finished (that default lives in the API).
--
-- Expand-only: the old constraint is relaxed, no column or data changes, and
-- the view keeps its columns. EXPAND-THEN-CONTRACT RISK: the previous release
-- does not understand an abandoned-without-date row (its status view shows
-- `reading`, and it rejects edits to that row with a 422). Deploy code that
-- understands this migration first, and only then let anything write such a
-- row; rolling back to the previous release while such rows exist misreports
-- them.
ALTER TABLE readings DROP CONSTRAINT outcome_iff_finish_date;
ALTER TABLE readings ADD CONSTRAINT finished_needs_finish_date CHECK (
    (finished_on IS NOT NULL AND outcome IS NOT NULL)
    OR (finished_on IS NULL AND (outcome IS NULL OR outcome = 'abandoned'))
);

-- Status: no Readings -> not_started; latest abandoned -> abandoned (with or
-- without a finish date); latest has no finish date -> reading; else finished.
-- "Latest" is unchanged from the previous definition.
CREATE OR REPLACE VIEW library_item_reading_status AS
SELECT i.id AS library_item_id,
       CASE
           WHEN r.id IS NULL THEN 'not_started'
           WHEN r.outcome = 'abandoned' THEN 'abandoned'
           WHEN r.finished_on IS NULL THEN 'reading'
           ELSE 'finished'
       END AS status
FROM library_items i
LEFT JOIN LATERAL (
    SELECT id, finished_on, outcome
    FROM readings
    WHERE library_item_id = i.id
    ORDER BY COALESCE(started_on, finished_on) DESC NULLS FIRST, created_at DESC, id DESC
    LIMIT 1
) r ON true;
