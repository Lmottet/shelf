-- Check the existing rows. Takes a SHARE UPDATE EXCLUSIVE lock, so reads and
-- writes go on meanwhile.
ALTER TABLE readings VALIDATE CONSTRAINT readings_user_id_present;
ALTER TABLE readings VALIDATE CONSTRAINT readings_owner;
ALTER TABLE sittings VALIDATE CONSTRAINT sittings_owner;
-- The validated CHECK proves there is no NULL, so this does not scan the table.
-- squawk-ignore adding-not-nullable-field
ALTER TABLE readings ALTER COLUMN user_id SET NOT NULL;
-- NOT NULL now holds the same guarantee.
-- squawk-ignore ban-drop-constraint
ALTER TABLE readings DROP CONSTRAINT readings_user_id_present;
