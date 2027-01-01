-- Anonymise a restored copy of production for local use. Run by infra/pull-prod.sh
-- against the local copy only, never against Neon:
--   psql -v ON_ERROR_STOP=1 -v keep_emails=you@example.com -f infra/scrub.sql <local copy>
-- The pull already excluded the data of sessions, push_tokens, invitations and
-- login_attempts.
\set ON_ERROR_STOP on
BEGIN;

-- The Users to leave intact (your own Admin row). Matching nobody is almost
-- certainly a typo, so refuse rather than anonymise everyone, you included.
CREATE TEMP TABLE keep ON COMMIT DROP AS
SELECT id FROM users
WHERE email IN (SELECT btrim(e)::citext FROM unnest(string_to_array(:'keep_emails', ',')) AS e);

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM keep) THEN
        RAISE EXCEPTION 'KEEP_EMAILS matched no User; nothing was changed';
    END IF;
END $$;

UPDATE users
SET email        = 'user-' || replace(id::text, '-', '') || '@example.invalid',
    google_sub   = 'anon-' || id::text,
    google_name  = NULL,
    display_name = CASE WHEN display_name IS NULL THEN NULL
                        ELSE 'reader-' || right(replace(id::text, '-', ''), 12) END
WHERE id NOT IN (SELECT id FROM keep);

UPDATE library_items
SET notes = NULL
WHERE notes IS NOT NULL
  AND library_id NOT IN (SELECT l.id FROM libraries l JOIN keep k ON k.id = l.user_id);

-- A Quote's text is NOT NULL and non-blank; the comment is private.
UPDATE quotes
SET text    = 'redacted',
    comment = NULL
WHERE library_item_id NOT IN
    (SELECT i.id FROM library_items i JOIN keep k ON k.id = i.user_id);

-- Who a book went to or came from, typed by hand or copied from a User who left
-- the Loan or was removed. Kept Users' Loans too: these are other people's
-- names. The placeholder tells the Loans apart.
UPDATE loans
SET counterparty_name = 'person-' || right(replace(id::text, '-', ''), 12)
WHERE counterparty_name IS NOT NULL;

-- name is NOT NULL and non-blank, so it gets a placeholder.
UPDATE tag_suggestions
SET name = 'redacted',
    note = NULL
WHERE suggested_by NOT IN (SELECT id FROM keep);

-- A Birthday holds a real person's date and words about them, and its claims
-- repeat the date: none is kept. The links and claims go with the rows.
DELETE FROM birthdays;

-- A friend group's Discord server name can name people, and belongs to no User.
UPDATE guilds
SET name = 'redacted';

-- A draft is someone's unpublished words. The slug is made from the title.
UPDATE blog_posts
SET title        = 'redacted',
    slug         = 'redacted-' || replace(id::text, '-', ''),
    excerpt      = NULL,
    list_excerpt = 'redacted',
    body         = 'redacted',
    -- A Poster keeps an alt text, as its CHECK asks.
    poster_alt   = CASE WHEN poster_image_id IS NOT NULL THEN 'redacted' END
WHERE author_id NOT IN (SELECT id FROM keep);

-- Either Admin may have written any Meeting, so no row is anyone's to keep: a
-- place can be a home address, and a link can let a stranger into a call.
UPDATE meetings
SET place       = CASE WHEN place IS NOT NULL THEN 'redacted' END,
    link        = CASE WHEN link IS NOT NULL THEN 'https://example.invalid/' END,
    description = CASE WHEN description IS NOT NULL THEN 'redacted' END;

-- A Book club's name can say who meets, or where.
UPDATE book_clubs
SET name = 'redacted';

-- A Link request is a live address. A Discord link names a real person, so only
-- the kept Users' stay.
DELETE FROM discord_link_requests;
DELETE FROM discord_links WHERE user_id NOT IN (SELECT id FROM keep);

-- Prove it: fail (and roll back) if anything real is left.
DO $$
DECLARE n bigint;
BEGIN
    SELECT count(*) INTO n FROM users
    WHERE id NOT IN (SELECT id FROM keep)
      AND (email::text NOT LIKE '%@example.invalid'
           OR google_sub NOT LIKE 'anon-%'
           OR google_name IS NOT NULL
           OR (display_name IS NOT NULL AND display_name::text NOT LIKE 'reader-%'));
    IF n > 0 THEN RAISE EXCEPTION '% non-kept Users still hold real details', n; END IF;

    SELECT count(*) INTO n FROM library_items i
    JOIN libraries l ON l.id = i.library_id
    WHERE i.notes IS NOT NULL AND l.user_id NOT IN (SELECT id FROM keep);
    IF n > 0 THEN RAISE EXCEPTION '% notes of non-kept Users remain', n; END IF;

    SELECT count(*) INTO n FROM quotes q
    JOIN library_items i ON i.id = q.library_item_id
    WHERE (q.text <> 'redacted' OR q.comment IS NOT NULL)
      AND i.user_id NOT IN (SELECT id FROM keep);
    IF n > 0 THEN RAISE EXCEPTION '% Quotes of non-kept Users keep their words', n; END IF;

    SELECT count(*) INTO n FROM loans WHERE counterparty_name NOT LIKE 'person-%';
    IF n > 0 THEN RAISE EXCEPTION '% Loans keep a name', n; END IF;

    SELECT count(*) INTO n FROM tag_suggestions
    WHERE (name <> 'redacted' OR note IS NOT NULL) AND suggested_by NOT IN (SELECT id FROM keep);
    IF n > 0 THEN RAISE EXCEPTION '% Tag Suggestions of non-kept Users keep their words', n; END IF;

    SELECT (SELECT count(*) FROM birthdays) + (SELECT count(*) FROM timed_posts) INTO n;
    IF n > 0 THEN RAISE EXCEPTION '% Birthdays or claims of timed posts remain', n; END IF;

    SELECT count(*) INTO n FROM guilds WHERE name <> 'redacted';
    IF n > 0 THEN RAISE EXCEPTION '% Guilds keep their name', n; END IF;

    SELECT count(*) INTO n FROM blog_posts
    WHERE (title <> 'redacted' OR slug NOT LIKE 'redacted-%' OR excerpt IS NOT NULL
           OR list_excerpt <> 'redacted' OR body <> 'redacted' OR poster_alt <> 'redacted')
      AND author_id NOT IN (SELECT id FROM keep);
    IF n > 0 THEN RAISE EXCEPTION '% Blog Posts of non-kept Users keep their words', n; END IF;

    SELECT count(*) INTO n FROM meetings
    WHERE place <> 'redacted' OR link <> 'https://example.invalid/' OR description <> 'redacted';
    IF n > 0 THEN RAISE EXCEPTION '% Meetings keep their words', n; END IF;

    SELECT count(*) INTO n FROM book_clubs WHERE name <> 'redacted';
    IF n > 0 THEN RAISE EXCEPTION '% Book clubs keep their name', n; END IF;

    SELECT (SELECT count(*) FROM discord_link_requests)
         + (SELECT count(*) FROM discord_links WHERE user_id NOT IN (SELECT id FROM keep))
    INTO n;
    IF n > 0 THEN RAISE EXCEPTION '% Link requests or Discord links remain', n; END IF;

    SELECT (SELECT count(*) FROM sessions) + (SELECT count(*) FROM push_tokens)
         + (SELECT count(*) FROM invitations) + (SELECT count(*) FROM login_attempts) INTO n;
    IF n > 0 THEN
        RAISE EXCEPTION 'sessions, push tokens, invitations or login attempts were not excluded';
    END IF;
END $$;

COMMIT;
