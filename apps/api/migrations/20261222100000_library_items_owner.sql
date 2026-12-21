-- Put the owner on each Library Item, so "this item is the User's" is one
-- column and not a join every query must remember. A Library belongs to one
-- User, so the owner is the Library's, and a foreign key on the pair keeps
-- the copy from ever disagreeing with it.
--
-- Expand step: the column is nullable while the previous release, which
-- does not set it, still runs; the trigger fills it in for that release's
-- INSERTs. A later release adds NOT NULL and drops the trigger.

-- Target of the pair foreign key. libraries.id is already unique, so this
-- cannot fail; the index is built first so the constraint only adopts it.
CREATE UNIQUE INDEX libraries_id_user_id ON libraries (id, user_id);
ALTER TABLE libraries ADD CONSTRAINT libraries_id_user_id UNIQUE USING INDEX libraries_id_user_id;

ALTER TABLE library_items ADD COLUMN user_id uuid;

UPDATE library_items i SET user_id = l.user_id FROM libraries l WHERE l.id = i.library_id;

-- NOT VALID here, validated by the next migration in its own transaction,
-- so the check of existing rows does not hold this one's locks. Removing a
-- User still removes their items through library_id's own cascade.
ALTER TABLE library_items
    ADD CONSTRAINT library_items_owner FOREIGN KEY (library_id, user_id)
    REFERENCES libraries (id, user_id) ON DELETE CASCADE NOT VALID;

CREATE INDEX library_items_user_id ON library_items (user_id);

CREATE FUNCTION library_items_fill_owner() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.user_id IS NULL THEN
        SELECT user_id INTO NEW.user_id FROM libraries WHERE id = NEW.library_id;
    END IF;
    RETURN NEW;
END
$$;

CREATE TRIGGER library_items_fill_owner
    BEFORE INSERT ON library_items
    FOR EACH ROW EXECUTE FUNCTION library_items_fill_owner();
