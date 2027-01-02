//! The local copy of production (`infra/pull-prod.sh`, `infra/scrub.sql`) must
//! not carry anyone's words. Every column that can hold text is listed here as
//! scrubbed, never dumped, or harmless.

use std::collections::BTreeSet;

use sqlx::{AssertSqlSafe, PgPool};

const PULL_SCRIPT: &str = include_str!("../../../../infra/pull-prod.sh");
const SCRUB_SQL: &str = include_str!("../../../../infra/scrub.sql");

/// Rewritten by `infra/scrub.sql` for every User but the kept ones.
const SCRUBBED: &[(&str, &str)] = &[
    ("users", "email"),
    ("users", "google_sub"),
    ("users", "google_name"),
    ("users", "display_name"),
    ("library_items", "notes"),
    ("loans", "counterparty_name"),
    ("quotes", "text"),
    ("quotes", "comment"),
    ("tag_suggestions", "name"),
    ("tag_suggestions", "note"),
    ("guilds", "name"),
    // Removed with their rows.
    ("birthdays", "name"),
    ("birthdays", "body"),
    ("blog_posts", "title"),
    ("blog_posts", "slug"),
    ("blog_posts", "excerpt"),
    ("blog_posts", "list_excerpt"),
    ("blog_posts", "body"),
    ("blog_posts", "poster_alt"),
    ("meetings", "place"),
    ("meetings", "link"),
    ("meetings", "description"),
    ("book_clubs", "name"),
    ("discord_links", "discord_name"),
    ("discord_link_requests", "discord_name"),
];

/// Kept as it is in production, with why that is safe.
const ALLOWED: &[(&str, &str, &str)] = &[
    ("users", "role", "one of two fixed values"),
    ("users", "language", "fixed values"),
    ("meeting_post_claims", "kind", "fixed values"),
    ("meeting_push_claims", "kind", "fixed values"),
    ("editions", "title", "book metadata, manual Editions too"),
    ("editions", "match_key", "the title, folded"),
    ("authors", "name", "book metadata, manual Editions too"),
    ("authors", "match_key", "the name, folded"),
    ("authors", "ol_author_id", "public catalogue id"),
    ("authors", "wikidata_id", "public catalogue id"),
    ("author_former_ids", "external_id", "public catalogue id"),
    ("series", "name", "catalogue data, shown to everyone"),
    ("series", "match_key", "the name, folded"),
    ("series", "ol_series_key", "public catalogue id"),
    ("series_former_keys", "ol_series_key", "public catalogue id"),
    (
        "edition_series",
        "label",
        "a position as printed, book metadata",
    ),
    (
        "editions",
        "cover_url",
        "book metadata, manual Editions too",
    ),
    ("editions", "language", "3-letter code"),
    ("editions", "format", "fixed values"),
    ("editions", "isbn13", "ISBN"),
    ("editions", "asin", "Audible's identifier of a recording"),
    ("editions", "source", "fixed values"),
    ("library_items", "ownership", "fixed values"),
    ("library_items", "reading_status", "fixed values"),
    ("loans", "direction", "fixed values"),
    ("quotes", "location_kind", "fixed values"),
    ("reading_goals", "unit", "one of two fixed values"),
    ("readings", "outcome", "fixed values"),
    ("progress_entries", "unit", "fixed values"),
    ("isbn_lookup_miss", "isbn13", "ISBN"),
    (
        "tags",
        "name",
        "Admin-approved (maybe a suggestion's words), shown to everyone",
    ),
    ("tags", "color", "a colour code"),
    (
        "songs",
        "name",
        "written by Admins for the bot to post; only Birthdays hold real dates",
    ),
    (
        "songs",
        "body",
        "written by Admins for the bot to post; only Birthdays hold real dates",
    ),
    (
        "random_replies",
        "reply",
        "written by Admins for the bot to post; only Birthdays hold real dates",
    ),
    (
        "triggers",
        "keywords",
        "written by Admins for the bot to post; only Birthdays hold real dates",
    ),
    (
        "triggers",
        "reply",
        "written by Admins for the bot to post; only Birthdays hold real dates",
    ),
    (
        "command_replies",
        "command",
        "a command name declared in code",
    ),
    (
        "command_replies",
        "reply",
        "written by Admins for the bot to post; only Birthdays hold real dates",
    ),
    ("timed_posts", "kind", "fixed values"),
    ("tag_suggestions", "status", "fixed values"),
    ("blog_posts", "status", "fixed values"),
    ("blog_posts", "language", "fixed values"),
    ("blog_images", "object_key", "made from two ids"),
    ("blog_images", "content_type", "fixed values"),
    ("_sqlx_migrations", "description", "migration file names"),
];

/// Tables whose rows `pg_dump` leaves in production.
fn never_dumped() -> BTreeSet<&'static str> {
    PULL_SCRIPT
        .lines()
        .filter_map(|l| l.trim().strip_prefix("--exclude-table-data="))
        .map(|t| t.trim_end_matches('\\').trim())
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn every_text_column_is_accounted_for(pool: PgPool) {
    let columns: Vec<(String, String)> = sqlx::query_as(
        "SELECT c.table_name::text, c.column_name::text
         FROM information_schema.columns c
         JOIN information_schema.tables t USING (table_schema, table_name)
         WHERE c.table_schema = 'public' AND t.table_type = 'BASE TABLE'
           AND c.udt_name IN ('text', 'citext', 'varchar', 'bpchar', 'json', 'jsonb',
                              '_text', '_citext', '_varchar', '_bpchar')",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let excluded = never_dumped();
    assert!(
        !excluded.is_empty(),
        "no --exclude-table-data in the script"
    );
    let listed: BTreeSet<(&str, &str)> = SCRUBBED
        .iter()
        .copied()
        .chain(ALLOWED.iter().map(|&(t, c, _)| (t, c)))
        .collect();

    let unlisted: Vec<String> = columns
        .iter()
        .filter(|(t, c)| {
            !excluded.contains(t.as_str()) && !listed.contains(&(t.as_str(), c.as_str()))
        })
        .map(|(t, c)| format!("{t}.{c}"))
        .collect();
    assert!(
        unlisted.is_empty(),
        "{unlisted:?} can hold text and would reach the local prod copy. Scrub it in \
         infra/scrub.sql and list it in SCRUBBED, or list it in ALLOWED with why it is safe."
    );

    let stale: Vec<&(&str, &str)> = listed
        .iter()
        .filter(|(t, c)| !columns.iter().any(|(ct, cc)| ct == t && cc == c))
        .collect();
    assert!(stale.is_empty(), "listed but not in the schema: {stale:?}");
}

/// Rows of a table pointing at one left in production would break the restore,
/// and a push token reaches someone's phone.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn what_points_at_an_excluded_table_is_excluded_too(pool: PgPool) {
    let children: Vec<(String, String)> = sqlx::query_as(
        "SELECT conrelid::regclass::text, confrelid::regclass::text
         FROM pg_constraint WHERE contype = 'f'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let excluded = never_dumped();
    assert!(excluded.contains("push_tokens"));
    for (child, parent) in children {
        assert!(
            !excluded.contains(parent.as_str()) || excluded.contains(child.as_str()),
            "{child} references {parent}, whose data is never dumped"
        );
    }
}

/// Runs the scrub itself (as `psql` would, variable filled in) over a User who
/// wrote `REAL` in every column listed as scrubbed.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_scrub_rewrites_every_column_listed_as_scrubbed(pool: PgPool) {
    sqlx::raw_sql(
        "INSERT INTO users (id, email, google_sub, google_name, display_name, role, created_at)
         VALUES
           ('00000000-0000-7000-8000-000000000001', 'keep@example.test', 'keep-sub',
            'Keep', 'Keeper', 'admin', now()),
           ('00000000-0000-7000-8000-000000000002', 'REAL@example.test', 'REAL-sub',
            'REAL name', 'REAL reader', 'member', now());
         INSERT INTO libraries (id, user_id, created_at)
         VALUES ('00000000-0000-7000-8000-000000000003',
                 '00000000-0000-7000-8000-000000000002', now());
         INSERT INTO editions (id, title, source, created_at)
         VALUES ('00000000-0000-7000-8000-000000000004', 'A book', 'open_library', now());
         INSERT INTO library_items
           (id, library_id, user_id, edition_id, ownership, notes, created_at, updated_at)
         VALUES ('00000000-0000-7000-8000-000000000005',
                 '00000000-0000-7000-8000-000000000003',
                 '00000000-0000-7000-8000-000000000002',
                 '00000000-0000-7000-8000-000000000004', 'owned', 'REAL note', now(), now());
         INSERT INTO loans
           (id, library_item_id, user_id, direction, counterparty_name, created_at, updated_at)
         VALUES ('00000000-0000-7000-8000-00000000000c',
                 '00000000-0000-7000-8000-000000000005',
                 '00000000-0000-7000-8000-000000000002', 'lent', 'REAL cousin', now(), now());
         INSERT INTO libraries (id, user_id, created_at)
         VALUES ('00000000-0000-7000-8000-00000000000d',
                 '00000000-0000-7000-8000-000000000001', now());
         INSERT INTO library_items
           (id, library_id, user_id, edition_id, ownership, created_at, updated_at)
         VALUES ('00000000-0000-7000-8000-00000000000e',
                 '00000000-0000-7000-8000-00000000000d',
                 '00000000-0000-7000-8000-000000000001',
                 '00000000-0000-7000-8000-000000000004', 'owned', now(), now());
         INSERT INTO loans
           (id, library_item_id, user_id, direction, counterparty_name, created_at, updated_at)
         VALUES ('00000000-0000-7000-8000-00000000000f',
                 '00000000-0000-7000-8000-00000000000e',
                 '00000000-0000-7000-8000-000000000001', 'lent', 'REAL neighbour', now(), now());
         INSERT INTO quotes (id, library_item_id, text, comment, created_at, updated_at)
         VALUES ('00000000-0000-7000-8000-00000000000a',
                 '00000000-0000-7000-8000-000000000005', 'REAL passage', 'REAL thought',
                 now(), now());
         INSERT INTO tag_suggestions (id, suggested_by, name, note, created_at)
         VALUES ('00000000-0000-7000-8000-000000000006',
                 '00000000-0000-7000-8000-000000000002', 'REAL tag', 'REAL why', now()),
                ('00000000-0000-7000-8000-000000000007',
                 '00000000-0000-7000-8000-000000000001', 'Kept tag', 'Kept why', now());
         INSERT INTO guilds (id, discord_id, name, created_at, updated_at)
         VALUES ('00000000-0000-7000-8000-000000000008', 1, 'REAL friends', now(), now());
         INSERT INTO birthdays (id, name, month, day, body, created_at, updated_at)
         VALUES ('00000000-0000-7000-8000-000000000010', 'REAL friend', 3, 10, 'REAL wishes',
                 now(), now());
         INSERT INTO timed_posts (guild_id, kind, date, birthday_id, claimed_at)
         VALUES ('00000000-0000-7000-8000-000000000008', 'birthday', '2025-03-10',
                 '00000000-0000-7000-8000-000000000010', now());
         INSERT INTO blog_posts
           (id, author_id, status, title, slug, excerpt, list_excerpt, body, language,
            edited_at, created_at)
         VALUES ('00000000-0000-7000-8000-000000000008',
                 '00000000-0000-7000-8000-000000000002', 'draft', 'REAL title', 'real-slug',
                 'REAL excerpt', 'REAL excerpt', 'REAL body', 'fr', now(), now());
         INSERT INTO blog_images
           (id, post_id, object_key, content_type, declared_bytes, confirmed_at, created_at)
         VALUES ('00000000-0000-7000-8000-000000000009',
                 '00000000-0000-7000-8000-000000000008', 'blog/p/i.png', 'image/png', 1,
                 now(), now());
         UPDATE blog_posts
         SET poster_image_id = '00000000-0000-7000-8000-000000000009', poster_alt = 'REAL alt';
         INSERT INTO book_clubs (id, name, created_at, updated_at)
         VALUES ('00000000-0000-7000-8000-00000000000c', 'REAL readers', now(), now());
         INSERT INTO meetings
           (id, starts_at, place, link, description, created_by, created_at, schedule_set_at,
            updated_at, club_id)
         VALUES ('00000000-0000-7000-8000-00000000000b', now(), 'REAL address',
                 'https://example.test/REAL', 'REAL plans',
                 '00000000-0000-7000-8000-000000000001', now(), now(), now(),
                 '00000000-0000-7000-8000-00000000000c');
         INSERT INTO discord_links (user_id, discord_id, discord_name, created_at)
         VALUES ('00000000-0000-7000-8000-000000000002', 2, 'REAL handle', now()),
                ('00000000-0000-7000-8000-000000000001', 3, 'Kept handle', now());
         INSERT INTO discord_link_requests (token_hash, discord_id, discord_name, expires_at)
         VALUES ('\\x01', 4, 'REAL asker', now());",
    )
    .execute(&pool)
    .await
    .unwrap();
    for &(table, column) in SCRUBBED {
        assert!(
            count_real(&pool, table, column).await > 0,
            "seed {table}.{column}"
        );
    }

    let sql: String = SCRUB_SQL
        .lines()
        .filter(|l| !l.starts_with('\\'))
        .collect::<Vec<_>>()
        .join("\n")
        .replace(":'keep_emails'", "'keep@example.test'");
    sqlx::raw_sql(AssertSqlSafe(sql))
        .execute(&pool)
        .await
        .unwrap();

    for &(table, column) in SCRUBBED {
        assert_eq!(
            count_real(&pool, table, column).await,
            0,
            "{table}.{column}"
        );
    }
    // Their dates are real too, and no column of text would show them.
    let dated: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM birthdays) + (SELECT count(*) FROM timed_posts)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(dated, 0);
    let kept: (String, String) = sqlx::query_as(
        "SELECT name, note FROM tag_suggestions
         WHERE suggested_by = '00000000-0000-7000-8000-000000000001'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(kept, ("Kept tag".into(), "Kept why".into()));
    let links: Vec<String> = sqlx::query_scalar("SELECT discord_name FROM discord_links")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(links, ["Kept handle"]);
}

async fn count_real(pool: &PgPool, table: &str, column: &str) -> i64 {
    let sql = format!("SELECT count(*) FROM {table} WHERE {column}::text ILIKE '%REAL%'");
    sqlx::query_scalar(AssertSqlSafe(sql))
        .fetch_one(pool)
        .await
        .unwrap()
}
