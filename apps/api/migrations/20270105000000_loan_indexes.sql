-- Loans by item, open or not, and by owner: the item's Loans, an owner's Loans
-- and the cascade from a Library Item. `loans_one_open` covers open ones only.
CREATE INDEX loans_item_idx ON loans (library_item_id, user_id);
CREATE INDEX loans_user_id_idx ON loans (user_id);

-- A prefix of readings_current_idx. Small table; CONCURRENTLY cannot run in the
-- migration's transaction.
-- squawk-ignore require-concurrent-index-deletion
DROP INDEX readings_item_idx;
