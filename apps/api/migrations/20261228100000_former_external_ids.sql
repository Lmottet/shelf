-- The external ids a merge drops, so that a later lookup under one finds the
-- survivor instead of creating the duplicate again (#260). New tables only: the
-- previous release never reads them.
--
-- An id that is also an Author's or a Series' own belongs to that one: the
-- previous release, still running during the deploy, can create it.

CREATE TABLE author_former_ids (
    -- An Open Library id (`OL…A`) or a Wikidata id (`Q…`): never alike.
    external_id text PRIMARY KEY,
    author_id   uuid NOT NULL REFERENCES authors (id) ON DELETE CASCADE
);

CREATE INDEX author_former_ids_author_idx ON author_former_ids (author_id);

CREATE TABLE series_former_keys (
    ol_series_key text PRIMARY KEY,
    series_id     uuid NOT NULL REFERENCES series (id) ON DELETE CASCADE
);

CREATE INDEX series_former_keys_series_idx ON series_former_keys (series_id);
