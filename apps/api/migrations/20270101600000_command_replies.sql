-- What the bot answers some commands with. New tables only: the previous release
-- never reads them.
--
-- `command` is a command's name, held to the list declared in code when written:
-- no constraint here, so that a new command needs no migration, and a binary
-- ignores a name it does not know.
--
-- Shown in all Guilds, or in those the link table names, as `songs` is.
CREATE TABLE command_replies (
    id         UUID PRIMARY KEY,
    command    TEXT NOT NULL,
    reply      TEXT NOT NULL CHECK (char_length(reply) BETWEEN 1 AND 2000),
    all_guilds BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE command_reply_guilds (
    command_reply_id UUID NOT NULL REFERENCES command_replies (id) ON DELETE CASCADE,
    guild_id         UUID NOT NULL REFERENCES guilds (id) ON DELETE CASCADE,
    PRIMARY KEY (command_reply_id, guild_id)
);

CREATE INDEX command_reply_guilds_guild_idx ON command_reply_guilds (guild_id);
