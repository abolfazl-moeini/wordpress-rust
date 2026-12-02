# Multi-stage production container for WordPress Rust (wprs) — SPEC §9.7.
# Build from the repository root:
#   docker build -f deploy/Dockerfile -t wprs:latest .

FROM rust:1-bookworm AS builder

WORKDIR /src

# Copy workspace manifests first to improve layer caching.
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY extensions ./extensions
COPY assets ./assets
COPY reference ./reference

# Production binary without development harness-commands.
ENV CARGO_INCREMENTAL=0
RUN cargo build --release --no-default-features --locked -p wprs --bin wprs \
    && strip /src/target/release/wprs

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 1000 wprs \
    && useradd --system --uid 1000 --gid wprs --home-dir /srv/wprs --shell /usr/sbin/nologin wprs

WORKDIR /srv/wprs

COPY --from=builder /src/target/release/wprs /usr/local/bin/wprs

# Ship pure runtime static assets (JS, CSS, images, block.json, bundled themes, stock plugins).
COPY assets/ /srv/wprs/

# Only uploads, languages, cache and logs need write access (SPEC §9.7).
RUN mkdir -p /srv/wprs/wp-content/uploads \
             /srv/wprs/wp-content/languages \
             /srv/wprs/wp-content/cache \
             /var/log/wprs \
    && chown -R wprs:wprs /srv/wprs/wp-content/uploads \
                          /srv/wprs/wp-content/languages \
                          /srv/wprs/wp-content/cache \
                          /var/log/wprs

USER wprs

EXPOSE 8080

HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8080/__wprs/health >/dev/null || exit 1

ENTRYPOINT ["/usr/local/bin/wprs"]
CMD ["serve", "--config", "/srv/wprs/wprs.toml", "--listen", "0.0.0.0:8080", "--root", "/srv/wprs"]
