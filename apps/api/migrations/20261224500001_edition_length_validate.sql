-- Check the existing rows against the Length ranges (added NOT VALID by the
-- previous migration). Takes a SHARE UPDATE EXCLUSIVE lock, so reads and
-- writes go on meanwhile.
ALTER TABLE editions VALIDATE CONSTRAINT editions_page_count_range;
ALTER TABLE editions VALIDATE CONSTRAINT editions_chapter_count_range;
ALTER TABLE editions VALIDATE CONSTRAINT editions_duration_minutes_range;
