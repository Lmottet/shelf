-- Reading goals: what a User aims to read in a calendar year. Expand-only: a
-- new table the previous release never reads.

CREATE TABLE reading_goals (
    user_id    uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    year       integer NOT NULL
               CONSTRAINT reading_goals_year CHECK (year BETWEEN 1 AND 9999),
    unit       text NOT NULL CONSTRAINT reading_goals_unit CHECK (unit IN ('books', 'pages')),
    target     integer NOT NULL,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL,
    PRIMARY KEY (user_id, year),
    CONSTRAINT reading_goals_target CHECK (
        target >= 1 AND target <= CASE unit WHEN 'books' THEN 10000 ELSE 10000000 END
    )
);
