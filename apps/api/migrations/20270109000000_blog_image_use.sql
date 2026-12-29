-- Blog images: since when nothing in their Post has used them, and their size
-- in pixels (expand). Three nullable columns: the previous release reads and
-- writes none of them.

ALTER TABLE blog_images ADD COLUMN unused_since timestamptz;
ALTER TABLE blog_images ADD COLUMN width integer;
ALTER TABLE blog_images ADD COLUMN height integer;
