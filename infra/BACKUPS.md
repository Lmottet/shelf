# Backups, restore and the local prod copy

Neon's own history is short on the free plan, so a nightly encrypted dump is the real safety net. Placeholders only: no key, URL or password belongs in this repo.

## How it works

- A **private** repo `<owner>/shelf-ops` holds one workflow, a copy of `infra/backup/backup.yml`. It runs nightly (03:17 UTC), dumps Neon with `pg_dump --format=custom` (client 19, matching Neon), fails if the dump exceeds 50 MB, encrypts it with `age` to a public key, and keeps the `.age` file as a 30-day artifact.
- The file is named `shelf-<date>-<commit>.dump.age`, the commit being what the API's `/healthz` reported just before the dump (`unknown` if it did not answer; the backup still runs). To use a restored dump, check out that commit and run the API from source: its image may have been cleaned up since. A dump taken during a release can have a newer schema than that commit; `_sqlx_migrations` in the dump gives the exact one.
- The **private age key** lives only in your password manager (plus one offline copy). GitHub holds the public key (`AGE_PUBLIC_KEY`) and the Neon direct URL (`NEON_DIRECT_URL`), so a leaked ops repo yields ciphertext, never data.
- GitHub pauses scheduled workflows in a repo with no activity for 60 days. Re-enable it from the Actions tab if you get that notice; failure emails go to the repo owner.

## One-time setup (human)

1. Install `age` 1.3 or newer (`winget install FiloSottile.age`) and run `age-keygen -pq -o <keyfile>` (a post-quantum `age1pq1…` key; the workflow pins age 1.4.0 because Ubuntu's package is too old for it). It prints the public key (`age1…`). Store the whole file in your password manager and keep a second offline copy; then delete the local file.
2. Create the private repo `shelf-ops`. Copy `infra/backup/backup.yml` to `.github/workflows/backup.yml` in it.
3. In `shelf-ops` > Settings > Secrets and variables > Actions, add the secrets `NEON_DIRECT_URL` and `AGE_PUBLIC_KEY`, and the variable `API_BASE_URL` (the production API's URL).
4. Run the workflow once by hand (Actions > Backup > Run workflow) and check that the artifact appears.

## Restore (into a local Postgres 19)

```bash
# 1. Download the artifact from shelf-ops (Actions > a run > shelf-backup), unzip it.
# 2. Decrypt with the private key from your password manager (saved to a temp file, deleted after).
age -d -i <keyfile> -o shelf.dump shelf-YYYY-MM-DD-<commit>.dump.age
# 3. Restore into an empty database.
createdb shelf_restore
pg_restore --no-owner --no-acl --exit-on-error --dbname shelf_restore shelf.dump
# 4. Spot-check, then delete shelf.dump, the key file and the database: it holds real personal data.
psql shelf_restore -c "SELECT count(*) FROM users" -c "SELECT count(*) FROM library_items"
dropdb shelf_restore
```

A restore **into Neon** is the disaster path: create a new Neon branch or project, restore there with the same `pg_restore`, then point everything at it:

- `DATABASE_URL` on the Render service;
- the `NEON_DIRECT_URL` secret of the `production` Environment in `<owner>/shelf`;
- the `NEON_DIRECT_URL` secret in `<owner>/shelf-ops`, or backups keep dumping the old database;
- for a new project, also the `NEON_PROJECT_ID` variable and a new `NEON_API_KEY` (`SETUP.md`, "Trying migrations first").

Then run the Backup workflow once by hand and check its artifact.

Rehearse again after large schema changes. Record each rehearsal:

| Date       | Backup restored                                                                             | Result                                                                                                                                                                                                                                                                                                      |
| ---------- | ------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 2026-12-20 | `shelf-2026-12-20.dump.age` (workflow run, 44 KB encrypted, 42,691 bytes plain)             | Decrypted with the private key, restored into an empty local Postgres 18.7 with `pg_restore --exit-on-error`: no errors, 14 public tables, 9 migrations recorded (last `20261221200000`), `citext` present. Production had 0 Users and 0 items at that point, so this proves the pipeline, not data volume. |
| 2026-12-23 | `shelf-2026-12-23.dump.age` (workflow run, 49 KB encrypted)                                 | Restored into local Postgres 18, then ran `pull-prod.sh` against that copy: sessions, invitations and login attempts left behind, only the kept Admin row has a real email. One User in production, so nobody else to anonymise.                                                                            |
| 2026-12-26 | `shelf-2026-12-26.dump.age` (workflow run after the switch to Postgres 19, 94 KB encrypted) | First backup of the new database. Restored into an empty local Postgres 19.0 with `pg_restore --exit-on-error`: no errors, 2 Users, 0 items, 48 migrations recorded (last `20261228100000`), `citext` and `unaccent` present.                                                                               |

## Android release keystore (once, human)

EAS generates and holds the key that signs production APKs. Phones install an update only when it carries the same signature, so losing the key forces every User to uninstall and reinstall, and a leaked key lets anyone sign a fake update (ADR 0003). Back it up once, after the first production build, as one encrypted file:

```bash
# 1. In apps/mobile, logged in to Expo. Pick: Android > production > credentials.json >
#    "Download credentials from EAS to credentials.json". This writes credentials.json (keystore
#    password, key alias, key password) and credentials/android/keystore.jks. Both are gitignored.
eas credentials -p android
# 2. Encrypt both to the same age public key as the database backups (AGE_PUBLIC_KEY in shelf-ops).
tar -czf - credentials.json credentials | age -r <age1… public key> -o shelf-android-keystore.tar.gz.age
# 3. Check that it decrypts and holds both files, with the private key from your password manager.
age -d -i <keyfile> shelf-android-keystore.tar.gz.age | tar -tzf -
# 4. Delete the plain files (and the key file); keep only the .age file.
rm -r credentials.json credentials
```

Keep copies of `shelf-android-keystore.tar.gz.age` in two places:

- the private `shelf-ops` repo, as `android/shelf-android-keystore.tar.gz.age`;
- away from GitHub and this computer: an attachment in the password manager, or a USB drive.

It is encrypted to the backup key, so `shelf-ops` holds ciphertext only. The private key never goes to GitHub. Never commit the file to this public repo, encrypted or not: `.gitignore` refuses `*.jks`, `*.keystore`, `credentials.json`, `credentials/` and `*.age`. Record it here:

| Date       | Keystore SHA-1 (from `eas credentials`)                       | Copies      |
| ---------- | ------------------------------------------------------------- | ----------- |
| 2026-12-24 | `6D:4E:85:4D:56:91:C9:43:FF:72:4D:85:E8:D0:91:FE:36:C2:59:A4` | `shelf-ops` |

The second copy, away from GitHub and this computer, is not confirmed yet.

If EAS ever loses the key, decrypt the archive in `apps/mobile` and use `eas credentials -p android` > production > credentials.json > "Upload credentials from credentials.json to EAS". Never let EAS generate a new keystore for `dev.lmottet.shelf`: every installed APK would refuse the next update.

## Local prod copy (anonymised)

`infra/pull-prod.sh` dumps Neon straight into a local database `shelf_prod_copy`:

- the data of `sessions`, `push_tokens`, `invitations` and `login_attempts` is never dumped, so live tokens and invitee emails do not reach your machine;
- `infra/scrub.sql` then anonymises or deletes what is personal, sparing the Users in `KEEP_EMAILS` for most of it, and fails and rolls back if anything real is left. The script is the list; note that it deletes every Birthday and replaces the name on every Loan, the kept Users' too;
- it refuses to run if `KEEP_EMAILS` matches nobody;
- if it stops before the scrub has committed (an error, a typo in `KEEP_EMAILS`, Ctrl-C), it drops `shelf_prod_copy`, so no unscrubbed copy stays behind. A process killed outright (`kill -9`, power loss) cannot clean up: drop the database by hand.

```bash
NEON_DIRECT_URL='postgres://…' KEEP_EMAILS='you@example.com' infra/pull-prod.sh
```

Tested end to end against a local stand-in for Neon (2026-12-20): sessions and invitations stayed behind, every other User was anonymised, notes were blanked. The first pull from the real Neon needs at least one User there (your Admin row), because the scrub refuses to run when `KEEP_EMAILS` matches nobody.

Needs PostgreSQL 19 (client tools and a local server). Sign in locally with a separate dev OAuth client; your kept row keeps your real `google_sub`.

Whenever a migration adds a column holding personal data (emails, free text, names), extend `scrub.sql` in the same change. `apps/api/tests/api/prod_copy.rs` fails until every text column is scrubbed, excluded from the dump or allowlisted with a reason.
