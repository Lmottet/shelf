-- Check the existing Library Items. Takes a SHARE UPDATE EXCLUSIVE lock, so
-- reads and writes go on meanwhile.
ALTER TABLE library_items VALIDATE CONSTRAINT library_items_reading_status;
