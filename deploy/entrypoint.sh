#!/usr/bin/env sh
set -eu

WPRS_BIN="${WPRS_BIN:-/usr/local/bin/wprs}"
WPRS_ROOT="${WPRS_ROOT:-/srv/wprs}"
CONFIG_PATH="${WPRS_CONFIG:-${WPRS_ROOT}/wprs.toml}"
PORT="${PORT:-8080}"

toml_escape() {
  printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g'
}

# Derive site URL from WPRS_SITE_URL or Vercel's automatic deployment URLs.
SITE_URL="${WPRS_SITE_URL:-}"
if [ -z "$SITE_URL" ] && [ -n "${VERCEL_PROJECT_PRODUCTION_URL:-}" ]; then
  SITE_URL="https://${VERCEL_PROJECT_PRODUCTION_URL}"
elif [ -z "$SITE_URL" ] && [ -n "${VERCEL_URL:-}" ]; then
  SITE_URL="https://${VERCEL_URL}"
fi

# When no wprs.toml is mounted (Vercel Container Runtime, Cloudflare Containers,
# Fly.io, Railway, Render), generate one in /tmp/wprs.toml from env vars.
if [ ! -f "$CONFIG_PATH" ]; then
  CONFIG_PATH="${WPRS_GENERATED_CONFIG:-/tmp/wprs.toml}"
  DB_URL="${WPRS_DATABASE_URL:-${DATABASE_URL:-${POSTGRES_URL:-${POSTGRES_PRISMA_URL:-}}}}"
  DB_PREFIX="${WPRS_DB_PREFIX:-wp_}"
  SQLITE_PATH="${WPRS_SQLITE_PATH:-${WPRS_ROOT}/wp-content/database/site.sqlite}"

  STORAGE_DRIVER="${WPRS_STORAGE_DRIVER:-}"
  if [ -z "$STORAGE_DRIVER" ]; then
    if [ -n "${BLOB_READ_WRITE_TOKEN:-}" ]; then
      STORAGE_DRIVER="vercel_blob"
    elif [ -n "${R2_BUCKET:-${S3_BUCKET:-}}" ]; then
      STORAGE_DRIVER="s3"
    else
      STORAGE_DRIVER="local"
    fi
  fi

  # Multi-replica serverless hosts (such as Vercel Fluid Compute) disable
  # process-local caching by default so concurrent replicas stay consistent.
  if [ -n "${VERCEL:-}" ]; then
    DEFAULT_CACHE="false"
  else
    DEFAULT_CACHE="true"
  fi
  CACHE_SHARED="${WPRS_CACHE_SHARED:-$DEFAULT_CACHE}"
  PAGE_CACHE="${WPRS_PAGE_CACHE:-$DEFAULT_CACHE}"

  # Derive deterministic 64-hex keys from WPRS_SECRET_SEED if set (recommended
  # so login cookies persist across container restarts), else generate random keys.
  gen_key() {
    label="$1"
    if [ -n "${WPRS_SECRET_SEED:-}" ]; then
      if command -v sha256sum >/dev/null 2>&1; then
        printf '%s:%s' "$WPRS_SECRET_SEED" "$label" | sha256sum | cut -d' ' -f1
      else
        printf '%s:%s' "$WPRS_SECRET_SEED" "$label" | shasum -a 256 | cut -d' ' -f1
      fi
    else
      od -An -tx1 -N32 /dev/urandom | tr -d ' \n'
    fi
  }

  if [ -z "${WPRS_SECRET_SEED:-}" ]; then
    echo "wprs: WPRS_SECRET_SEED not set; generating ephemeral auth salts (set WPRS_SECRET_SEED to keep sessions across restarts)" >&2
  fi

  {
    echo "[database]"
    if [ -n "$DB_URL" ]; then
      printf 'url = "%s"\n' "$(toml_escape "$DB_URL")"
    else
      echo 'driver = "sqlite"'
      printf 'path = "%s"\n' "$(toml_escape "$SQLITE_PATH")"
    fi
    printf 'prefix = "%s"\n' "$(toml_escape "$DB_PREFIX")"
    printf 'pool_max = %s\n' "${WPRS_DB_POOL_MAX:-16}"
    echo ""
    echo "[storage]"
    printf 'driver = "%s"\n' "$(toml_escape "$STORAGE_DRIVER")"
    echo ""
    echo "[cache]"
    printf 'shared = %s\n' "$CACHE_SHARED"
    printf 'page_cache = %s\n' "$PAGE_CACHE"
    echo ""
    echo "[server]"
    echo "compression = true"
    echo "bundle_admin_scripts = true"
    echo ""
    echo "[mail]"
    echo 'transport = "log"'
    echo 'log_path = "/tmp/wprs-mail.jsonl"'
    echo ""
    echo "[wordpress]"
    case "$SITE_URL" in
      https://*)
        echo "FORCE_SSL_ADMIN = true"
        ;;
      *)
        if [ -n "${VERCEL:-}" ]; then
          echo "FORCE_SSL_ADMIN = true"
        fi
        ;;
    esac
    printf 'AUTH_KEY = "%s"\n' "$(gen_key AUTH_KEY)"
    printf 'SECURE_AUTH_KEY = "%s"\n' "$(gen_key SECURE_AUTH_KEY)"
    printf 'LOGGED_IN_KEY = "%s"\n' "$(gen_key LOGGED_IN_KEY)"
    printf 'NONCE_KEY = "%s"\n' "$(gen_key NONCE_KEY)"
    printf 'AUTH_SALT = "%s"\n' "$(gen_key AUTH_SALT)"
    printf 'SECURE_AUTH_SALT = "%s"\n' "$(gen_key SECURE_AUTH_SALT)"
    printf 'LOGGED_IN_SALT = "%s"\n' "$(gen_key LOGGED_IN_SALT)"
    printf 'NONCE_SALT = "%s"\n' "$(gen_key NONCE_SALT)"
  } > "$CONFIG_PATH"
  chmod 600 "$CONFIG_PATH"
fi

if [ "$#" -gt 0 ]; then
  exec "$WPRS_BIN" "$@"
fi

# Optional zero-click first-boot install when admin credentials are provided.
# If the database is already installed, `wprs install` safely refuses without
# modifying data, and we continue straight into `wprs serve`.
if [ -n "${WPRS_ADMIN_EMAIL:-}" ] && [ -n "${WPRS_ADMIN_PASSWORD:-}" ] && [ -n "$SITE_URL" ]; then
  if printf '%s\n' "$WPRS_ADMIN_PASSWORD" | "$WPRS_BIN" install \
      --config "$CONFIG_PATH" \
      --url "$SITE_URL" \
      --title "${WPRS_SITE_TITLE:-WordPress}" \
      --admin-user "${WPRS_ADMIN_USER:-admin}" \
      --admin-email "$WPRS_ADMIN_EMAIL" \
      --admin-password-stdin >/dev/null 2>&1; then
    echo "wprs: initialized fresh WordPress site at ${SITE_URL}" >&2
  fi
fi

exec "$WPRS_BIN" serve \
  --config "$CONFIG_PATH" \
  --listen "0.0.0.0:${PORT}" \
  --root "$WPRS_ROOT"
