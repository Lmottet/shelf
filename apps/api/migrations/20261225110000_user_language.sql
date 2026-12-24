-- The language a User reads in; pushes are written in it. Expand only: the
-- previous release never selects the column, and the Users it creates take
-- the default.
ALTER TABLE users
    ADD COLUMN language text NOT NULL DEFAULT 'fr' CHECK (language IN ('fr', 'en'));
