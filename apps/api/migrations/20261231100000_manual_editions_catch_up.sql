-- The rows the release before `manual_editions_shared` wrote while that one was
-- deploying: the same takeover, by the same rule. From this release on nothing
-- reads or writes `manual_isbn13` or `created_by` (the one still running while it
-- deploys does), so once it has replaced that one #350 can drop them.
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

UPDATE editions SET created_by = NULL WHERE created_by IS NOT NULL;
