#!/usr/bin/env bash
# Runs the browser test against a Postgres and a game server that only this
# script uses, so it can run beside ./test-local.sh. Arguments go to Playwright.
set -euo pipefail

FRONTEND_DIR="$(cd "$(dirname "$0")/.." && pwd)"
REPO_DIR="$(cd "$FRONTEND_DIR/.." && pwd)"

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
GAME_SEED="4"
SERVER_BINARY="$REPO_DIR/target/release/mtg-server"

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

# The Postgres image has the shared libraries the server binary links against.
docker run -d --name "$SERVER_CONTAINER" --network "$NETWORK" \
    -p "127.0.0.1:$SERVER_PORT:$SERVER_LISTEN_PORT" \
    -v "$SERVER_BINARY:/usr/local/bin/mtg-server:ro" \
    -e DATABASE_URL="host=$PG_CONTAINER port=$PG_CONTAINER_PORT user=$PG_USER password=$PG_PASS dbname=$PG_DB" \
    -e MTG_GAME_SEED="$GAME_SEED" -e RUST_LOG=info \
    --entrypoint /usr/local/bin/mtg-server "$PG_IMAGE" >/dev/null

until curl -sf "http://localhost:$SERVER_PORT/ping" >/dev/null; do
    if ! container_runs "$SERVER_CONTAINER"; then
        docker logs "$SERVER_CONTAINER"
        exit 1
    fi
    sleep 1
done

cd "$FRONTEND_DIR"
E2E_SERVER_URL="http://localhost:$SERVER_PORT" npx playwright test "$@"
