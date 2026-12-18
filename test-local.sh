#!/usr/bin/env bash
set -euo pipefail

# Start local Postgres (if needed), build and start the server,
# run integration tests, then stop the server.

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
SERVER_LOG=$(mktemp)
SERVER_PID=""

CONTAINER_NAME="mtg-postgres"
PG_USER="mtg_admin"
PG_PASS="localdev"
PG_DB="mtg"
PG_PORT="5432"

# finch can be installed and still fail (it needs sudo on a Cloud Desktop),
# so take the first runtime that can list containers.
RUNTIME=""
for candidate in finch docker; do
    if command -v "$candidate" &>/dev/null && "$candidate" ps &>/dev/null; then
        RUNTIME="$candidate"
        break
    fi
done
if [ -z "$RUNTIME" ]; then
    echo "Error: neither finch nor docker can list containers."
    exit 1
fi

cleanup() {
    if [ -n "$SERVER_PID" ]; then
        kill "$SERVER_PID" 2>/dev/null || true
        wait "$SERVER_PID" 2>/dev/null || true
    fi
    rm -f "$SERVER_LOG"
}
trap cleanup EXIT

# --- Postgres ---
if $RUNTIME ps --format '{{.Names}}' | grep -q "^${CONTAINER_NAME}$"; then
    echo "✓ Postgres already running"
elif $RUNTIME ps -a --format '{{.Names}}' | grep -q "^${CONTAINER_NAME}$"; then
    echo "Starting existing Postgres container..."
    $RUNTIME start "$CONTAINER_NAME"
else
    echo "Creating Postgres container..."
    $RUNTIME run -d --name "$CONTAINER_NAME" \
        -e POSTGRES_USER="$PG_USER" \
        -e POSTGRES_PASSWORD="$PG_PASS" \
        -e POSTGRES_DB="$PG_DB" \
        -p "$PG_PORT":5432 \
        postgres:16
fi

PG_WAIT_TRIES=30
SERVER_WAIT_TRIES=30
SERVER_WAIT_INTERVAL_S=2

echo -n "Waiting for Postgres..."
pg_ready=false
for _ in $(seq 1 "$PG_WAIT_TRIES"); do
    if $RUNTIME exec "$CONTAINER_NAME" pg_isready -U "$PG_USER" -d "$PG_DB" &>/dev/null; then
        echo " ready"
        pg_ready=true
        break
    fi
    echo -n "."
    sleep 1
done
if [ "$pg_ready" != true ]; then
    echo " Postgres did not answer pg_isready within ${PG_WAIT_TRIES} s."
    exit 1
fi

# --- Server ---
# A debug build answers a request several times slower, and on a loaded
# machine that is what pushes the long game tests past their timeouts.
echo "Building server..."
cargo build --release --bin mtg-server --manifest-path "$SCRIPT_DIR/server/Cargo.toml"

# A new container has no games table until the server first starts.
echo "Clearing old test games..."
psql_in_container() {
    $RUNTIME exec "$CONTAINER_NAME" psql -U "$PG_USER" -d "$PG_DB" -v ON_ERROR_STOP=1 -tAc "$1"
}
if [ -n "$(psql_in_container "SELECT to_regclass('games');")" ]; then
    psql_in_container "DELETE FROM games;" > /dev/null
fi

# The server inherits MTG_GAME_SEED from the caller. A deployed stage shuffles
# at random and the tests have to pass there, so pin the seed only to replay
# a run.
if [ -n "${MTG_GAME_SEED:-}" ]; then
    echo "Pinning every game to seed ${MTG_GAME_SEED}"
fi

echo "Starting server..."
DATABASE_URL="host=localhost port=${PG_PORT} user=${PG_USER} password=${PG_PASS} dbname=${PG_DB}" \
  RUST_LOG=info \
  cargo run --release --bin mtg-server --manifest-path "$SCRIPT_DIR/server/Cargo.toml" > "$SERVER_LOG" 2>&1 &
SERVER_PID=$!

echo -n "Waiting for server..."
server_ready=false
for _ in $(seq 1 "$SERVER_WAIT_TRIES"); do
    if curl -sf http://localhost:13734/ping > /dev/null 2>&1; then
        echo " ready"
        server_ready=true
        break
    fi
    if ! kill -0 "$SERVER_PID" 2>/dev/null; then
        echo " server crashed!"
        cat "$SERVER_LOG"
        exit 1
    fi
    echo -n "."
    sleep "$SERVER_WAIT_INTERVAL_S"
done
if [ "$server_ready" != true ]; then
    echo " the server did not answer /ping within $((SERVER_WAIT_TRIES * SERVER_WAIT_INTERVAL_S)) s."
    tail -30 "$SERVER_LOG"
    exit 1
fi

# --- Tests ---
echo "Running integration tests..."
cd "$SCRIPT_DIR/integration-tests"
TEST_EXIT=0
API_URL=http://localhost:13734 npm test || TEST_EXIT=$?

if [ $TEST_EXIT -ne 0 ]; then
    echo ""
    echo "--- Server log ---"
    tail -30 "$SERVER_LOG"
fi

exit $TEST_EXIT
