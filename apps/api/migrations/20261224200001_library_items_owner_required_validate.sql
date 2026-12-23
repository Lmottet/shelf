-- Check the existing Library Items against library_items_user_id_present. Takes
-- a SHARE UPDATE EXCLUSIVE lock, so reads and writes go on meanwhile.
ALTER TABLE library_items VALIDATE CONSTRAINT library_items_user_id_present;
