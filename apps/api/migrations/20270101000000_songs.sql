-- What Admins write for the bot to sing. New tables only: the previous release
-- never reads them.
--
-- An entry is shown in all Guilds, or in those its link table names. Deleting a
-- Guild removes the links and leaves `all_guilds` as it was, so an entry is
-- never widened: with no Guild left, it shows nowhere.
CREATE TABLE songs (
    id         UUID PRIMARY KEY,
    name       TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 50),
    body       TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 2000),
    all_guilds BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL
);

CREATE UNIQUE INDEX songs_name_key ON songs (lower(name));

CREATE TABLE song_guilds (
    song_id  UUID NOT NULL REFERENCES songs (id) ON DELETE CASCADE,
    guild_id UUID NOT NULL REFERENCES guilds (id) ON DELETE CASCADE,
    PRIMARY KEY (song_id, guild_id)
);

CREATE INDEX song_guilds_guild_idx ON song_guilds (guild_id);
