-- Check the existing rows against the length limits (added NOT VALID by the
-- previous migration). Takes a SHARE UPDATE EXCLUSIVE lock, so reads and
-- writes go on meanwhile.
ALTER TABLE users VALIDATE CONSTRAINT users_display_name_length;
ALTER TABLE tag_suggestions VALIDATE CONSTRAINT tag_suggestions_name_length;
ALTER TABLE tag_suggestions VALIDATE CONSTRAINT tag_suggestions_note_length;
ALTER TABLE library_items VALIDATE CONSTRAINT library_items_notes_length;
ALTER TABLE editions VALIDATE CONSTRAINT editions_cover_url_length;
