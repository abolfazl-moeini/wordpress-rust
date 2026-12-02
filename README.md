<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/perf/charts/hero-banner-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="docs/perf/charts/hero-banner-light.svg" />
    <img alt="WordPress Rust (wprs)" src="docs/perf/charts/hero-banner-dark.svg" width="880" />
  </picture>
</p>

<p align="center">
  <img alt="WordPress 7.1.4" src="https://img.shields.io/badge/WordPress-7.1.4-21759b?style=flat-square&logo=wordpress&logoColor=white" />
  <img alt="Rust" src="https://img.shields.io/badge/Rust-Stable-orange?style=flat-square&logo=rust&logoColor=white" />
  <img alt="Zero PHP" src="https://img.shields.io/badge/PHP_Runtime-None-2ea44f?style=flat-square" />
  <img alt="License: GPL-2.0-or-later" src="https://img.shields.io/badge/License-GPL--2.0--or--later-blue?style=flat-square" />
</p>

<p align="center">
  <a href="#benchmarks">Benchmarks</a> •
  <a href="#install">Install</a> •
  <a href="#configuration">Configuration</a> •
  <a href="#whats-included">What's Included</a> •
  <a href="docs/DEPLOY.md">Deploy Guide</a> •
  <a href="SPEC.md">Spec</a>
</p>

---

**WordPress Rust (`wprs`)** is a native Rust reimplementation of **WordPress 7.1.4** core. It runs as a single binary directly against standard WordPress MySQL/MariaDB databases and static assets — with **no PHP runtime**, **no PHP-FPM**, and **no Nginx/Apache required**.

---

## Benchmarks

Tested on an **Apple M1 Pro (10 cores, 16 GiB RAM)** against an identical **10,000-post / 50,000-comment / 2,000-term / 1,000-user** MySQL 8.0 database (Twenty Twenty-Five, pretty permalinks, 10 workers each): **WordPress 7.1.4 on PHP 8.3 (OPcache + 64M Tracing JIT)** vs **`wprs --release`**.

### Dynamic Rendering (No Full-Page Cache)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/perf/charts/throughput-dynamic-vs-php-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/perf/charts/throughput-dynamic-vs-php-light.svg" />
  <img alt="Dynamic Rendering Throughput: Rust vs PHP 8.3" src="docs/perf/charts/throughput-dynamic-vs-php-dark.svg" />
</picture>

### Production Full Stack (Coherent PageCache + Brotli + Live Writes)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/perf/charts/throughput-fullstack-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/perf/charts/throughput-fullstack-light.svg" />
  <img alt="Production Full Stack Throughput" src="docs/perf/charts/throughput-fullstack-dark.svg" />
</picture>

<details>
<summary><strong>More benchmarks: Concurrency scaling (c=1 → 128), p99 latency, WP-CLI, memory &amp; full 12-route table</strong></summary>

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/perf/charts/scaling-and-latency-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/perf/charts/scaling-and-latency-light.svg" />
  <img alt="Concurrency Scaling and p99 Tail Latency at c=128" src="docs/perf/charts/scaling-and-latency-dark.svg" />
</picture>

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/perf/charts/cli-and-memory-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/perf/charts/cli-and-memory-light.svg" />
  <img alt="WP-CLI Speed and Peak Memory Footprint" src="docs/perf/charts/cli-and-memory-dark.svg" />
</picture>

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

*Mixed read + live write test (`c=32` readers + `POST /wp-json/wp/v2/posts/1` every 80 ms): **61,888 req/s**, `0.25 ms` p50, `6.04 ms` p99, **5,446** coalesced misses, **0 errors**, **0 stale reads**.*

</details>

---

## Install

### Linux VPS (One Command, Zero Docker)

Installs MariaDB, creates the database, downloads `wprs` + static assets, generates `/srv/wprs/wprs.toml`, enables `systemd`, and sets up automatic HTTPS with Caddy:

```bash
curl -fsSL https://raw.githubusercontent.com/cullenwebber/wordpress-rust/main/deploy/install.sh \
  | sudo bash -s -- --domain example.com --email you@example.com --install-mariadb --enable-caddy
```

<details>
<summary>Already have MySQL/MariaDB, or want SSH push deploys?</summary>

```bash
# Bring your own database
curl -fsSL https://raw.githubusercontent.com/cullenwebber/wordpress-rust/main/deploy/install.sh \
  | sudo bash -s -- --domain example.com --email you@example.com \
      --db-host 127.0.0.1 --db-name wprs --db-user wprs --db-pass 'STRONG_PASSWORD' --enable-caddy

# Package & push zero-downtime updates over SSH
./deploy/dist.sh --slim
./deploy/deploy-vps.sh user@my-server.com --domain example.com
```

</details>

### Build & Run Locally (macOS / Linux)

Requires **Rust (stable)** and **MySQL 8.0+** or **MariaDB 10.6+**.

```bash
git clone https://github.com/cullenwebber/wordpress-rust.git && cd wordpress-rust
cargo build --release --no-default-features --locked -p wprs --bin wprs

cp deploy/wprs.toml.prod.example wprs.toml   # set [database] credentials & salts
./target/release/wprs install --config wprs.toml --url http://127.0.0.1:8080 \
  --title "My Site" --admin-user admin --admin-email you@example.test
./target/release/wprs serve --config wprs.toml --root ./assets --listen 127.0.0.1:8080
```

Visit `http://127.0.0.1:8080/` · `http://127.0.0.1:8080/wp-admin/` · `http://127.0.0.1:8080/__wprs/health`

### Docker Compose

```bash
cd deploy && docker compose up -d
```

See **[docs/DEPLOY.md](docs/DEPLOY.md)** for Caddy, Nginx, Cloudflare, Multisite, backups, and `systemd` hardening.

---

## Configuration

`wprs` replaces `wp-config.php` with a single [wprs.toml](deploy/wprs.toml.prod.example):

```toml
[cache]
shared = true                # 64-shard object & SQL query cache (0-SQL warm reads)
page_cache = true            # Coherent full-page cache + single-flight anti-stampede

[server]
compression = true           # Pre-compressed Brotli & Gzip
bundle_admin_scripts = true  # Bundles wp-admin/Gutenberg JS into immutable Brotli files
```

---

## What's Included

| Area | Coverage |
| --- | --- |
| **Core & Admin** | Full WordPress 7.1.4 schema (`db_version 61833`), `wp-admin`, Gutenberg Block Editor, Site Editor, Media Library, Cron, WXR Import/Export, `wp_mail` (SMTP/Sendmail/Log) |
| **Themes** | Bundled **Twenty Twenty-Five**, **Twenty Twenty-Four**, **Twenty Twenty-Three**, plus compiled classic **Twenty Twenty-One** |
| **APIs & CLI** | **257/257** REST API routes, Application Passwords, **77/77** XML-RPC methods, Multisite Network Admin, built-in **WP-CLI 2.11.0** (`wprs wp ...`) |
| **Rust Plugins** | Compile-time `wprs-sdk` shipping with **Hello Dolly** and **WPRS-CF** (SCF/ACF-compatible Custom Fields with visual builder, Block Bindings, REST API & JSON sync) |

<details>
<summary><strong>Repository structure &amp; parity harness</strong></summary>

```text
crates/        # 25 core Rust workspace crates + `wprs` server & CLI binary
assets/        # Static WordPress 7.1.4 runtime assets (JS, CSS, images, fonts)
extensions/    # Compiled Rust plugins (hello-dolly, wprs-cf) & classic themes
deploy/        # Zero-Docker packager, VPS installer, systemd, Caddy, Nginx, Docker
docs/          # Deploy guide, benchmark charts, performance log, parity ledger, ADRs
harness/       # Differential parity harness against native PHP 8.3 + MySQL 8.0
```

See [harness/README.md](harness/README.md), [docs/STATUS.md](docs/STATUS.md), and [docs/PERFORMANCE.md](docs/PERFORMANCE.md).

</details>

---

## License

GPLv2-or-later — see [LICENSE](LICENSE).
