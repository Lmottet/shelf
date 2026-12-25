-- Let a Library Item be borrowed. The previous release already decodes the
-- value.
--
-- NOT VALID here, next to the old CHECK, and validated by the next migration
-- in its own transaction, which drops the old one.
ALTER TABLE library_items
    ADD CONSTRAINT library_items_ownership_values
    CHECK (ownership IN ('owned', 'borrowed', 'wishlist')) NOT VALID;
