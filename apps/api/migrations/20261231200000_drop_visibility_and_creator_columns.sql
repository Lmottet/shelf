-- The contract step of #346's expand/contract. The release before this one
-- neither reads nor writes these columns, so no running release misses them.
-- A manual Edition that lost an ISBN collision loses the ISBN kept aside.
-- squawk-ignore ban-drop-column
ALTER TABLE libraries DROP COLUMN visibility;
-- squawk-ignore ban-drop-column
ALTER TABLE editions DROP COLUMN manual_isbn13;
-- squawk-ignore ban-drop-column
ALTER TABLE editions DROP COLUMN created_by;
