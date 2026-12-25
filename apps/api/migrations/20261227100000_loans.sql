-- Loans: a book passing between two people, from an owned Library Item (lent)
-- or onto a borrowed one (received). Expand-only: a constraint and a table the
-- previous release never reads.

-- Target of the pair foreign key. library_items.id is already unique, so this
-- cannot fail; the index is built first so the constraint only adopts it.
CREATE UNIQUE INDEX library_items_id_user_id ON library_items (id, user_id);
ALTER TABLE library_items
    ADD CONSTRAINT library_items_id_user_id UNIQUE USING INDEX library_items_id_user_id;

CREATE TABLE loans (
    id                uuid PRIMARY KEY,
    library_item_id   uuid NOT NULL,
    -- The item's owner, which the foreign key on the pair keeps true.
    user_id           uuid NOT NULL,
    direction         text NOT NULL
                      CONSTRAINT loans_direction CHECK (direction IN ('lent', 'received')),
    -- The User borrowing on an in-app Loan.
    borrower_id       uuid REFERENCES users (id),
    -- Someone outside the app, as typed.
    counterparty_name text
                      CONSTRAINT loans_counterparty_name_length
                      CHECK (char_length(counterparty_name) BETWEEN 1 AND 100),
    -- The borrower's own borrowed Library Item.
    borrower_item_id  uuid REFERENCES library_items (id) ON DELETE SET NULL,
    started_on        date,
    returned_on       date,
    created_at        timestamptz NOT NULL,
    updated_at        timestamptz NOT NULL,
    CONSTRAINT loans_item FOREIGN KEY (library_item_id, user_id)
        REFERENCES library_items (id, user_id) ON DELETE CASCADE,
    CONSTRAINT loans_one_counterparty CHECK (num_nonnulls(borrower_id, counterparty_name) = 1),
    CONSTRAINT loans_received_from_a_name CHECK (direction <> 'received' OR borrower_id IS NULL),
    CONSTRAINT loans_borrower_item CHECK (borrower_item_id IS NULL OR borrower_id IS NOT NULL),
    CONSTRAINT loans_dates CHECK (returned_on >= started_on)
);

-- At most one open Loan per item.
CREATE UNIQUE INDEX loans_one_open ON loans (library_item_id) WHERE returned_on IS NULL;
CREATE INDEX loans_borrower_id ON loans (borrower_id) WHERE borrower_id IS NOT NULL;
CREATE INDEX loans_borrower_item_id ON loans (borrower_item_id) WHERE borrower_item_id IS NOT NULL;
