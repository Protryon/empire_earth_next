# Running the lobby server

`ee-lobby-server` (crates/ee_lobby_server) is one process: accounts, rooms, chat, the game list, staging, files and
the relay over one HTTP origin, with PostgreSQL for what lasts. TLS is a reverse proxy's (Caddy, Cloudflare or both).
docs/progress/lobby-protocol-plan.md has the design and the owner's decisions.

- `Dockerfile`: the image, built from the repository's root: `docker build -f deploy/lobby/Dockerfile .`.
- `docker-compose.yml`: PostgreSQL 17 and the server; `--profile caddy` adds Caddy for TLS (`Caddyfile`). Settings
  go in `lobby.env` (start from `lobby.env.example`), the database password in `EE_LOBBY_DB_PASSWORD`.

The server applies its migrations at start-up, then releases the file references of the previous run's games (games
live in memory) and starts the maintenance task.

## Upgrading for 16 players

Rebuild the lobby server with the updated `ee_lobby_api` and `ee_lobby_rooms` crates before hosting
larger games. The v1 API now accepts `maxPlayers` from 2 to 16. Older servers reject rooms above
8 players. Players and observers share 16 slots, so a 16-player room has no observer slots.
No schema change is needed. Let active games finish before restarting the server.

All players in a game need a matching client build, game data and simulation mods. The embedded LAN
server ships with the desktop game. For browser crossplay, publish the matching Worker, web client
and setup catalog together, following the [web client guide](../../tools/wasm/README.md#continuous-deployment).

## Endpoints for operators

- `GET /healthz`: the process answers (always 200).
- `GET /readyz`: 200 when the database answers, 503 otherwise (a load balancer's check).
- `GET /metrics`: Prometheus text. Off by default; `EE_LOBBY_METRICS=127.0.0.1:9090` serves it, with `/healthz` and
  `/readyz`, on a separate admin listener (keep that one private); `main` serves it on the public listener (then
  block `/metrics` at the proxy). Series: `ee_lobby_http_requests_total{method,route,status}` (routes are templates
  such as `/v1/games/{game_id}`), `ee_lobby_event_streams`, `ee_lobby_relay_connections`,
  `ee_lobby_games{status}`, `ee_lobby_rate_limit_buckets`.

## Settings

Every setting is an environment variable; only the database URL is required.

| Variable | Default | Meaning |
| --- | --- | --- |
| `EE_LOBBY_DATABASE_URL` | (required) | PostgreSQL connection string. |
| `EE_LOBBY_LISTEN` | `127.0.0.1:8080` | The address to listen on (the image: `0.0.0.0:8080`). |
| `EE_LOBBY_PUBLIC_URL` | `http://127.0.0.1:8080/` | The URL clients reach the service at; launches derive the relay's `wss://` URL from it. |
| `EE_LOBBY_NAME` | `Empire Earth lobby` | The server's name (`GET /v1/info`). |
| `EE_LOBBY_MIN_CLIENT_VERSION` | `0.1.0` | Older clients are refused at sign-in (`client_too_old`). |
| `EE_LOBBY_MOTD` | none | The message of the day. |
| `EE_LOBBY_TERMS_FILE`, `EE_LOBBY_TERMS_VERSION` | none | The terms of use (a text file) and their version, which new accounts must accept. Set both or neither. |
| `EE_LOBBY_SMTP_URL`, `EE_LOBBY_MAIL_FROM` | none | Mail, optional: an SMTP URL (lettre's form, e.g. `smtps://user:pass@smtp.example.org`) and the sender address. Set both or neither. With mail the server verifies addresses and sends password resets; without it addresses stay unverified and an admin resets passwords (`ee-lobby-server admin reset-password <name>`, the new password on stdin). |
| `EE_LOBBY_FILES_DIR` | `lobby-files` | Where uploaded scenarios and saved games are stored (the image: a volume). |
| `EE_LOBBY_MAX_FILE_BYTES` | `16777216` | The largest upload. Behind Cloudflare keep it under its body limit (100 MB on the free plan). An upload whose `Content-Length` is larger is refused before it is read. |
| `EE_LOBBY_TRUSTED_PROXY` | none | Comma-separated networks of reverse proxies whose client-address headers are believed; `cloudflare` stands for Cloudflare's ranges. See "The client address". |
| `EE_LOBBY_RATE_LIMITS` | `on` | `off` turns the limits below off (not the chat limit). |
| `EE_LOBBY_RATE_GLOBAL` | `1200/60` | Every request, per client address (`count/seconds`). Players behind one NAT share it. |
| `EE_LOBBY_RATE_SIGN_IN` | `30/300` | Sign-in, refresh, account creation and password changes and resets, per address. |
| `EE_LOBBY_RATE_ROOMS` | `10/60` | Room creation, per account. |
| `EE_LOBBY_RATE_REPORTS` | `10/3600` | Reports, per account. |
| `EE_LOBBY_RATE_GAME_CHAT` | `10/10` | Game and team chat, per account (room chat and whispers have their own limit). |
| `EE_LOBBY_RATE_UPLOADS` | `30/3600` | File uploads, per account. |
| `EE_LOBBY_SWEEP_INTERVAL_SECS` | `3600` | How often expired tokens, old reports and unused files are deleted. |
| `EE_LOBBY_REPORT_RETENTION_DAYS` | `90` | How long a report is kept. |
| `EE_LOBBY_FILE_RETENTION_DAYS` | `30` | How long a file is kept after its last use (an upload, a download, the end of the last game using it). |
| `EE_LOBBY_METRICS` | `off` | `off`, `main` or an admin address (`127.0.0.1:9090`). |
| `EE_LOBBY_LOG_FORMAT` | `text` | `json`: one JSON object per line (the image's default). `RUST_LOG` filters (default `info`). |

A refused request carries a problem code; a rate limit is `rate_limited` (429) with `Retry-After` in seconds.
Passwords and tokens are never logged. Chat is never stored.

Integration tests use `EE_LOBBY_TEST_DATABASE_URL`. Set `EE_LOBBY_REQUIRE_DB=1` to fail if it is missing.
`tools/lobby_test_db.sh start` runs PostgreSQL in Docker with an anonymous disk volume. Test databases
accumulate while the container runs. Once all local tests and lobby harnesses have finished, run
`tools/lobby_test_db.sh stop` to remove the container, volume and all test databases.

## The client address

Rate limits and logs need the client's address. Without `EE_LOBBY_TRUSTED_PROXY` it is the TCP peer's, and the
forwarding headers are ignored (any client can send them). With it, a request whose peer is in one of the listed
networks takes `CF-Connecting-IP`, or else the last address in `X-Forwarded-For` that is not itself a trusted proxy.

- Cloudflare straight to the server: `EE_LOBBY_TRUSTED_PROXY=cloudflare`.
- Caddy alone: the network Caddy connects from (in compose, e.g. `172.16.0.0/12`).
- Cloudflare, then Caddy: both (`cloudflare,172.16.0.0/12`). The server then believes `CF-Connecting-IP` from
  Caddy, so the origin must only be reachable through Cloudflare: firewall ports 80/443 to Cloudflare's ranges, or
  use a Cloudflare Tunnel.

The embedded Cloudflare list is in `crates/ee_lobby_server/src/net.rs` (`CLOUDFLARE_RANGES`), with where to refresh
it from (<https://www.cloudflare.com/ips/>).

## Behind Cloudflare

- DNS: the lobby's record proxied (orange cloud).
- SSL/TLS: "Full (strict)", with a Cloudflare origin certificate on the origin (Caddy: the `tls` line in the
  `Caddyfile`), or Caddy's own certificate.
- Network: WebSockets on (the relay is `wss://.../v1/games/{id}/relay`).
- Caching: none for `/v1/*` (a Cache Rule "bypass cache" on the hostname, or on `/v1/*`). The event stream is sent
  with `Cache-Control: no-cache` and `X-Accel-Buffering: no`; keep "Rocket Loader", "Email Obfuscation" and other
  HTML rewriting off for the hostname.
- Timeouts: Cloudflare drops a connection idle for 100 s. The event stream sends a keep-alive every 15 s, the relay
  every 15 s and drops a peer silent for 45 s, well under it.
- Bodies: uploads go up to `EE_LOBBY_MAX_FILE_BYTES`, which must stay under Cloudflare's limit (100 MB free).
- Bot protection: "Bot Fight Mode" and challenges break API clients; leave them off for the hostname or skip them
  for `/v1/*`.

## Admin commands

`ee-lobby-server admin <command> <name>` runs against the configured database and exits:
`reset-password` (reads the new password from the first line of stdin, ends the account's sessions),
`delete-account`, `verify-email`. In the compose setup: `docker compose exec -T lobby ee-lobby-server admin ...`.
