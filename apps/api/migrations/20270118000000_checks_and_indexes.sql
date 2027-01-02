-- Rules the API already holds, now held by the database, and two indexes for
-- queries that had none. Rows the previous release writes satisfy every one.
--
-- Small tables; CONCURRENTLY cannot run in the migration's transaction.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX authors_author_key_idx ON authors (author_key(match_key));
-- The Session purge's other arm: `sessions_last_used_at_idx` serves only one.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX sessions_created_at_idx ON sessions (created_at);

-- NOT VALID here, validated by the next migration in its own transaction.
ALTER TABLE meetings
    ADD CONSTRAINT meetings_club_id_present CHECK (club_id IS NOT NULL) NOT VALID;
ALTER TABLE meetings
    ADD CONSTRAINT meetings_changes_have_a_time
    CHECK (changed_at IS NOT NULL OR NOT (changed_start OR changed_place OR changed_link))
    NOT VALID;
ALTER TABLE quotes
    ADD CONSTRAINT quotes_comment_length CHECK (char_length(comment) <= 20000) NOT VALID;
ALTER TABLE tags
    ADD CONSTRAINT tags_name_length CHECK (char_length(name::text) <= 50) NOT VALID;
