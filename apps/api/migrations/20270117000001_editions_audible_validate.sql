-- Check the existing Editions against the wider CHECK (every value the old one
-- allowed passes), then drop the old one and take over its name.
ALTER TABLE editions VALIDATE CONSTRAINT editions_source_values;

-- What it guarantees still holds through the wider one.
-- squawk-ignore ban-drop-constraint
ALTER TABLE editions DROP CONSTRAINT editions_source_check;

-- No query names it; the tests do.
-- squawk-ignore renaming-object
ALTER TABLE editions RENAME CONSTRAINT editions_source_values TO editions_source_check;
