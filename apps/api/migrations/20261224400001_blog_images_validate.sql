-- Check the existing Blog Posts against the constraints the previous migration
-- added NOT VALID. Reads and writes go on meanwhile.
ALTER TABLE blog_posts VALIDATE CONSTRAINT blog_posts_poster;
ALTER TABLE blog_posts VALIDATE CONSTRAINT blog_posts_poster_alt;
