-- A Loan to a User outlives them, as a Loan to their name. `loans.borrower_id`
-- has no ON DELETE action: without this a User named on a Loan could not be
-- removed. It runs before the cascades that delete the User's own items.

CREATE FUNCTION loans_keep_borrower_name() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    UPDATE loans
    SET counterparty_name = OLD.display_name::text,
        borrower_id = NULL,
        borrower_item_id = NULL,
        updated_at = now()
    WHERE borrower_id = OLD.id;
    RETURN OLD;
END
$$;

CREATE TRIGGER users_keep_borrower_name
    BEFORE DELETE ON users
    FOR EACH ROW
    EXECUTE FUNCTION loans_keep_borrower_name();
