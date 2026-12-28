-- A Reading is open exactly when it has no outcome: an outcome without a finish
-- date is a Reading ended on an unknown date (#396). Rows the previous release
-- writes still satisfy the new constraint, the views keep their columns, and
-- existing rows rank and read as before.
ALTER TABLE readings
    ADD CONSTRAINT finish_date_needs_outcome
    CHECK (finished_on IS NULL OR outcome IS NOT NULL) NOT VALID;
-- Relaxed, not lost: the constraint above allows everything this one did.
-- squawk-ignore ban-drop-constraint
ALTER TABLE readings DROP CONSTRAINT outcome_iff_finish_date;

-- Open Readings first, then ended ones by newest start or finish date. An open
-- one with neither date is the newest of its group ("reading now"), an ended
-- one with neither is the oldest of its own.
CREATE OR REPLACE VIEW reading_rank AS
SELECT id,
       library_item_id,
       row_number() OVER (
           PARTITION BY library_item_id
           ORDER BY (outcome IS NULL) DESC,
                    (outcome IS NULL AND COALESCE(started_on, finished_on) IS NULL) DESC,
                    COALESCE(started_on, finished_on) DESC NULLS LAST,
                    created_at DESC, id DESC
       ) AS rank
FROM readings;

CREATE OR REPLACE VIEW library_item_reading_status AS
SELECT i.id AS library_item_id,
       CASE
           WHEN r.id IS NULL THEN 'not_started'
           WHEN r.outcome IS NULL THEN 'reading'
           WHEN r.outcome = 'abandoned' THEN 'abandoned'
           ELSE 'finished'
       END AS status,
       r.id AS reading_id,
       r.started_on,
       r.finished_on,
       r.outcome
FROM library_items i
LEFT JOIN LATERAL (
    SELECT x.id, x.started_on, x.finished_on, x.outcome
    FROM reading_rank k
    JOIN readings x ON x.id = k.id
    WHERE k.library_item_id = i.id AND k.rank = 1
) r ON true;

-- The index in the order reading_rank now numbers them.
CREATE INDEX readings_rank_idx ON readings
    (library_item_id, (outcome IS NULL) DESC,
     (outcome IS NULL AND COALESCE(started_on, finished_on) IS NULL) DESC,
     (COALESCE(started_on, finished_on)) DESC NULLS LAST, created_at DESC, id DESC);
-- Small table; CONCURRENTLY cannot run in the migration's transaction.
-- squawk-ignore require-concurrent-index-deletion
DROP INDEX readings_current_idx;
