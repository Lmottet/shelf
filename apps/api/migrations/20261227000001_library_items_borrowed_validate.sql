-- Check the existing Library Items against the wider CHECK (every value the
-- old one allowed passes), then drop the old one and take over its name.
ALTER TABLE library_items VALIDATE CONSTRAINT library_items_ownership_values;

-- What it guarantees still holds through the wider one.
-- squawk-ignore ban-drop-constraint
ALTER TABLE library_items DROP CONSTRAINT library_items_ownership_check;

-- No query names it; the previous release's tests do.
-- squawk-ignore renaming-object
ALTER TABLE library_items RENAME CONSTRAINT library_items_ownership_values TO library_items_ownership_check;
