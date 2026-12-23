-- Contract step for library_items.user_id (#42): every release since
-- library_items_owner sets it on INSERT. First a CHECK, NOT VALID here and
-- validated by the next migration, so SET NOT NULL can later skip its scan
-- instead of blocking reads for it.
ALTER TABLE library_items
    ADD CONSTRAINT library_items_user_id_present CHECK (user_id IS NOT NULL) NOT VALID;
