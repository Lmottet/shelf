-- Check the existing rows against the title limit (added NOT VALID by the
-- previous migration). Takes a SHARE UPDATE EXCLUSIVE lock, so reads and
-- writes go on meanwhile.
ALTER TABLE editions VALIDATE CONSTRAINT editions_title_length;
