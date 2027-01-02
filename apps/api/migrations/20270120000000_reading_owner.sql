-- A Reading says whose it is, and a Sitting cannot belong to anyone else; one
-- User's Sittings cannot overlap. The owner is the item's: a trigger writes
-- it, whoever inserts the Reading, so no statement has to.
--
-- Expand only. Rows the previous release writes satisfy every rule, which the
-- API already held.

-- `=` on a uuid inside an exclusion constraint.
CREATE EXTENSION IF NOT EXISTS btree_gist;

ALTER TABLE readings ADD COLUMN user_id uuid;

CREATE FUNCTION readings_fill_owner() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    SELECT user_id INTO NEW.user_id FROM library_items WHERE id = NEW.library_item_id;
    RETURN NEW;
END
$$;

CREATE TRIGGER readings_fill_owner
    BEFORE INSERT OR UPDATE OF library_item_id, user_id ON readings
    FOR EACH ROW
    EXECUTE FUNCTION readings_fill_owner();

UPDATE readings r SET user_id = i.user_id
FROM library_items i WHERE i.id = r.library_item_id;

-- NOT VALID here, validated by the next migration in its own transaction.
ALTER TABLE readings
    ADD CONSTRAINT readings_user_id_present CHECK (user_id IS NOT NULL) NOT VALID;
ALTER TABLE readings
    ADD CONSTRAINT readings_owner
    FOREIGN KEY (library_item_id, user_id) REFERENCES library_items (id, user_id)
    ON DELETE CASCADE NOT VALID;
-- Small table; CONCURRENTLY cannot run in the migration's transaction.
-- squawk-ignore disallowed-unique-constraint
ALTER TABLE readings ADD CONSTRAINT readings_id_user_id UNIQUE (id, user_id);

ALTER TABLE sittings
    ADD CONSTRAINT sittings_owner
    FOREIGN KEY (reading_id, user_id) REFERENCES readings (id, user_id)
    ON DELETE CASCADE NOT VALID;
-- Half open, as the API's own check: one may start where another ends, and a
-- running one takes everything after its start. Cannot be added NOT VALID.
ALTER TABLE sittings
    ADD CONSTRAINT sittings_no_overlap
    EXCLUDE USING gist (user_id WITH =, tstzrange(started_at, ended_at) WITH &&);
