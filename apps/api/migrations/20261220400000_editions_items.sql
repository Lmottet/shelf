-- Editions (shared catalogue plus per-User manual ones) and Library Items.
-- Expand-only: new tables the previous release never reads.
--
-- Ids are UUID v7 built in Rust; nothing here backfills rows.

CREATE TABLE editions (
    id               uuid PRIMARY KEY,
    title            text NOT NULL CHECK (btrim(title) <> ''),
    authors          text[] NOT NULL DEFAULT '{}',
    -- Null means "show a placeholder"; covers are never proxied.
    cover_url        text,
    publication_year integer CHECK (publication_year BETWEEN 1 AND 9999),
    -- 3-letter language code, e.g. 'eng'.
    language         text CHECK (language ~ '^[a-z]{3}$'),
    format           text NOT NULL DEFAULT 'physical' CHECK (format IN ('physical', 'ebook', 'audio')),
    -- Shared Editions only: the one shared slot per ISBN-13. Manual Editions
    -- never use it, so a manual ISBN cannot block other Users' lookups.
    isbn13           text UNIQUE CHECK (isbn13 ~ '^97[89][0-9]{10}$'),
    -- Manual Editions only: the creator's own ISBN-13, not unique.
    manual_isbn13    text CHECK (manual_isbn13 ~ '^97[89][0-9]{10}$'),
    source           text NOT NULL CHECK (source IN ('open_library', 'google', 'manual')),
    -- When a provider last supplied the metadata (null for manual).
    fetched_at       timestamptz,
    -- Set when an Admin corrects a shared Edition; refreshes must then keep it.
    admin_locked     boolean NOT NULL DEFAULT false,
    -- The creator of a manual Edition; null for shared ones. Removing the User
    -- hard-deletes their manual Editions.
    created_by       uuid REFERENCES users (id) ON DELETE CASCADE,
    created_at       timestamptz NOT NULL,
    updated_at       timestamptz,
    CONSTRAINT manual_has_creator CHECK ((source = 'manual') = (created_by IS NOT NULL)),
    CONSTRAINT manual_never_uses_shared_isbn CHECK (source <> 'manual' OR isbn13 IS NULL),
    CONSTRAINT shared_has_no_manual_isbn CHECK (source = 'manual' OR manual_isbn13 IS NULL)
);

CREATE INDEX editions_created_by_idx ON editions (created_by) WHERE created_by IS NOT NULL;
CREATE INDEX editions_manual_isbn13_idx ON editions (created_by, manual_isbn13) WHERE manual_isbn13 IS NOT NULL;

CREATE TABLE library_items (
    id         uuid PRIMARY KEY,
    library_id uuid NOT NULL REFERENCES libraries (id) ON DELETE CASCADE,
    edition_id uuid NOT NULL REFERENCES editions (id),
    ownership  text NOT NULL CHECK (ownership IN ('owned', 'wishlist')),
    -- 1 to 5 stars; null means unrated.
    rating     smallint CHECK (rating BETWEEN 1 AND 5),
    -- Private to the owner: never selected by any viewer query.
    notes      text,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL,
    -- One Library Item per Edition per Library.
    CONSTRAINT one_item_per_edition UNIQUE (library_id, edition_id)
);

CREATE INDEX library_items_edition_idx ON library_items (edition_id);
