-- Blog images and the Poster (spec #160: expand). A new table and two nullable
-- columns: the previous release reads and writes none of them.

CREATE TABLE blog_images (
    id             uuid PRIMARY KEY,
    post_id        uuid NOT NULL REFERENCES blog_posts (id) ON DELETE CASCADE,
    object_key     text NOT NULL CONSTRAINT blog_images_object_key UNIQUE,
    content_type   text NOT NULL CHECK (content_type IN ('image/png', 'image/jpeg', 'image/webp')),
    declared_bytes bigint NOT NULL CHECK (declared_bytes BETWEEN 1 AND 5242880),
    -- Null until the upload has been checked.
    confirmed_at   timestamptz,
    created_at     timestamptz NOT NULL,
    -- Target of the Poster's pair foreign key, and the index on post_id.
    CONSTRAINT blog_images_post_id_id UNIQUE (post_id, id)
);

ALTER TABLE blog_posts ADD COLUMN poster_image_id uuid;
ALTER TABLE blog_posts ADD COLUMN poster_alt text;

-- NOT VALID here, validated by the next migration in its own transaction.
-- The pair keeps a Post's Poster among its own images. Deleting the Post takes
-- both in one statement.
ALTER TABLE blog_posts
    ADD CONSTRAINT blog_posts_poster FOREIGN KEY (id, poster_image_id)
    REFERENCES blog_images (post_id, id) NOT VALID;

ALTER TABLE blog_posts
    ADD CONSTRAINT blog_posts_poster_alt CHECK (
        (poster_image_id IS NULL OR poster_alt IS NOT NULL)
        AND (poster_alt IS NULL OR (btrim(poster_alt) <> '' AND char_length(poster_alt) <= 300))
    ) NOT VALID;
