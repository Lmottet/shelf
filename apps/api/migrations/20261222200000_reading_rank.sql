-- Which Reading of a Library Item is the latest, spelled once: rank 1 is the
-- latest (an open Reading first, then by start or finish date, then by
-- creation). The status view reads rank 1, and the Readings list orders by
-- rank, so the two can never disagree about which Reading is current.
CREATE VIEW reading_rank AS
SELECT id,
       library_item_id,
       row_number() OVER (
           PARTITION BY library_item_id
           ORDER BY COALESCE(started_on, finished_on) DESC NULLS FIRST, created_at DESC, id DESC
       ) AS rank
FROM readings;

-- Same columns as before, so the previous release reads it unchanged.
CREATE OR REPLACE VIEW library_item_reading_status AS
SELECT i.id AS library_item_id,
       CASE
           WHEN r.id IS NULL THEN 'not_started'
           WHEN r.finished_on IS NULL THEN 'reading'
           WHEN r.outcome = 'abandoned' THEN 'abandoned'
           ELSE 'finished'
       END AS status
FROM library_items i
LEFT JOIN (
    SELECT r.id, r.library_item_id, r.finished_on, r.outcome
    FROM readings r JOIN reading_rank k ON k.id = r.id
    WHERE k.rank = 1
) r ON r.library_item_id = i.id;
