-- How long an Edition is, when anyone knows: pages, chapters and minutes of
-- audio. Expand only: the previous release names its columns and leaves these
-- null.
--
-- NOT VALID here, validated by the next migration in its own transaction,
-- so the check of existing rows does not hold this one's locks.
ALTER TABLE editions
    ADD COLUMN page_count integer,
    ADD COLUMN chapter_count integer,
    ADD COLUMN duration_minutes integer;
ALTER TABLE editions
    ADD CONSTRAINT editions_page_count_range
    CHECK (page_count BETWEEN 1 AND 100000) NOT VALID;
ALTER TABLE editions
    ADD CONSTRAINT editions_chapter_count_range
    CHECK (chapter_count BETWEEN 1 AND 10000) NOT VALID;
ALTER TABLE editions
    ADD CONSTRAINT editions_duration_minutes_range
    CHECK (duration_minutes BETWEEN 1 AND 100000) NOT VALID;
