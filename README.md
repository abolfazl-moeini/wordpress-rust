# WordPress Rust (`wprs`)

A ground-up native Rust reimplementation of **WordPress 7.1.4** core under GPLv2-or-later — **zero PHP runtime**, single self-contained binary, drop-in WordPress MySQL/MariaDB database and static asset compatibility. The technical contract is [SPEC.md](SPEC.md).

- **3.6× – 15× faster raw uncached** than PHP 8.3 (OPcache + 64M tracing JIT) hitting MySQL on every request
- **8× – 66× faster dynamic rendering** with built-in 64-shard `SharedObjectCache` (0-SQL warm reads, 53× faster Gutenberg editor)
- **Up to 178,000 req/s** (**538× – 837× PHP**) with coherent full-page cache, pre-compressed Brotli/Gzip, single-flight anti-stampede, and zero-stat static assets
- **9.7× less memory** (**70.6 MiB** peak RSS vs **686 MiB** PHP) and **46 ms** cold start

---

## Performance Benchmarks (Rust vs WordPress 7.1.4 PHP 8.3)

Measured on an **Apple M1 Pro (10 cores, 16 GiB RAM)** against an identical **10,000-post / 50,000-comment / 2,000-term / 1,000-user** MySQL 8.0 database (`scale` fixture, Twenty Twenty-Five, `/%postname%/` pretty permalinks). Both stacks ran **10 workers**: PHP 8.3.20 with OPcache + 64M tracing JIT + PCRE JIT (`validate_timestamps=0`) vs `wprs --release` (`opt-level=3`, fat LTO, `mimalloc`), driven by a compiled Rust HTTP/1.1 keep-alive load generator with **0 errors** across 22.8M+ requests.

### 1. Dynamic Rendering Throughput (No Full-Page Cache)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/perf/charts/throughput-dynamic-vs-php-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/perf/charts/throughput-dynamic-vs-php-light.svg" />
  <img alt="Dynamic Rendering Throughput: Rust vs PHP 8.3" src="docs/perf/charts/throughput-dynamic-vs-php-dark.svg" />
</picture>

### 2. Production Full Stack (`PageCache` + Brotli + Zero-Stat Assets + Live Writes)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/perf/charts/throughput-fullstack-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/perf/charts/throughput-fullstack-light.svg" />
  <img alt="Production Full Stack Throughput: Coherent PageCache + Brotli" src="docs/perf/charts/throughput-fullstack-dark.svg" />
</picture>

> **Live write coherence under load:** With **32 concurrent readers** hitting mixed front-end, archive, RSS, and REST routes while a background writer fires live `POST /wp-json/wp/v2/posts/1` updates every 80 ms, `wprs` sustained **61,888 req/s** (`0.25 ms` p50, `6.04 ms` p99, **0 errors**), coalesced **5,446** concurrent cache misses via single-flight, and served fresh post updates with **0 stale reads**.

### 3. Concurrency Scaling (`c=1 → c=128`) & `p99` Tail Latency

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/perf/charts/scaling-and-latency-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/perf/charts/scaling-and-latency-light.svg" />
  <img alt="Concurrency Scaling and p99 Tail Latency at c=128" src="docs/perf/charts/scaling-and-latency-dark.svg" />
</picture>

### 4. WP-CLI Speed, Memory Footprint & Cold Start

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/perf/charts/cli-and-memory-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/perf/charts/cli-and-memory-light.svg" />
  <img alt="WP-CLI Speed and Peak Memory Footprint" src="docs/perf/charts/cli-and-memory-dark.svg" />
</picture>

<details>
<summary><strong>Full 12-Route Numbers (c=1 latency, c=10 throughput, SQL query counts)</strong></summary>

| Route | SQL (Raw → Shared) | PHP 8.3 JIT `c=10` (p50 `c=1`) | Rust Raw `c=10` (p50 `c=1`) | Rust Shared `c=10` (p50 `c=1`) | Rust Prod Brotli `c=10` | Peak Speedup |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| **Front Page (`/`)** | 15 → 0 | 190.5/s (60.9 ms) | **755.6/s** (9.9 ms) | **1,558/s** (3.7 ms) | **143,246/s** | **752×** |
| **Single Post** | 30 → 0 | 182.8/s (67.3 ms) | **657.9/s** (12.7 ms) | **1,539/s** (3.6 ms) | **151,010/s** | **826×** |
| **Category Archive** | 21 → 0 | 196.8/s (52.2 ms) | **843.0/s** (8.8 ms) | **1,430/s** (4.0 ms) | **164,742/s** | **837×** |
| **Search (`/?s=alpha`)** | 21 → 0 | 98.5/s (71.8 ms) | **168.6/s** (42.8 ms) | **1,422/s** (4.3 ms) | — | **14.4×** |
| **RSS 2.0 Feed (`/feed/`)** | 12 → 0 | 320.7/s (26.4 ms) | **467.8/s** (18.0 ms) | **2,741/s** (2.8 ms) | **177,882/s** | **555×** |
| **404 Page** | 12 → 0 | 242.3/s (40.1 ms) | **1,216/s** (8.0 ms) | **2,058/s** (2.6 ms) | — | **8.5×** |
| **REST `/wp/v2/posts`** | 17 → 0 | 322.2/s (34.1 ms) | **1,209/s** (7.0 ms) | **5,040/s** (1.4 ms) | **173,269/s** | **538×** |
| **Login (`/wp-login.php`)** | 4 → 0 | 694.8/s (9.0 ms) | **10,450/s** (0.45 ms) | **35,731/s** (0.13 ms) | — | **51.4×** |
| **Admin Posts (`edit.php`)** | 56 → 0 | 40.2/s (188.5 ms) | **52.9/s** (75.3 ms) | **574.0/s** (11.1 ms) | — | **14.3×** |
| **Block Editor (`post.php`)** | 86 → 0 | 44.6/s (109.2 ms) | **302.6/s** (44.8 ms) | **2,375/s** (2.9 ms) | — | **53.3×** |
| **Admin AJAX (`logged-in`)** | 10 → 0 | 893.9/s (7.3 ms) | **7,480/s** (0.59 ms) | **59,295/s** (0.08 ms) | — | **66.3×** |
| **Static JS (`jquery.min.js`)** | 0 → 0 | 34.4/s (0.53 ms) | **92,940/s** (0.03 ms) | **159,016/s** (br) | **129,952/s** | **4,622×** |

</details>

Benchmark your own hardware anytime with the built-in `wprs bench` subcommand. Historical optimization logs live in [docs/PERFORMANCE.md](docs/PERFORMANCE.md) and [docs/perf/2026-11-29.md](docs/perf/2026-11-29.md).

---

## How to Install

### Option 1: One-Command Linux VPS Install (Zero Docker)

On a **brand-new Ubuntu, Debian, Rocky/AlmaLinux, or Alpine VPS**, one command installs MariaDB, creates the database & credentials, downloads and SHA-256 verifies `wprs` + static assets, generates `/srv/wprs/wprs.toml` with 8 CSPRNG salts, enables `systemd`, and sets up automatic Let's Encrypt HTTPS with Caddy:

```bash
curl -fsSL https://raw.githubusercontent.com/cullenwebber/wordpress-rust/main/deploy/install.sh \
  | sudo bash -s -- \
      --domain example.com \
      --email you@example.com \
      --install-mariadb \
      --enable-caddy
```

Already have MySQL 8.0+ or MariaDB 10.6+? Omit `--install-mariadb` and pass your database credentials instead:

```bash
curl -fsSL https://raw.githubusercontent.com/cullenwebber/wordpress-rust/main/deploy/install.sh \
  | sudo bash -s -- \
      --domain example.com \
      --email you@example.com \
      --db-host 127.0.0.1 \
      --db-name wprs \
      --db-user wprs \
      --db-pass 'CHANGE_ME_STRONG_PASSWORD' \
      --enable-caddy
```

Preview every action safely before running with `--dry-run`. For future zero-downtime SSH deploys from your laptop:

```bash
./deploy/dist.sh --slim
./deploy/deploy-vps.sh user@my-server.com --domain example.com
```

### Option 2: Build & Run Locally from Source (macOS / Linux)

Requires **Rust (stable)** and a running **MySQL 8.0+** or **MariaDB 10.6+** server.

```bash
# 1. Clone and build the optimized production binary
git clone https://github.com/cullenwebber/wordpress-rust.git
cd wordpress-rust
cargo build --release --no-default-features --locked -p wprs --bin wprs

# 2. Create your MySQL/MariaDB database
mysql -u root -e "CREATE DATABASE wprs CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_520_ci;"

# 3. Copy the production config template, edit [database] credentials & 8 salts
cp deploy/wprs.toml.prod.example wprs.toml

# 4. Initialize the WordPress 7.1.4 schema and admin user
./target/release/wprs install \
  --config wprs.toml \
  --url http://127.0.0.1:8080 \
  --title "My WordPress Rust Site" \
  --admin-user admin \
  --admin-email you@example.test

# 5. Start the server (serves static assets from ./assets)
./target/release/wprs serve \
  --config wprs.toml \
  --root ./assets \
  --listen 127.0.0.1:8080
```

Open **`http://127.0.0.1:8080/`**, **`http://127.0.0.1:8080/wp-admin/`**, or health/cache metrics at **`http://127.0.0.1:8080/__wprs/health`**.

> **Interactive Web Installer:** Starting `wprs serve` without an existing `wprs.toml` serves `/wp-admin/setup-config.php`; starting against an empty database serves `/wp-admin/install.php`. Both transition live without restarting.

### Option 3: Docker Compose

```bash
cd deploy
docker compose up -d
```

See **[docs/DEPLOY.md](docs/DEPLOY.md)** for Caddy, Nginx, Cloudflare CDN / Containers, Multisite, backups, upgrades, and `systemd` hardening.

---

## Production Performance Configuration (`wprs.toml`)

`wprs` replaces `wp-config.php` with a single TOML file ([deploy/wprs.toml.prod.example](deploy/wprs.toml.prod.example)). Enable all built-in accelerators in production:

```toml
[cache]
shared = true                  # 64-shard process-wide object & SQL query cache (0-SQL warm reads)
max_entries = 50000
ttl_secs = 300
page_cache = true              # Coherent anonymous full-page cache + single-flight anti-stampede
page_cache_max_entries = 4096
page_cache_ttl_secs = 300

[server]
compression = true             # Pre-compressed Brotli & Gzip (RFC 9110 Accept-Encoding negotiation)
bundle_admin_scripts = true    # Combines wp-admin/Gutenberg <script> tags into immutable Brotli bundles
```

---

## Included Features & Native Extensions

- **WordPress 7.1.4 Core Parity** — Full MySQL/MariaDB schema (`db_version 61833`), `WP_Query`, pretty permalinks, feeds, XML sitemaps, comments, revisions, cron, WXR import/export, and native `wp_mail` (Log, SMTP/STARTTLS/SMTPS, Sendmail).
- **Block & Classic Themes** — Full Gutenberg block parser/renderer, Site Editor, `WP_Theme_JSON` global styles, bundled **Twenty Twenty-Five / Twenty-Four / Twenty-Three**, and compiled classic **Twenty Twenty-One**.
- **Complete API Surface** — REST API (257/257 core routes + Application Passwords), Multisite Network Admin, XML-RPC (77/77 methods), and built-in **WP-CLI 2.11.0** (`wprs wp ...`).
- **Native Rust Plugins (`wprs-sdk`)** — Ships with **Hello Dolly** (`extensions/plugins/hello-dolly`) and **WPRS-CF** (`extensions/plugins/wprs-cf`, SCF/ACF-compatible Custom Fields with visual Field Group Builder, Block Bindings, Shortcodes, REST API, and JSON sync). Activate from `wp-admin` or via `wprs wp plugin activate wprs-cf`. Scaffold your own with `wprs new plugin <slug>`.

---

## Repository Layout & Parity Testing

```text
crates/        # 25 core Rust workspace crates + main `wprs` server & CLI binary
assets/        # Pure static WordPress 7.1.4 runtime assets (JS, CSS, images, fonts, block.json)
extensions/    # Compiled Rust plugins (hello-dolly, wprs-cf) & classic themes (twentytwentyone)
deploy/        # Zero-Docker packager, VPS installer/deployer, systemd, Caddy, Nginx, Docker Compose
docs/          # Deployment guide, performance benchmarks & SVG charts, parity ledger, ADRs
harness/       # Native PHP 8.3 + MySQL 8.0 differential parity test harness
```

No PHP is read, interpreted, or executed by `wprs`. Development tests `wprs` differentially against native WordPress 7.1.4 PHP + MySQL — see [harness/README.md](harness/README.md), [AGENTS.md](AGENTS.md), and [docs/STATUS.md](docs/STATUS.md).

## License

GPLv2-or-later. See [LICENSE](LICENSE).
