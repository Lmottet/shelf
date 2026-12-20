-- Tags (global, Admin-owned), their application to Library Items, and Tag
-- Suggestions. Expand-only: new tables the previous release never reads.

CREATE TABLE tags (
    id         uuid PRIMARY KEY,
    -- Unique case-insensitively (citext).
    name       citext NOT NULL UNIQUE CHECK (btrim(name::text) <> ''),
    is_spoiler boolean NOT NULL DEFAULT false,
    -- '#rrggbb'.
    color      text NOT NULL CHECK (color ~ '^#[0-9a-f]{6}$'),
    created_at timestamptz NOT NULL,
    updated_at timestamptz
);

-- Deleting a Tag detaches it from every item; deleting an item drops its rows.
CREATE TABLE item_tags (
    library_item_id uuid NOT NULL REFERENCES library_items (id) ON DELETE CASCADE,
    tag_id          uuid NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    PRIMARY KEY (library_item_id, tag_id)
);

CREATE INDEX item_tags_tag_idx ON item_tags (tag_id);

CREATE TABLE tag_suggestions (
    id          uuid PRIMARY KEY,
    -- Removing the User hard-deletes their Suggestions.
    suggested_by uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name        text NOT NULL CHECK (btrim(name) <> ''),
    note        text,
    status      text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'accepted', 'rejected')),
    created_at  timestamptz NOT NULL,
    decided_at  timestamptz,
    CHECK ((status = 'pending') = (decided_at IS NULL))
);

CREATE INDEX tag_suggestions_user_idx ON tag_suggestions (suggested_by);
CREATE INDEX tag_suggestions_pending_idx ON tag_suggestions (created_at) WHERE status = 'pending';
