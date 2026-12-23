-- Authors, release B (spec #144): link the Editions that have author strings
-- and no Authors, which the release before the Authors expand created while
-- that one was being deployed. From this release on nothing writes
-- `editions.authors`.

-- The app's lock on writing Authors, which the running release takes. A
-- statement of its own, so the next one sees what the previous holder
-- committed.
SELECT pg_advisory_xact_lock(hashtextextended('shelf.authors', 0));

-- A name is read as the backfill read it: trimmed, cut to the 500 characters
-- an Author's name may have, trimmed again, then matched. It joins the oldest
-- Author with its match key; a key nobody has gets one Author, named as on the
-- oldest of these Editions.
WITH names AS (
    SELECT e.id AS edition_id,
           e.created_at,
           n.ord,
           cut.name,
           match_key(cut.name) AS key
    FROM editions e
    CROSS JOIN LATERAL unnest(e.authors) WITH ORDINALITY AS n (name, ord)
    CROSS JOIN LATERAL (
        SELECT regexp_replace(
                   left(regexp_replace(n.name COLLATE pg_catalog.pg_c_utf8, '^\s+', ''), 500),
                   '\s+$', '') AS name
    ) AS cut
    WHERE match_key(cut.name) <> ''
      AND NOT EXISTS (SELECT 1 FROM edition_authors l WHERE l.edition_id = e.id)
),
known AS (
    SELECT DISTINCT ON (match_key) id, match_key
    FROM authors
    WHERE match_key IN (SELECT key FROM names)
    ORDER BY match_key, created_at, id
),
created AS (
    INSERT INTO authors (id, name, created_at, updated_at)
    SELECT uuidv7(), first.name, now(), now()
    FROM (SELECT DISTINCT ON (key) key, name
          FROM names
          ORDER BY key, created_at, edition_id, ord) AS first
    WHERE NOT EXISTS (SELECT 1 FROM known k WHERE k.match_key = first.key)
    RETURNING id, match_key
),
matched AS (
    SELECT id, match_key FROM known
    UNION ALL
    SELECT id, match_key FROM created
),
places AS (
    SELECT edition_id, key, min(ord) AS ord FROM names GROUP BY edition_id, key
)
INSERT INTO edition_authors (edition_id, author_id, position)
SELECT p.edition_id,
       m.id,
       row_number() OVER (PARTITION BY p.edition_id ORDER BY p.ord)
FROM places p
JOIN matched m ON m.match_key = p.key;
