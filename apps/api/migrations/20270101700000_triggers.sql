-- Keywords and the reply the bot posts when a message holds one. New tables
-- only: the previous release never reads them. Guild scope as for Songs.

-- A CHECK cannot look inside an array by itself. No NULs and no NULLs: each
-- keyword is 2 to 100 characters. The RETURN body keeps it working for
-- pg_restore, which runs with an empty search_path.
CREATE FUNCTION trigger_keywords_fit(keywords text[]) RETURNS boolean
    LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
    RETURN cardinality(keywords) BETWEEN 1 AND 20
       AND array_position(keywords, NULL) IS NULL
       AND 2 <= ALL (SELECT char_length(k) FROM unnest(keywords) AS k)
       AND 100 >= ALL (SELECT char_length(k) FROM unnest(keywords) AS k);

CREATE TABLE triggers (
    id         UUID PRIMARY KEY,
    keywords   TEXT[] NOT NULL CHECK (trigger_keywords_fit(keywords)),
    reply      TEXT NOT NULL CHECK (char_length(reply) BETWEEN 1 AND 2000),
    all_guilds BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE trigger_guilds (
    trigger_id UUID NOT NULL REFERENCES triggers (id) ON DELETE CASCADE,
    guild_id   UUID NOT NULL REFERENCES guilds (id) ON DELETE CASCADE,
    PRIMARY KEY (trigger_id, guild_id)
);

CREATE INDEX trigger_guilds_guild_idx ON trigger_guilds (guild_id);
