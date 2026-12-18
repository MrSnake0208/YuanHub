#!/bin/sh
set -eu
umask 077
exec "${MIGRATION_PYTHON:-python3}" -I "$(dirname "$0")/scripts/migration.py" "$@"
