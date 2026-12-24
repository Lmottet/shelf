-- Quotes: passages a User copies into one of their Library Items. Expand-only:
-- a new table the previous release never reads.

CREATE TABLE quotes (
    id              uuid PRIMARY KEY,
    library_item_id uuid NOT NULL REFERENCES library_items (id) ON DELETE CASCADE,
    text            text NOT NULL
                    CONSTRAINT quotes_text_not_blank CHECK (btrim(text) <> '')
                    CONSTRAINT quotes_text_length CHECK (char_length(text) <= 1000),
    location_kind   text CONSTRAINT quotes_location_kind CHECK (location_kind IN ('page', 'chapter')),
    location_number integer
                    CONSTRAINT quotes_location_number CHECK (location_number BETWEEN 1 AND 100000),
    -- Seen by its owner only.
    comment         text,
    spoiler         boolean NOT NULL DEFAULT false,
    -- When the Quote was captured.
    created_at      timestamptz NOT NULL,
    updated_at      timestamptz NOT NULL,
    CONSTRAINT quotes_location_whole CHECK ((location_kind IS NULL) = (location_number IS NULL))
);

CREATE INDEX quotes_item_idx ON quotes (library_item_id);
