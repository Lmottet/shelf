-- Book clubs, their people and their invitations, and the Circle they make
-- (GLOSSARY.md, ADR 0019). Expand-only: the previous release never reads the new
-- tables, and its inserts leave the new columns at their defaults.

ALTER TABLE users ADD COLUMN organiser boolean NOT NULL DEFAULT false;

CREATE TABLE book_clubs (
    id         uuid PRIMARY KEY,
    name       text NOT NULL
               CONSTRAINT book_clubs_name_not_blank CHECK (btrim(name) <> '')
               CONSTRAINT book_clubs_name_length CHECK (char_length(name) <= 60),
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL
);

CREATE TABLE book_club_people (
    club_id   uuid NOT NULL REFERENCES book_clubs (id) ON DELETE CASCADE,
    user_id   uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    organiser boolean NOT NULL,
    joined_at timestamptz NOT NULL,
    PRIMARY KEY (club_id, user_id)
);
CREATE INDEX book_club_people_user_id_idx ON book_club_people (user_id);

-- A row is a pending Club invitation: accepting, declining or cancelling it
-- deletes it.
CREATE TABLE book_club_invitations (
    club_id    uuid NOT NULL REFERENCES book_clubs (id) ON DELETE CASCADE,
    user_id    uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    invited_by uuid REFERENCES users (id) ON DELETE SET NULL,
    invited_at timestamptz NOT NULL,
    PRIMARY KEY (club_id, user_id)
);
CREATE INDEX book_club_invitations_user_id_idx ON book_club_invitations (user_id);

-- The one gate on what is in a Library (ADR 0019): your own, or someone's in at
-- least one Book club with you.
CREATE FUNCTION in_circle(viewer uuid, owner uuid) RETURNS boolean
    LANGUAGE sql STABLE PARALLEL SAFE
    RETURN viewer = owner OR EXISTS (
        SELECT 1 FROM book_club_people a
        JOIN book_club_people b ON b.club_id = a.club_id
        WHERE a.user_id = viewer AND b.user_id = owner
    );

-- A Meeting belongs to one Book club. Nullable while the previous release still
-- inserts without it; a Meeting with none is shown to nobody.
ALTER TABLE meetings ADD COLUMN club_id uuid;
ALTER TABLE meetings
    ADD CONSTRAINT meetings_club_id_fkey
    FOREIGN KEY (club_id) REFERENCES book_clubs (id) ON DELETE CASCADE NOT VALID;
CREATE INDEX meetings_club_id_idx ON meetings (club_id);

-- The one Book club whose Meetings a Guild posts. Replaces the book club switch,
-- whose columns go two releases later.
ALTER TABLE guilds ADD COLUMN book_club_id uuid;
ALTER TABLE guilds
    ADD CONSTRAINT guilds_book_club_id_fkey
    FOREIGN KEY (book_club_id) REFERENCES book_clubs (id) ON DELETE SET NULL NOT VALID;
