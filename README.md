# WordPress Rust (`wprs`)

A native Rust reimplementation of **WordPress 7.1.4** core under GPLv2-or-later—zero PHP runtime, single self-contained production binary, drop-in WordPress database and static asset compatibility. The technical contract is [SPEC.md](SPEC.md).

---

## Highlights & Feature Set

- **WordPress 7.1.4 Core Parity** — MySQL 8.0 / MariaDB schema (`db_version 61833`), main `WP_Query`, pretty permalinks, canonical redirects, feeds, XML sitemaps, comments, revisions, cron, WXR import/export, and native `wp_mail` (Log, SMTP/STARTTLS/SMTPS, Sendmail).
- **Block Themes & Site Editor** — Full Gutenberg block parser/renderer, `WP_Theme_JSON` global styles, patterns, templates, and bundled block themes (**Twenty Twenty-Five**, **Twenty Twenty-Four**, **Twenty Twenty-Three**).
- **Classic Themes** — Compiled Rust theme crates (including **Twenty Twenty-One** in `extensions/themes/twentytwentyone`).
- **REST API (257/257 routes) & Application Passwords** — Complete core `/wp-json/wp/v2/*` read/write surface, schema validation, permission matrix, and Application Passwords authentication.
- **Multisite Network Admin** — Subdirectory and subdomain networks (`wprs install --multisite [--subdomains]`).
- **XML-RPC (77/77 methods)** — Full core XML-RPC endpoint surface.
- **WP-CLI 2.11.0-Compatible CLI** — Built directly into the binary (`wprs wp ...`).
- **i18n & RTL** — Internationalization, localized admin/front-end strings, and automatic RTL CSS (`load-styles.php` / `load-scripts.php` with conditional ETags).
- **Native Rust Extensions (`wprs-sdk`)** — Compile-time safe plugin and theme SDK shipping with stock **Hello Dolly** (`extensions/plugins/hello-dolly`) and **WPRS-CF** (`extensions/plugins/wprs-cf`, SCF/ACF-compatible Custom Fields with Block Bindings, Shortcodes, REST API, ACF JSON sync, and wp-admin Field Group Builder).

---

## Performance

Measured against PHP 8.3 + OPcache on the 10,000-post / 50,000-comment scale fixture (see [docs/PERFORMANCE.md](docs/PERFORMANCE.md) and [docs/perf/2026-11-29.md](docs/perf/2026-11-29.md), or benchmark your own hardware with `wprs bench`):

| Metric | WordPress Rust (`wprs`) |
| --- | --- |
| **Dynamic 0-SQL (shared object cache)** | **~25× faster** than PHP-FPM |
| **Full-page cache (pre-compressed Brotli/Gzip)** | **Up to 102,891 req/s** |
| **Cold start** | **~30 ms** |
| **Idle / baseline memory (RSS)** | **~48 MiB** |

Enable production caching and compression in `wprs.toml` (`[cache] shared = true`, `page_cache = true`, `[server] compression = true`).

---

## Repository Architecture

```text
crates/        # 25 core Rust workspace crates + main `wprs` server & CLI binary
assets/        # Pure static WordPress 7.1.4 runtime assets (JS, CSS, images, fonts, block.json)
extensions/    # Compiled Rust plugins (hello-dolly, wprs-cf) & classic themes (twentytwentyone)
deploy/        # Zero-Docker packager, VPS installer/deployer, systemd, Caddy, Nginx, Docker Compose
docs/          # Deployment guide, performance logs, parity ledger, status, ADRs
harness/       # Native PHP 8.3 + MySQL 8.0 differential parity test harness
```

No PHP is read, interpreted, or executed by `wprs`.

---

## Local Quickstart (3 Commands)

Requires Rust (stable) and a running MySQL 8.0+ / MariaDB 10.6+ database.

```bash
# 1. Build the production wprs binary
cargo build --release --no-default-features --locked -p wprs --bin wprs

# 2. Copy the production config template, set your DB credentials & 8 salts, and install the site
cp deploy/wprs.toml.prod.example wprs.toml
./target/release/wprs install --config wprs.toml --url http://127.0.0.1:8080 \
  --title "My Site" --admin-user admin --admin-email you@example.test

# 3. Start the server (assets served from ./assets)
./target/release/wprs serve --config wprs.toml --root ./assets --listen 127.0.0.1:8080
```

Visit `http://127.0.0.1:8080/` and `http://127.0.0.1:8080/wp-admin/`. Health check: `http://127.0.0.1:8080/__wprs/health`.

> **Web Setup Mode:** Starting `wprs serve` without an existing `wprs.toml` serves `wp-admin/setup-config.php`; starting against an empty database serves `wp-admin/install.php`. Both switch live without a restart.

---

## Zero-Docker VPS Deploy (3 Commands)

Deploy to any Linux VPS (Ubuntu, Debian, Rocky, Alpine) or macOS machine in minutes—**no Docker required**.

```bash
# 1. Build a self-contained slim release tarball + SHA-256 checksum
./deploy/dist.sh --slim

# 2. Provision a fresh VPS (installs binary, assets, wprs.toml with 8 CSPRNG salts, systemd & Caddy HTTPS)
sudo ./deploy/install.sh --tarball ./dist/wprs-0.1.0-linux-x86_64.tar.gz \
  --domain example.com --db-pass 'STRONG_DB_PASSWORD' --enable-caddy

# 3. Push future zero-downtime updates directly from your laptop over SSH
./deploy/deploy-vps.sh user@my-server.com --domain example.com
```

Or install everything on a **brand-new blank Linux VPS** in one command (auto-installs MariaDB, creates the database & credentials, installs `wprs` + assets, sets up `systemd`, and enables Caddy auto-HTTPS):

```bash
curl -fsSL https://raw.githubusercontent.com/cullenwebber/wordpress-rust/main/deploy/install.sh \
  | sudo bash -s -- --domain example.com --install-mariadb --enable-caddy
```

Already have a MySQL/MariaDB database? Omit `--install-mariadb` and pass `--db-host`, `--db-name`, `--db-user`, and `--db-pass` instead.

Prefer containers? [deploy/docker-compose.yml](deploy/docker-compose.yml) runs `wprs` + MySQL 8.0 out of the box.

See **[docs/DEPLOY.md](docs/DEPLOY.md)** for the full deployment guide: Caddy auto-HTTPS, Nginx, Docker Compose, Cloudflare CDN / Containers, Multisite, enabling **Hello Dolly** & **WPRS-CF**, backups, upgrades, and `systemd` hardening.

---

## Configuration & Extensions

Runtime configuration lives in TOML (no `wp-config.php`):
- Production template: [deploy/wprs.toml.prod.example](deploy/wprs.toml.prod.example)
- Reference defaults: [wprs.toml.example](wprs.toml.example)

Key capabilities configured in `wprs.toml`:
- **`[cache]`** — `shared = true` (process-wide object cache) and `page_cache = true` (full-page cache with automatic write-through invalidation).
- **`[server]`** — `compression = true` (pre-compressed Brotli & Gzip), `max_body_bytes`, `request_timeout_secs`.
- **`[mail]`** — `transport = "log"` (mode 0600 JSON log, default for dev), `"smtp"` (STARTTLS/SMTPS via `lettre`), or `"sendmail"`.
- **`[themes]`** — Bundled block themes are always available; list compiled classic themes under `installed = ["twentytwentyone"]`.
- **Plugins** — Activate bundled Rust plugins (**Hello Dolly**, **WPRS-CF**) from `wp-admin` or with `wprs wp plugin activate hello` / `wprs wp plugin activate wprs-cf`. Scaffold your own with `wprs new plugin <slug>`.

---

## Development & Differential Parity Harness

Development tests `wprs` differentially against native PHP 8.3 + OPcache and MySQL 8.0. See [harness/README.md](harness/README.md), [AGENTS.md](AGENTS.md), and [docs/WORKFLOW.md](docs/WORKFLOW.md).

```bash
./harness/run prepare
cargo run -- db-check --config harness/.local/wprs.toml
cargo run -- serve --config harness/.local/wprs.toml --root ./assets
./harness/run suite http:home
./harness/run case http:home
cargo test --workspace --locked
```

Current test evidence and implementation status are tracked in [docs/PARITY.md](docs/PARITY.md), [docs/STATUS.md](docs/STATUS.md), and [TASKS.md](TASKS.md).

---

## License

GPLv2-or-later. See [LICENSE](LICENSE).
