-- Discord links and the Link requests waiting to be confirmed. Expand-only: two
-- new tables the previous release never reads.

CREATE TABLE discord_links (
    user_id      uuid PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    discord_id   bigint NOT NULL CONSTRAINT discord_links_discord_id_key UNIQUE,
    -- As it was when the link was confirmed.
    discord_name text NOT NULL
                 CONSTRAINT discord_links_discord_name_length CHECK (char_length(discord_name) <= 100),
    created_at   timestamptz NOT NULL
);

CREATE TABLE discord_link_requests (
    token_hash   bytea PRIMARY KEY,
    -- One at most: a newer /link replaces the pending one.
    discord_id   bigint NOT NULL CONSTRAINT discord_link_requests_discord_id_key UNIQUE,
    discord_name text NOT NULL
                 CONSTRAINT discord_link_requests_discord_name_length CHECK (char_length(discord_name) <= 100),
    expires_at   timestamptz NOT NULL,
    used_at      timestamptz
);
