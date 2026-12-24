-- One row per push of a Meeting, taken before sending so it is sent once.
-- Expand-only: a new table the previous release never reads.

CREATE TABLE meeting_push_claims (
    meeting_id uuid NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    kind       text NOT NULL
               CONSTRAINT meeting_push_claims_kind CHECK (
                   kind IN ('announced', 'changed', 'cancelled', 'answer_request', 'reminder')
               ),
    planned_at timestamptz NOT NULL,
    claimed_at timestamptz NOT NULL,
    PRIMARY KEY (meeting_id, kind, planned_at)
);
