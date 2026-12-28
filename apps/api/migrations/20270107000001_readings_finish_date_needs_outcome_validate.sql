-- Check the existing Readings against finish_date_needs_outcome. Takes a SHARE
-- UPDATE EXCLUSIVE lock, so reads and writes go on meanwhile.
ALTER TABLE readings VALIDATE CONSTRAINT finish_date_needs_outcome;
