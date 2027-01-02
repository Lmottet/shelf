-- Check the existing Loans. Takes a SHARE UPDATE EXCLUSIVE lock, so reads and
-- writes go on meanwhile.
ALTER TABLE loans VALIDATE CONSTRAINT loans_borrowers_item;

-- The wider key above does what this one did, and checks the owner.
-- squawk-ignore ban-drop-constraint
ALTER TABLE loans DROP CONSTRAINT loans_borrower_item_id_fkey;
