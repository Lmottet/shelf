-- Check the existing rows. Takes a SHARE UPDATE EXCLUSIVE lock, so reads and
-- writes go on meanwhile.
ALTER TABLE meetings VALIDATE CONSTRAINT meetings_club_id_present;
ALTER TABLE meetings VALIDATE CONSTRAINT meetings_changes_have_a_time;
ALTER TABLE quotes VALIDATE CONSTRAINT quotes_comment_length;
ALTER TABLE tags VALIDATE CONSTRAINT tags_name_length;

-- The validated CHECK proves there is no NULL, so this does not scan the table.
-- squawk-ignore adding-not-nullable-field
ALTER TABLE meetings ALTER COLUMN club_id SET NOT NULL;
-- NOT NULL now holds the same guarantee.
-- squawk-ignore ban-drop-constraint
ALTER TABLE meetings DROP CONSTRAINT meetings_club_id_present;
