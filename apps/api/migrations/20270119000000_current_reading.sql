-- A Library Item keeps its current Reading and its Reading status, so that a
-- list of items reads them instead of ranking every Reading there is. A trigger
-- on `readings` writes both, whoever writes the Reading: the previous release
-- too. `reading_rank` still says which Reading is current.
--
-- Expand only: `library_item_reading_status` stays for the previous release.
ALTER TABLE library_items
    ADD COLUMN current_reading_id uuid,
    ADD COLUMN reading_status text NOT NULL DEFAULT 'not_started';

-- Takes the item first, then reads: each statement of a function sees what was
-- committed while the one before it waited.
CREATE FUNCTION library_items_hold_current_reading(item uuid) RETURNS void
    LANGUAGE plpgsql AS $$
DECLARE
    current_id uuid;
    status text := 'not_started';
BEGIN
    PERFORM 1 FROM library_items WHERE id = item FOR NO KEY UPDATE;
    SELECT r.id,
           CASE
               WHEN r.outcome IS NULL THEN 'reading'
               WHEN r.outcome = 'abandoned' THEN 'abandoned'
               ELSE 'finished'
           END
    INTO current_id, status
    FROM reading_rank k
    JOIN readings r ON r.id = k.id
    WHERE k.library_item_id = item AND k.rank = 1;
    -- Not `updated_at`: the item itself has not changed.
    UPDATE library_items
    SET current_reading_id = current_id,
        reading_status = COALESCE(status, 'not_started')
    WHERE id = item
      AND (current_reading_id, reading_status)
          IS DISTINCT FROM (current_id, COALESCE(status, 'not_started'));
END
$$;

CREATE FUNCTION readings_hold_current() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP <> 'INSERT' THEN
        PERFORM library_items_hold_current_reading(OLD.library_item_id);
    END IF;
    IF TG_OP <> 'DELETE' THEN
        PERFORM library_items_hold_current_reading(NEW.library_item_id);
    END IF;
    RETURN NULL;
END
$$;

CREATE TRIGGER readings_hold_current
    AFTER INSERT OR UPDATE OR DELETE ON readings
    FOR EACH ROW
    EXECUTE FUNCTION readings_hold_current();

-- What is there already. After the trigger, so that no write falls between.
UPDATE library_items i
SET current_reading_id = s.reading_id,
    reading_status = s.status
FROM library_item_reading_status s
WHERE s.library_item_id = i.id AND s.reading_id IS NOT NULL;

-- NOT VALID here, validated by the next migration in its own transaction.
ALTER TABLE library_items
    ADD CONSTRAINT library_items_reading_status
    CHECK (reading_status IN ('not_started', 'reading', 'finished', 'abandoned')
           AND (reading_status = 'not_started') = (current_reading_id IS NULL)) NOT VALID;

-- Who is reading what. Small table; CONCURRENTLY cannot run in the migration's
-- transaction.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX library_items_reading_idx ON library_items (user_id)
    WHERE reading_status = 'reading';
