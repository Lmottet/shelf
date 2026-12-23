-- Discord servers the bot is in, or has been in, each with its own settings.
CREATE TABLE guilds (
    id               UUID PRIMARY KEY,
    discord_id       BIGINT NOT NULL UNIQUE,
    name             TEXT NOT NULL,
    commands_enabled BOOLEAN NOT NULL DEFAULT true,
    reactions_enabled BOOLEAN NOT NULL DEFAULT false,
    birthdays_enabled BOOLEAN NOT NULL DEFAULT false,
    songs_enabled    BOOLEAN NOT NULL DEFAULT false,
    post_channel_id  BIGINT,
    silenced_until   TIMESTAMPTZ,
    left_at          TIMESTAMPTZ,
    created_at       TIMESTAMPTZ NOT NULL,
    updated_at       TIMESTAMPTZ NOT NULL
);
