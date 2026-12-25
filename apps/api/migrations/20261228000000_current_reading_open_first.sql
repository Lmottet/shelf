-- The current Reading of a Library Item: an open one (no finish date) before
-- any finished or abandoned one, then as before (newest start or finish date,
-- then newest created). Same view columns, so the previous release reads them
-- unchanged and takes the new order with them.
CREATE OR REPLACE VIEW reading_rank AS
SELECT id,
       library_item_id,
       row_number() OVER (
           PARTITION BY library_item_id
           ORDER BY (finished_on IS NULL) DESC,
                    COALESCE(started_on, finished_on) DESC NULLS FIRST,
                    created_at DESC, id DESC
       ) AS rank
FROM readings;

-- The status of one item looks at that item's Readings only: correlated on the
-- window's partition, so the planner filters before it numbers. Joined on the
-- Reading id instead, it ranked every Reading there is.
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
    SELECT x.id, x.finished_on, x.outcome
    FROM reading_rank k
    JOIN readings x ON x.id = k.id
    WHERE k.library_item_id = i.id AND k.rank = 1
) r ON true;

-- The index in the order reading_rank now numbers them.
CREATE INDEX readings_current_idx ON readings
    (library_item_id, (finished_on IS NULL) DESC,
     (COALESCE(started_on, finished_on)) DESC NULLS FIRST, created_at DESC, id DESC);
-- Small table; CONCURRENTLY cannot run in the migration's transaction.
-- squawk-ignore require-concurrent-index-deletion
DROP INDEX readings_latest_idx;
