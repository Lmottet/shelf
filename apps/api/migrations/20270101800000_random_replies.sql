-- Replies the bot now and then posts after a message. New tables only: the
-- previous release never reads them. Guild scope as for Songs.

CREATE TABLE random_replies (
    id         UUID PRIMARY KEY,
    reply      TEXT NOT NULL CHECK (char_length(reply) BETWEEN 1 AND 2000),
    all_guilds BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE random_reply_guilds (
    random_reply_id UUID NOT NULL REFERENCES random_replies (id) ON DELETE CASCADE,
    guild_id        UUID NOT NULL REFERENCES guilds (id) ON DELETE CASCADE,
    PRIMARY KEY (random_reply_id, guild_id)
);

CREATE INDEX random_reply_guilds_guild_idx ON random_reply_guilds (guild_id);
