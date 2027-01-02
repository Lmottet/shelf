#!/usr/bin/env bash
# Copy production into a local, anonymised database `shelf_prod_copy`.
#
#   NEON_DIRECT_URL='postgres://…' KEEP_EMAILS='you@example.com' infra/pull-prod.sh
#
# Needs PostgreSQL 19 client tools (pg_dump, pg_restore, psql) on PATH and a local
# Postgres 19 server you can create databases and the `citext`, `unaccent` and `btree_gist` extensions on. Local
# access uses the standard libpq variables (PGHOST, PGPORT, PGUSER, PGPASSWORD);
# they default to localhost:5432 and the current OS user. Production is only read.
# If the script stops before the scrub has committed, it drops the copy.
set -euo pipefail
: "${NEON_DIRECT_URL:?set NEON_DIRECT_URL to the Neon direct connection string}"
: "${KEEP_EMAILS:?set KEEP_EMAILS to your own Admin email (comma-separated for more)}"

export PGHOST="${PGHOST:-localhost}" PGPORT="${PGPORT:-5432}"
COPY_DB=shelf_prod_copy
cd "$(dirname "$0")/.."

# pg_dump must be at least Neon's major; a restore into an older server can fail.
for tool in pg_dump pg_restore psql; do
  command -v "$tool" >/dev/null || { echo "$tool not found on PATH (install PostgreSQL 19)" >&2; exit 1; }
done
server_major=$(psql -d postgres -Atc "SHOW server_version_num")
[ "${server_major:0:2}" -ge 19 ] || { echo "local server is older than Postgres 19" >&2; exit 1; }

drop_copy="DROP DATABASE IF EXISTS $COPY_DB WITH (FORCE)"
psql -d postgres -v ON_ERROR_STOP=1 -c "$drop_copy"

# From here until the scrub commits, the copy holds real data: any way out of the
# script, Ctrl-C included, drops it.
scrubbed=false
drop_unscrubbed() {
  status=$?
  if ! $scrubbed; then
    trap '' INT TERM HUP
    psql -d postgres -v ON_ERROR_STOP=1 -c "$drop_copy" >&2 ||
      echo "WARNING: $COPY_DB may hold real production data. Drop it by hand: $drop_copy" >&2
  fi
  exit "$status"
}
trap drop_unscrubbed EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
psql -d postgres -v ON_ERROR_STOP=1 -c "CREATE DATABASE $COPY_DB"

# Sessions, their push tokens, invitations and login attempts never leave
# production: their rows are skipped at the source, so live tokens do not touch
# this machine.
pg_dump --format=custom --no-owner --no-acl \
  --exclude-table-data=sessions \
  --exclude-table-data=push_tokens \
  --exclude-table-data=invitations \
  --exclude-table-data=login_attempts \
  --dbname="$NEON_DIRECT_URL" |
  pg_restore --no-owner --no-acl --exit-on-error --dbname="$COPY_DB"

psql -d "$COPY_DB" -v ON_ERROR_STOP=1 -v keep_emails="$KEEP_EMAILS" -f infra/scrub.sql
scrubbed=true

echo "Done. Point DATABASE_URL at postgres://<user>@localhost:$PGPORT/$COPY_DB"
