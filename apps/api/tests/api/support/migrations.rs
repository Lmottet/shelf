//! Migrating a fresh database step by step, to prove a migration works on a
//! database the previous release left behind (expand, then contract).
//!
//! Use with `#[sqlx::test(migrations = false)]`: [`before`] brings the empty
//! database to the state just ahead of a migration, the test seeds rows the
//! way the previous release would have, then [`rest`] applies the migration
//! under test and everything after it.

use shelf_api::db::MIGRATOR;
use sqlx::PgPool;

/// The version of the migration named `name`: its file name without the
/// version and extension, e.g. `"library_items_owner"`.
pub(crate) fn version_of(name: &str) -> i64 {
    // sqlx keeps the name with its underscores turned into spaces.
    let description = name.replace('_', " ");
    let found: Vec<i64> = MIGRATOR
        .iter()
        .filter(|m| m.description == description)
        .map(|m| m.version)
        .collect();
    match found.as_slice() {
        [v] => *v,
        _ => panic!("expected one migration named {name:?}, found {found:?}"),
    }
}

/// Apply every migration older than the one named `name`.
pub(crate) async fn before(pool: &PgPool, name: &str) {
    // CI's new databases are copies of an already migrated `template1`.
    sqlx::raw_sql("DROP SCHEMA public CASCADE; CREATE SCHEMA public")
        .execute(pool)
        .await
        .unwrap();
    let target = version_of(name);
    let previous = MIGRATOR
        .iter()
        .map(|m| m.version)
        .filter(|v| *v < target)
        .max()
        .expect("the migration under test is not the first one");
    MIGRATOR.run_to(previous, pool).await.unwrap();
}

/// Apply every remaining migration.
pub(crate) async fn rest(pool: &PgPool) {
    MIGRATOR.run(pool).await.unwrap();
}
