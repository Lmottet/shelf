-- Moods: a marker on Tags. Expand-only: the previous release neither reads
-- the column nor writes it, and its inserts take the default.
ALTER TABLE tags ADD COLUMN is_mood boolean NOT NULL DEFAULT false;
