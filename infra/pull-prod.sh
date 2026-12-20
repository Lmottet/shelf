#!/usr/bin/env bash
# Copy production into a local, anonymised database `shelf_prod_copy`.
#
#   NEON_DIRECT_URL='postgres://…' KEEP_EMAILS='you@example.com' infra/pull-prod.sh
#
# Needs PostgreSQL 18 client tools (pg_dump, pg_restore, psql) on PATH and a local
# Postgres 18 server you can create databases and the `citext` extension on. Local
# access uses the standard libpq variables (PGHOST, PGPORT, PGUSER, PGPASSWORD);
# they default to localhost:5432 and the current OS user. Production is only read.
set -euo pipefail
: "${NEON_DIRECT_URL:?set NEON_DIRECT_URL to the Neon direct connection string}"
: "${KEEP_EMAILS:?set KEEP_EMAILS to your own Admin email (comma-separated for more)}"

export PGHOST="${PGHOST:-localhost}" PGPORT="${PGPORT:-5432}"
COPY_DB=shelf_prod_copy
cd "$(dirname "$0")/.."

# pg_dump must be at least Neon's major; a restore into an older server can fail.
for tool in pg_dump pg_restore psql; do
  command -v "$tool" >/dev/null || { echo "$tool not found on PATH (install PostgreSQL 18)" >&2; exit 1; }
done
server_major=$(psql -d postgres -Atc "SHOW server_version_num")
[ "${server_major:0:2}" -ge 18 ] || { echo "local server is older than Postgres 18" >&2; exit 1; }

psql -d postgres -v ON_ERROR_STOP=1 \
  -c "DROP DATABASE IF EXISTS $COPY_DB WITH (FORCE)" -c "CREATE DATABASE $COPY_DB"

# Sessions, invitations and login attempts never leave production: their rows are
# skipped at the source, so live tokens do not touch this machine.
pg_dump --format=custom --no-owner --no-acl \
  --exclude-table-data=sessions \
  --exclude-table-data=invitations \
  --exclude-table-data=login_attempts \
  --dbname="$NEON_DIRECT_URL" |
  pg_restore --no-owner --no-acl --exit-on-error --dbname="$COPY_DB"

psql -d "$COPY_DB" -v ON_ERROR_STOP=1 -v keep_emails="$KEEP_EMAILS" -f infra/scrub.sql

echo "Done. Point DATABASE_URL at postgres://<user>@localhost:$PGPORT/$COPY_DB"
