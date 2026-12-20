-- Reading status gains `abandoned` (DNF): a latest Reading that was abandoned
-- is no longer folded into not_started. Redefines the view from the readings
-- migration; same columns, so the previous release keeps working.
--
-- Latest: the Reading with the newest start date (or finish date when it has
-- no start date); a Reading with no dates at all counts as newest. Ties go to
-- the most recently created.
--
-- Status: no Readings -> not_started; latest has no finish date -> reading;
-- latest finished -> finished; latest abandoned -> abandoned.
CREATE OR REPLACE VIEW library_item_reading_status AS
SELECT i.id AS library_item_id,
       CASE
           WHEN r.id IS NULL THEN 'not_started'
           WHEN r.finished_on IS NULL THEN 'reading'
           WHEN r.outcome = 'abandoned' THEN 'abandoned'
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
