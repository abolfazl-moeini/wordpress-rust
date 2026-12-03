# Multi-stage production container for WordPress Rust (wprs).
# Works directly with:
#   - Vercel Container Runtime (auto-detected via root Dockerfile + vercel.json)
#   - Cloudflare Containers (deploy/cloudflare/wrangler.jsonc)
#   - Fly.io, Railway, Render, and standard Docker (`docker build -t wprs .`)

FROM rust:1-bookworm AS builder

WORKDIR /src

# Copy workspace manifests and source.
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY wp-content ./wp-content
COPY assets ./assets
COPY deploy/entrypoint.sh ./deploy/entrypoint.sh

# Production release binary (thin LTO keeps Docker build RAM and time low on CI/PaaS builders).
ENV CARGO_INCREMENTAL=0 \
    CARGO_PROFILE_RELEASE_LTO=thin \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
RUN cargo build --release --no-default-features --locked -p wprs --bin wprs \
    && strip /src/target/release/wprs \
    && mkdir -p /srv/stage \
    && cp -R /src/assets/. /srv/stage/ \
    && mkdir -p /srv/stage/wp-content \
    && cp -R /src/wp-content/. /srv/stage/wp-content/ \
    && find /srv/stage/wp-content \( -name 'Cargo.toml' -o -name 'Cargo.lock' -o -name '*.rs' \) -delete \
    && find /srv/stage/wp-content -type d \( -name 'src' -o -name 'target' -o -name 'tests' -o -name 'uploads' -o -name 'cache' -o -name 'languages' -o -name 'database' \) -prune -exec rm -rf {} +

FROM debian:bookworm-slim AS runtime

ARG TARGETARCH
ARG LITESTREAM_VERSION=0.5.19

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && case "${TARGETARCH:-$(uname -m)}" in \
         amd64|x86_64) ls_arch="x86_64" ;; \
         arm64|aarch64) ls_arch="arm64" ;; \
         *) echo "Unsupported arch: ${TARGETARCH:-$(uname -m)}" >&2; exit 1 ;; \
       esac \
    && curl -fsSL "https://github.com/benbjohnson/litestream/releases/download/v${LITESTREAM_VERSION}/litestream-${LITESTREAM_VERSION}-linux-${ls_arch}.tar.gz" \
       | tar -xz -C /usr/local/bin litestream \
    && chmod 0755 /usr/local/bin/litestream \
    && groupadd --system --gid 1000 wprs \
    && useradd --system --uid 1000 --gid wprs --home-dir /srv/wprs --shell /usr/sbin/nologin wprs

WORKDIR /srv/wprs

COPY --from=builder /src/target/release/wprs /usr/local/bin/wprs
COPY --from=builder /src/deploy/entrypoint.sh /usr/local/bin/wprs-entrypoint.sh
COPY --from=builder /srv/stage/ /srv/wprs/

RUN chmod 0755 /usr/local/bin/wprs-entrypoint.sh \
    && mkdir -p /srv/wprs/wp-content/uploads \
             /srv/wprs/wp-content/database \
             /srv/wprs/wp-content/languages \
             /srv/wprs/wp-content/cache \
             /var/log/wprs \
    && chown -R wprs:wprs /srv/wprs/wp-content/uploads \
                          /srv/wprs/wp-content/database \
                          /srv/wprs/wp-content/languages \
                          /srv/wprs/wp-content/cache \
                          /var/log/wprs

USER wprs

EXPOSE 8080

HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:${PORT:-8080}/__wprs/health >/dev/null || exit 1

ENTRYPOINT ["/usr/local/bin/wprs-entrypoint.sh"]
CMD []
