-- Series and the Editions in them (spec #144, release A: expand). New tables
-- only: the previous release never reads them.

CREATE TABLE series (
    id            uuid PRIMARY KEY,
    name          text NOT NULL CONSTRAINT series_name_not_blank CHECK (btrim(name) <> '')
                  CONSTRAINT series_name_length CHECK (char_length(name) <= 500),
    ol_series_key text UNIQUE,
    match_key     text NOT NULL GENERATED ALWAYS AS (match_key(name)) STORED,
    created_at    timestamptz NOT NULL,
    updated_at    timestamptz NOT NULL
);

-- Not unique: creating a Series is never blocked. Hash, since names are only
-- ever matched whole.
CREATE INDEX series_match_key_idx ON series USING hash (match_key);

CREATE TABLE edition_series (
    edition_id          uuid NOT NULL REFERENCES editions (id) ON DELETE CASCADE,
    series_id           uuid NOT NULL REFERENCES series (id) ON DELETE CASCADE,
    -- The Series position in hundredths, so it is exact: 410 is 4.1.
    position_hundredths int CHECK (position_hundredths BETWEEN 0 AND 999999),
    label               text CONSTRAINT edition_series_label_length
                        CHECK (btrim(label) <> '' AND char_length(label) <= 50),
    added_by            uuid REFERENCES users (id) ON DELETE SET NULL,
    created_at          timestamptz NOT NULL,
    updated_at          timestamptz NOT NULL,
    PRIMARY KEY (edition_id, series_id)
);

CREATE INDEX edition_series_series_idx ON edition_series (series_id);
CREATE INDEX edition_series_added_by_idx ON edition_series (added_by);
