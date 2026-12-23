-- Release C of the Authors expand/contract: an Edition's Authors are its rows
-- in edition_authors. Release B (#256) is deployed and neither reads nor writes
-- this column, so no running release misses it.
-- squawk-ignore ban-drop-column
ALTER TABLE editions DROP COLUMN authors;
