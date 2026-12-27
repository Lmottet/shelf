-- One row per Meeting post in a Guild, taken before sending so it is posted
-- once. Expand-only: a new table the previous release never reads.

CREATE TABLE meeting_post_claims (
    meeting_id uuid NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    kind       text NOT NULL
               CONSTRAINT meeting_post_claims_kind CHECK (
                   kind IN ('announced', 'changed', 'cancelled', 'reminder')
               ),
    guild_id   uuid NOT NULL REFERENCES guilds (id) ON DELETE CASCADE,
    planned_at timestamptz NOT NULL,
    claimed_at timestamptz NOT NULL,
    PRIMARY KEY (meeting_id, kind, guild_id, planned_at)
);
