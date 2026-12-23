-- Back the app's length limits, counted as the app counts them: characters,
-- except the cover URL, which is bytes. The previous release already enforces
-- each of them, so it keeps working. An Edition's title gets no CHECK yet: the
-- previous release has no limit on it.
--
-- NOT VALID here, validated by the next migration in its own transaction,
-- so the check of existing rows does not hold this one's locks.
ALTER TABLE users
    ADD CONSTRAINT users_display_name_length
    CHECK (char_length(display_name::text) <= 40) NOT VALID;
ALTER TABLE tag_suggestions
    ADD CONSTRAINT tag_suggestions_name_length CHECK (char_length(name) <= 50) NOT VALID;
ALTER TABLE tag_suggestions
    ADD CONSTRAINT tag_suggestions_note_length CHECK (char_length(note) <= 1000) NOT VALID;
ALTER TABLE library_items
    ADD CONSTRAINT library_items_notes_length CHECK (char_length(notes) <= 20000) NOT VALID;
ALTER TABLE editions
    ADD CONSTRAINT editions_cover_url_length CHECK (octet_length(cover_url) <= 2048) NOT VALID;
