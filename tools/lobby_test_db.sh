#!/usr/bin/env bash
# A throwaway PostgreSQL for the lobby server's tests (crates/ee_lobby_server), in Docker on 127.0.0.1:55432.
#   tools/lobby_test_db.sh start   # starts it (or finds it running) and prints the variable to export
#   tools/lobby_test_db.sh stop    # removes the container and its anonymous data volume
set -euo pipefail
name=ee-lobby-test-db
port=${EE_LOBBY_TEST_DB_PORT:-55432}
url="postgres://postgres:ee-lobby-test@127.0.0.1:${port}/postgres"
case "${1:-start}" in
start)
    if [ -z "$(docker ps -q -f name="^${name}$")" ]; then
        docker rm -fv "$name" >/dev/null 2>&1 || true
        # Each test creates a database. Keep the cluster on disk between runs.
        docker run -d --name "$name" -e POSTGRES_PASSWORD=ee-lobby-test -p "127.0.0.1:${port}:5432" \
            --mount type=volume,dst=/var/lib/postgresql/data \
            postgres:17-alpine -c max_connections=500 -c fsync=off >/dev/null
        for _ in $(seq 60); do
            docker exec "$name" pg_isready -U postgres -h 127.0.0.1 >/dev/null 2>&1 && break
            sleep 0.5
        done
    fi
    echo "export EE_LOBBY_TEST_DATABASE_URL=$url"
    ;;
stop) docker rm -fv "$name" >/dev/null ;;
*) echo "usage: $0 start|stop" >&2; exit 2 ;;
esac
