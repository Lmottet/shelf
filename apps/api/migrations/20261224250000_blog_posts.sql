-- Blog Posts (spec #160: expand). A new table only: the previous release never
-- reads it.

CREATE TABLE blog_posts (
    id           uuid PRIMARY KEY,
    -- RESTRICT: the byline outlives a demotion, so the Posts go first.
    author_id    uuid NOT NULL REFERENCES users (id) ON DELETE RESTRICT,
    status       text NOT NULL CHECK (status IN ('draft', 'published')),
    title        text NOT NULL CONSTRAINT blog_posts_title_not_blank CHECK (btrim(title) <> '')
                 CONSTRAINT blog_posts_title_length CHECK (char_length(title) <= 200),
    slug         text NOT NULL CONSTRAINT blog_posts_slug_key UNIQUE
                 CONSTRAINT blog_posts_slug_shape CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$')
                 CONSTRAINT blog_posts_slug_length CHECK (char_length(slug) <= 80),
    excerpt      text CONSTRAINT blog_posts_excerpt_length
                 CHECK (btrim(excerpt) <> '' AND char_length(excerpt) <= 300),
    -- The stored excerpt, or the start of the body: derived on every save.
    list_excerpt text NOT NULL,
    body         text NOT NULL CONSTRAINT blog_posts_body_length
                 CHECK (char_length(body) <= 100000),
    language     text NOT NULL CHECK (language IN ('fr', 'en')),
    rating       smallint CHECK (rating BETWEEN 1 AND 5),
    -- Set by the first publish, never cleared.
    published_at timestamptz CHECK (status = 'draft' OR published_at IS NOT NULL),
    edited_at    timestamptz NOT NULL,
    created_at   timestamptz NOT NULL
);

CREATE INDEX blog_posts_author_idx ON blog_posts (author_id);
