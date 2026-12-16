#!/usr/bin/env bash
# Runs the browser tests against a Postgres and a game server that only this
# script uses, so it can run beside ./test-local.sh. Arguments go to Playwright.
#
# Each spec file names the game seed its steps follow in a line like
# `const GAME_SEED = 4;`. The server deals every game from one seed, so the
# script starts it once per seed and runs Playwright with E2E_GAME_SEED set.
# The specs of the other seeds skip themselves in that run.
set -euo pipefail

FRONTEND_DIR="$(cd "$(dirname "$0")/.." && pwd)"
REPO_DIR="$(cd "$FRONTEND_DIR/.." && pwd)"
E2E_DIR="$FRONTEND_DIR/e2e"

PG_CONTAINER="mtg-e2e-pg"
SERVER_CONTAINER="mtg-e2e-server"
NETWORK="mtg-e2e"
PG_IMAGE="postgres:16"
PG_PORT="55433"
PG_CONTAINER_PORT="5432"
SERVER_PORT="13735"
# The server always listens on this port, so it runs in a container that maps it.
SERVER_LISTEN_PORT="13734"
PG_USER="mtg_admin"
PG_PASS="localdev"
PG_DB="mtg"
SERVER_BINARY="$REPO_DIR/target/release/mtg-server"
SEED_LINE='^const GAME_SEED = [0-9]+;$'

port_in_use() {
    ss -ltn | grep -q ":$1 "
}

container_runs() {
    docker ps --format '{{.Names}}' | grep -qx "$1"
}

cleanup() {
    docker rm -f "$SERVER_CONTAINER" >/dev/null 2>&1 || true
}
trap cleanup EXIT

missing="$(grep -LE "$SEED_LINE" "$E2E_DIR"/*.e2e.ts || true)"
if [ -n "$missing" ]; then
    echo "These spec files name no GAME_SEED:"
    echo "$missing"
    exit 1
fi
seeds="$(grep -hoE "$SEED_LINE" "$E2E_DIR"/*.e2e.ts | grep -oE '[0-9]+' | sort -un)"

docker rm -f "$SERVER_CONTAINER" >/dev/null 2>&1 || true
if port_in_use "$SERVER_PORT"; then
    echo "Port $SERVER_PORT is in use."
    exit 1
fi

if ! docker network inspect "$NETWORK" >/dev/null 2>&1; then
    docker network create "$NETWORK" >/dev/null
fi

if container_runs "$PG_CONTAINER"; then
    echo "Postgres $PG_CONTAINER is running"
elif docker ps -a --format '{{.Names}}' | grep -qx "$PG_CONTAINER"; then
    docker start "$PG_CONTAINER" >/dev/null
else
    if port_in_use "$PG_PORT"; then
        echo "Port $PG_PORT is in use."
        exit 1
    fi
    docker run -d --name "$PG_CONTAINER" --network "$NETWORK" \
        -e POSTGRES_USER="$PG_USER" -e POSTGRES_PASSWORD="$PG_PASS" -e POSTGRES_DB="$PG_DB" \
        -p "127.0.0.1:$PG_PORT:$PG_CONTAINER_PORT" "$PG_IMAGE" >/dev/null
fi
# A new container first runs a setup server on the Unix socket only, so the
# check goes over TCP to wait for the real server.
until docker exec "$PG_CONTAINER" pg_isready -h 127.0.0.1 -U "$PG_USER" -d "$PG_DB" >/dev/null 2>&1; do
    sleep 1
done
# The server reaches Postgres by container name, because the published port
# only listens on the host loopback.
if ! docker inspect "$PG_CONTAINER" --format '{{json .NetworkSettings.Networks}}' | grep -q "\"$NETWORK\""; then
    docker network connect "$NETWORK" "$PG_CONTAINER"
fi

cargo build --release --bin mtg-server --manifest-path "$REPO_DIR/server/Cargo.toml"

start_server() {
    docker rm -f "$SERVER_CONTAINER" >/dev/null 2>&1 || true
    # The Postgres image has the shared libraries the server binary links against.
    docker run -d --name "$SERVER_CONTAINER" --network "$NETWORK" \
        -p "127.0.0.1:$SERVER_PORT:$SERVER_LISTEN_PORT" \
        -v "$SERVER_BINARY:/usr/local/bin/mtg-server:ro" \
        -e DATABASE_URL="host=$PG_CONTAINER port=$PG_CONTAINER_PORT user=$PG_USER password=$PG_PASS dbname=$PG_DB" \
        -e MTG_GAME_SEED="$1" -e RUST_LOG=info \
        --entrypoint /usr/local/bin/mtg-server "$PG_IMAGE" >/dev/null

    until curl -sf "http://localhost:$SERVER_PORT/ping" >/dev/null; do
        if ! container_runs "$SERVER_CONTAINER"; then
            docker logs "$SERVER_CONTAINER"
            exit 1
        fi
        sleep 1
    done
}

cd "$FRONTEND_DIR"
for seed in $seeds; do
    echo "Game seed $seed"
    start_server "$seed"
    if ! E2E_SERVER_URL="http://localhost:$SERVER_PORT" E2E_GAME_SEED="$seed" npx playwright test "$@"; then
        echo "Server errors with game seed $seed:"
        docker logs "$SERVER_CONTAINER" 2>&1 | grep -iE "error|panic" | tail -n 40
        exit 1
    fi
done
