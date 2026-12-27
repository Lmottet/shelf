-- The "book club" switch of a Guild, and when it was last turned on: the Meeting
-- posts skip what was planned before that.
ALTER TABLE guilds
    ADD COLUMN book_club_enabled BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN book_club_enabled_at TIMESTAMPTZ;
