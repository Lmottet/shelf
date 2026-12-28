-- The status view also answers which Reading is current, so a query for items
-- ranks an item's Readings once. The columns are added after the old ones: the
-- previous release reads those unchanged.
CREATE OR REPLACE VIEW library_item_reading_status AS
SELECT i.id AS library_item_id,
       CASE
           WHEN r.id IS NULL THEN 'not_started'
           WHEN r.finished_on IS NULL THEN 'reading'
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
