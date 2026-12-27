-- Birthdays the bot posts in the morning, and the claims that let each post go
-- out once. New tables only: the previous release never reads them.
--
-- A Birthday names its Guilds: there is no "all Guilds". Deleting a Guild
-- removes the link, so with none left it posts nowhere.
CREATE TABLE birthdays (
    id         UUID PRIMARY KEY,
    name       TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 50),
    month      SMALLINT NOT NULL CHECK (month BETWEEN 1 AND 12),
    day        SMALLINT NOT NULL,
    body       TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 2000),
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    -- A real date; 29 February is one.
    CONSTRAINT birthdays_date_check CHECK (
        day BETWEEN 1 AND CASE
            WHEN month = 2 THEN 29
            WHEN month IN (4, 6, 9, 11) THEN 30
            ELSE 31
        END
    )
);

CREATE TABLE birthday_guilds (
    birthday_id UUID NOT NULL REFERENCES birthdays (id) ON DELETE CASCADE,
    guild_id    UUID NOT NULL REFERENCES guilds (id) ON DELETE CASCADE,
    PRIMARY KEY (birthday_id, guild_id)
);

CREATE INDEX birthday_guilds_guild_idx ON birthday_guilds (guild_id);

-- One row per timed post that was taken to be sent: whoever inserts it sends.
CREATE TABLE timed_posts (
    guild_id    UUID NOT NULL REFERENCES guilds (id) ON DELETE CASCADE,
    kind        TEXT NOT NULL CHECK (kind IN ('birthday')),
    -- The day in Paris the post is for.
    date        DATE NOT NULL,
    birthday_id UUID NOT NULL REFERENCES birthdays (id) ON DELETE CASCADE,
    claimed_at  TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (guild_id, kind, date, birthday_id)
);

CREATE INDEX timed_posts_birthday_idx ON timed_posts (birthday_id);
