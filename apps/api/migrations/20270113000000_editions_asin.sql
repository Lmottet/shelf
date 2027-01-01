-- Audible's identifier of an audio Edition made or accepted from a User's
-- export, so that one book is found again. Expand only: existing rows have
-- none, and the previous release names its columns.
ALTER TABLE editions ADD COLUMN asin text;
ALTER TABLE editions
    ADD CONSTRAINT editions_asin_check CHECK (asin ~ '^[0-9A-Z]{10}$') NOT VALID;
CREATE UNIQUE INDEX editions_asin_key ON editions (asin);
