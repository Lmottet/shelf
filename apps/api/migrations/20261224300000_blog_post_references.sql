-- References of Blog Posts (spec #160: expand). A new table only: the previous
-- release never reads it.

CREATE TABLE blog_post_references (
    post_id    uuid NOT NULL REFERENCES blog_posts (id) ON DELETE CASCADE,
    -- A deleted target takes its Reference with it, so positions can have gaps.
    position   int NOT NULL CHECK (position >= 1),
    edition_id uuid REFERENCES editions (id) ON DELETE CASCADE,
    series_id  uuid REFERENCES series (id) ON DELETE CASCADE,
    author_id  uuid REFERENCES authors (id) ON DELETE CASCADE,
    CONSTRAINT blog_post_references_one_target
        CHECK (num_nonnulls(edition_id, series_id, author_id) = 1),
    -- Deferrable, so one statement may renumber a Post's References.
    CONSTRAINT blog_post_references_position_key UNIQUE (post_id, position)
        DEFERRABLE INITIALLY IMMEDIATE
);

-- One Post never repeats a target. Target first: cascades and merges look it up.
CREATE UNIQUE INDEX blog_post_references_edition_key
    ON blog_post_references (edition_id, post_id) WHERE edition_id IS NOT NULL;
CREATE UNIQUE INDEX blog_post_references_series_key
    ON blog_post_references (series_id, post_id) WHERE series_id IS NOT NULL;
CREATE UNIQUE INDEX blog_post_references_author_key
    ON blog_post_references (author_id, post_id) WHERE author_id IS NOT NULL;
