-- ISBNs no provider knew, so scans skip the providers for 7 days.
-- Expand-only: a new table the previous release never reads.

CREATE TABLE isbn_lookup_miss (
    isbn13    text PRIMARY KEY CHECK (isbn13 ~ '^97[89][0-9]{10}$'),
    missed_at timestamptz NOT NULL
);
