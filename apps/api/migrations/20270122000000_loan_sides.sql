-- One open Loan per Library Item, whichever side of it the item is on. A Loan
-- names up to two items, the one it is recorded on and the borrower's, and an
-- index on one column cannot speak for both. `loan_sides` has a row for each,
-- written by a trigger from `loans` and by nothing else.
--
-- Also: the linked item is the borrower's.
--
-- Expand only. Rows the previous release writes satisfy both rules, which the
-- API already held.
CREATE TABLE loan_sides (
    loan_id uuid    NOT NULL REFERENCES loans (id) ON DELETE CASCADE,
    -- No foreign key: checking one would lock the item while the Loan is held,
    -- against the lock order. The rows go with their Loan, and `loans` already
    -- references both items.
    item_id uuid    NOT NULL,
    open    boolean NOT NULL,
    PRIMARY KEY (loan_id, item_id)
);

CREATE UNIQUE INDEX loan_sides_one_open ON loan_sides (item_id) WHERE open;

CREATE FUNCTION loans_hold_sides() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM loan_sides WHERE loan_id = NEW.id;
    INSERT INTO loan_sides (loan_id, item_id, open)
    SELECT NEW.id, side.item_id, NEW.returned_on IS NULL
    FROM (VALUES (NEW.library_item_id), (NEW.borrower_item_id)) AS side (item_id)
    WHERE side.item_id IS NOT NULL;
    RETURN NULL;
END
$$;

CREATE TRIGGER loans_hold_sides
    AFTER INSERT OR UPDATE OF library_item_id, borrower_item_id, returned_on ON loans
    FOR EACH ROW
    EXECUTE FUNCTION loans_hold_sides();

INSERT INTO loan_sides (loan_id, item_id, open)
SELECT l.id, side.item_id, l.returned_on IS NULL
FROM loans l
CROSS JOIN LATERAL (VALUES (l.library_item_id), (l.borrower_item_id)) AS side (item_id)
WHERE side.item_id IS NOT NULL;

-- NOT VALID here, validated by the next migration in its own transaction.
ALTER TABLE loans
    ADD CONSTRAINT loans_borrowers_item
    FOREIGN KEY (borrower_item_id, borrower_id) REFERENCES library_items (id, user_id)
    ON DELETE SET NULL (borrower_item_id) NOT VALID;
