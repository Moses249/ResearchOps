#!/bin/sh
# Sourced by the official Postgres entrypoint. Separate non-superuser application role.
set -eu
app_password="$(cat /run/researchops-app/password)"
case "$app_password" in *[!0-9a-f]*|'') echo 'Invalid local credential' >&2; exit 1;; esac
[ "${#app_password}" -eq 64 ] || exit 1
psql -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" --set=app_password="$app_password" <<'SQL'
CREATE ROLE researchops LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION PASSWORD :'app_password';
GRANT CONNECT, CREATE ON DATABASE researchops TO researchops;
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
SQL
unset app_password
