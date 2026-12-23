-- Back the 500-character Edition title limit. The previous release already
-- enforces it, so it keeps working.
--
-- Titles stored before the limit are cut to 500 characters, with no space
-- left at either end.
UPDATE editions SET title = btrim(left(btrim(title), 500)) WHERE char_length(title) > 500;

-- NOT VALID here, validated by the next migration in its own transaction,
-- so the check of existing rows does not hold this one's locks.
ALTER TABLE editions
    ADD CONSTRAINT editions_title_length CHECK (char_length(title) <= 500) NOT VALID;
