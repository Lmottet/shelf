-- The validated CHECK proves there is no NULL, so this does not scan the table.
-- squawk-ignore adding-not-nullable-field
ALTER TABLE library_items ALTER COLUMN user_id SET NOT NULL;

-- NOT NULL now holds the same guarantee.
-- squawk-ignore ban-drop-constraint
ALTER TABLE library_items DROP CONSTRAINT library_items_user_id_present;

-- The trigger only filled user_id for the release before library_items_owner.
-- NOT NULL refuses a missing owner, library_items_owner a wrong one.
DROP TRIGGER library_items_fill_owner ON library_items;
-- Nothing but that trigger called it.
-- squawk-ignore ban-drop-function
DROP FUNCTION library_items_fill_owner();
