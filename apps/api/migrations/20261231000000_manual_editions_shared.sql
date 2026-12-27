-- A manual Edition is like any other one; only `source` still says where it
-- came from (ADR 0014). Its ISBN takes the shared slot and it has no creator.
-- The previous release reads a row without a creator as a shared Edition, and
-- the rows it writes meanwhile still satisfy every constraint left. Such a row
-- is taken over, and `manual_isbn13` and `created_by` are dropped, by #350.

-- Both only relax what may be written.
-- squawk-ignore ban-drop-constraint
ALTER TABLE editions DROP CONSTRAINT manual_has_creator;
-- squawk-ignore ban-drop-constraint
ALTER TABLE editions DROP CONSTRAINT manual_never_uses_shared_isbn;

-- Two Users could give their own manual Editions one ISBN. The oldest takes it,
-- unless a provider's Edition already holds it; the others keep theirs aside.
UPDATE editions e
SET isbn13 = e.manual_isbn13, manual_isbn13 = NULL
FROM (
    SELECT DISTINCT ON (manual_isbn13) id
    FROM editions
    WHERE manual_isbn13 IS NOT NULL
    ORDER BY manual_isbn13, created_at, id
) oldest
WHERE e.id = oldest.id
  AND NOT EXISTS (SELECT 1 FROM editions o WHERE o.isbn13 = e.manual_isbn13);

UPDATE editions SET created_by = NULL WHERE source = 'manual';
