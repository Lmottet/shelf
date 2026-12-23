-- Authors become shared entities (spec #144, release A: expand).
-- `editions.authors` stays, and the app keeps mirroring the ordered names into
-- it, so the previous release and a rollback still show them.

CREATE EXTENSION IF NOT EXISTS unaccent;

-- The one rule by which two names are the same: accents, case and whitespace
-- are ignored. `public.` and the RETURN body keep it working for pg_restore,
-- which runs with an empty search_path; the collation makes lower() and `\s`
-- behave the same whatever the database's locale.
CREATE FUNCTION match_key(name text) RETURNS text
    LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
    RETURN btrim(regexp_replace(
        lower(public.unaccent('public.unaccent'::regdictionary, normalize(name, NFC))
              COLLATE pg_catalog.pg_c_utf8),
        '\s+', ' ', 'g'));

CREATE TABLE authors (
    id           uuid PRIMARY KEY,
    name         text NOT NULL CONSTRAINT authors_name_not_blank CHECK (btrim(name) <> '')
                 CONSTRAINT authors_name_length CHECK (char_length(name) <= 500),
    ol_author_id text UNIQUE,
    wikidata_id  text UNIQUE,
    match_key    text NOT NULL GENERATED ALWAYS AS (match_key(name)) STORED,
    created_at   timestamptz NOT NULL,
    updated_at   timestamptz NOT NULL
);

-- Not unique: two people may share a name. Hash, since names are only ever
-- matched whole.
CREATE INDEX authors_match_key_idx ON authors USING hash (match_key);

CREATE TABLE edition_authors (
    edition_id uuid NOT NULL REFERENCES editions (id) ON DELETE CASCADE,
    author_id  uuid NOT NULL REFERENCES authors (id) ON DELETE RESTRICT,
    position   int NOT NULL CHECK (position >= 1),
    PRIMARY KEY (edition_id, author_id),
    -- Deferrable, so one statement may renumber an Edition's Authors.
    CONSTRAINT edition_authors_position_key UNIQUE (edition_id, position)
        DEFERRABLE INITIALLY IMMEDIATE
);

CREATE INDEX edition_authors_author_idx ON edition_authors (author_id);

-- Backfill: one Author per match key, named as on the oldest Edition that has
-- it; a name repeated on one Edition keeps its first place. `editions.authors`
-- had no length limit, so a name is cut to the 500 characters an Author's may
-- have, and matched as cut.
WITH names AS (
    SELECT e.id AS edition_id,
           e.created_at,
           n.ord,
           cut.name,
           match_key(cut.name) AS key
    FROM editions e
    CROSS JOIN LATERAL unnest(e.authors) WITH ORDINALITY AS n (name, ord)
    -- Trimmed, cut, then trimmed again: the cut may end on a space.
    CROSS JOIN LATERAL (
        SELECT regexp_replace(
                   left(regexp_replace(n.name COLLATE pg_catalog.pg_c_utf8, '^\s+', ''), 500),
                   '\s+$', '') AS name
    ) AS cut
    WHERE match_key(cut.name) <> ''
),
created AS (
    INSERT INTO authors (id, name, created_at, updated_at)
    SELECT uuidv7(), first.name, now(), now()
    FROM (SELECT DISTINCT ON (key) key, name
          FROM names
          ORDER BY key, created_at, edition_id, ord) AS first
    RETURNING id, match_key
),
places AS (
    SELECT edition_id, key, min(ord) AS ord FROM names GROUP BY edition_id, key
)
INSERT INTO edition_authors (edition_id, author_id, position)
SELECT p.edition_id,
       c.id,
       row_number() OVER (PARTITION BY p.edition_id ORDER BY p.ord)
FROM places p
JOIN created c ON c.match_key = p.key;
