-- The title folded as Author and Series names already are, so that searching
-- and sorting Editions read it instead of folding every title on each query.
-- The previous release neither reads nor writes it. The table is small: the
-- rewrite that fills it is brief.
ALTER TABLE editions
    -- squawk-ignore adding-field-with-default
    ADD COLUMN match_key text NOT NULL GENERATED ALWAYS AS (match_key(title)) STORED;
