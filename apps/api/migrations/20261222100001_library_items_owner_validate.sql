-- Check the existing Library Items against library_items_owner (added NOT VALID
-- by the previous migration). Takes a SHARE UPDATE EXCLUSIVE lock, so reads and
-- writes go on meanwhile.
ALTER TABLE library_items VALIDATE CONSTRAINT library_items_owner;
