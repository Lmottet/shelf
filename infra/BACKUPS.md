# Backups, restore and the local prod copy

Neon's own history is short on the free plan, so a nightly encrypted dump is the real safety net. Placeholders only: no key, URL or password belongs in this repo.

## How it works

- A **private** repo `<owner>/shelf-ops` holds one workflow, a copy of `infra/backup/backup.yml`. It runs nightly (03:17 UTC), dumps Neon with `pg_dump --format=custom` (client 18, matching Neon), fails if the dump exceeds 50 MB, encrypts it with `age` to a public key, and keeps the `.age` file as a 30-day artifact.
- The **private age key** lives only in your password manager (plus one offline copy). GitHub holds the public key (`AGE_PUBLIC_KEY`) and the Neon direct URL (`NEON_DIRECT_URL`), so a leaked ops repo yields ciphertext, never data.
- GitHub pauses scheduled workflows in a repo with no activity for 60 days. Re-enable it from the Actions tab if you get that notice; failure emails go to the repo owner.

## One-time setup (human)

1. Install `age` 1.3 or newer (`winget install FiloSottile.age`) and run `age-keygen -pq -o shelf-backup.key` (a post-quantum `age1pq1…` key; the workflow pins age 1.4.0 because Ubuntu's package is too old for it). It prints the public key (`age1…`). Store the whole file in your password manager and keep a second offline copy; then delete the local file.
2. Create the private repo `shelf-ops`. Copy `infra/backup/backup.yml` to `.github/workflows/backup.yml` in it.
3. In `shelf-ops` > Settings > Secrets and variables > Actions, add `NEON_DIRECT_URL` and `AGE_PUBLIC_KEY`.
4. Run the workflow once by hand (Actions > Backup > Run workflow) and check that the artifact appears.

## Restore (into a local Postgres 18)

```bash
# 1. Download the artifact from shelf-ops (Actions > a run > shelf-backup), unzip it.
# 2. Decrypt with the private key from your password manager (saved to a temp file, deleted after).
age -d -i shelf-backup.key -o shelf.dump shelf-YYYY-MM-DD.dump.age
# 3. Restore into an empty database.
createdb shelf_restore
pg_restore --no-owner --no-acl --exit-on-error --dbname shelf_restore shelf.dump
# 4. Spot-check, then delete shelf.dump and the key file.
psql shelf_restore -c "SELECT count(*) FROM users" -c "SELECT count(*) FROM library_items"
```

A restore **into Neon** is the disaster path: create a new Neon branch or project, restore there with the same `pg_restore`, then point `DATABASE_URL` (Render) and `NEON_DIRECT_URL` (GitHub) at it.

Rehearse again after large schema changes. Record each rehearsal:

| Date | Backup restored | Result |
|---|---|---|
| 2026-12-20 | `shelf-2026-12-20.dump.age` (workflow run, 44 KB encrypted, 42,691 bytes plain) | Decrypted with the private key, restored into an empty local Postgres 18.7 with `pg_restore --exit-on-error`: no errors, 14 public tables, 9 migrations recorded (last `20261221200000`), `citext` present. Production had 0 Users and 0 items at that point, so this proves the pipeline, not data volume. |

## Local prod copy (anonymised)

`infra/pull-prod.sh` dumps Neon straight into a local database `shelf_prod_copy`:

- the data of `sessions`, `invitations` and `login_attempts` is never dumped, so live tokens and invitee emails do not reach your machine;
- `infra/scrub.sql` then anonymises every User (email, Google `sub`, Google name, display name) except the emails in `KEEP_EMAILS`, blanks `library_items.notes` and Tag Suggestion notes for everyone else, and fails and rolls back if anything real is left;
- it refuses to run if `KEEP_EMAILS` matches nobody.

```bash
NEON_DIRECT_URL='postgres://…' KEEP_EMAILS='you@example.com' infra/pull-prod.sh
```

Tested end to end against a local stand-in for Neon (2026-12-20): sessions and invitations stayed behind, every other User was anonymised, notes were blanked. The first pull from the real Neon needs at least one User there (your Admin row), because the scrub refuses to run when `KEEP_EMAILS` matches nobody.

Needs PostgreSQL 18 (client tools and a local server). Sign in locally with a separate dev OAuth client; your kept row keeps your real `google_sub`.

Whenever a migration adds a column holding personal data (emails, free text, names), extend `scrub.sql` in the same change.
