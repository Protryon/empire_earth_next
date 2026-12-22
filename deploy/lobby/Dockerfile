# The lobby server's image (crates/ee_lobby_server). Build from the repository's root:
#
#   docker build -f deploy/lobby/Dockerfile -t ee-lobby-server .
#
# Dockerfile.dockerignore (beside this file) keeps the context to the workspace's manifests and crates.

ARG RUST_VERSION=1.99.1

FROM rust:${RUST_VERSION}-slim-bookworm AS build
ARG RUST_VERSION
# The image's own toolchain, not rust-toolchain.toml's (which adds the game's cross targets).
ENV RUSTUP_TOOLCHAIN=${RUST_VERSION}
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
# Only the server and what it depends on are compiled; the other members only need their manifests.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p ee_lobby_server --bin ee-lobby-server \
    && cp target/release/ee-lobby-server /usr/local/bin/ee-lobby-server

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --home-dir /var/lib/ee-lobby --create-home ee-lobby
COPY --from=build /usr/local/bin/ee-lobby-server /usr/local/bin/ee-lobby-server
USER ee-lobby
WORKDIR /var/lib/ee-lobby
ENV EE_LOBBY_LISTEN=0.0.0.0:8080 \
    EE_LOBBY_FILES_DIR=/var/lib/ee-lobby/files \
    EE_LOBBY_LOG_FORMAT=json
VOLUME /var/lib/ee-lobby/files
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/ee-lobby-server"]
