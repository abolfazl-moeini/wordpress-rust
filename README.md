<p align="center"><img src="docs/logo.png" width="440" alt="WordPress Rust Logo"></p>

## About WordPress Rust

WordPress Rust (`wprs`) is a native Rust reimplementation of WordPress 7.1.4 core. It compiles the web server, block and classic themes, plugins, REST API, and WP-CLI into a single binary that runs directly against standard WordPress MySQL 8.0 or MariaDB 10.6+ databases and static assets—with no PHP runtime, PHP-FPM, or reverse proxy required.

`wprs` includes the full single-site and multisite WordPress stack out of the box:

- Core WordPress 7.1.4 schema (`db_version 61833`), `WP_Query`, pretty permalinks, feeds, XML sitemaps, comments, revisions, cron, WXR import/export, and native `wp_mail` (SMTP, Sendmail, or log).
- Full `wp-admin`, the Gutenberg Block Editor, Site Editor, Media Library, and bundled themes (Twenty Twenty-Five, Twenty Twenty-Four, Twenty Twenty-Three, and compiled classic Twenty Twenty-One).
- All 257 core REST API routes with Application Passwords, 77 XML-RPC methods, Multisite Network Admin, and a built-in WP-CLI 2.11.0 (`wprs wp`).
- A built-in 64-shard object and SQL query cache, a write-coherent anonymous full-page cache with single-flight anti-stampede, pre-compressed Brotli and Gzip, and `wp-admin` script bundling.
- A compile-time Rust extension SDK (`wprs-sdk`) shipping with Hello Dolly and WPRS-CF (an SCF/ACF-compatible Custom Fields plugin with a visual builder, Block Bindings, REST API, and JSON sync).

## Benchmarks

Measured on an Apple M1 Pro (10 cores, 16 GiB RAM) against an identical 10,000-post, 50,000-comment, 2,000-term, 1,000-user MySQL 8.0 database using Twenty Twenty-Five and `/%postname%/` permalinks. Both stacks ran 10 workers; PHP 8.3.20 ran with OPcache, 64M tracing JIT, and PCRE JIT (`validate_timestamps=0`).

`wprs` is benchmarked in three modes that correspond to standard WordPress setups (all built into the single binary):

- **No cache (`raw`)** — every request queries MySQL and renders fresh HTML/JSON from scratch, like stock WordPress with no caching plugin.
- **Object cache (`shared`)** — keeps WordPress options, posts, users, and queries in `wprs`'s built-in in-memory cache (`[cache] shared = true`), equivalent to adding Redis or Memcached while still rendering every page dynamically.
- **Full page cache (`prod`)** — serves pre-rendered, Brotli-compressed HTML/JSON from memory (`[cache] page_cache = true`), equivalent to WP Rocket, Varnish, or Nginx FastCGI cache, with automatic invalidation whenever content changes.

![Dynamic rendering throughput: wprs vs PHP 8.3](docs/perf/charts/throughput-dynamic-vs-php.png)

![Full-stack throughput with coherent page cache and Brotli](docs/perf/charts/throughput-fullstack.png)

![Concurrency scaling and p99 tail latency at c=128](docs/perf/charts/scaling-and-latency.png)

### v0.1.1 Optimization Pass

In `v0.1.1` (request-boot elimination, `foldhash` hooks & object cache, SQL batching for REST revisions & WPRS-CF, and admin user/post/comment cache priming), measured against MySQL 9.3 (201 posts, 401 comments, `wprs-cf` active, 8 workers, `c=16`):

![v0.1.1 optimization pass: throughput gains and SQL query reduction](docs/perf/charts/v011-optimizations.png)

<details>
<summary>Full 12-route numbers (latency, throughput, SQL counts, memory, and WP-CLI)</summary>

| Route | SQL (raw → shared) | PHP 8.3 `c=10` (`c=1` p50) | `wprs` raw `c=10` (`c=1` p50) | `wprs` shared `c=10` (`c=1` p50) | `wprs` prod `br` |
| --- | ---: | ---: | ---: | ---: | ---: |
| Front page (`/`) | 15 → 0 | 190.5/s (60.9 ms) | 755.6/s (9.9 ms) | 1,558/s (3.7 ms) | 143,246/s |
| Single post | 30 → 0 | 182.8/s (67.3 ms) | 657.9/s (12.7 ms) | 1,539/s (3.6 ms) | 151,010/s |
| Category archive | 21 → 0 | 196.8/s (52.2 ms) | 843.0/s (8.8 ms) | 1,430/s (4.0 ms) | 164,742/s |
| Search (`/?s=alpha`) | 21 → 0 | 98.5/s (71.8 ms) | 168.6/s (42.8 ms) | 1,422/s (4.3 ms) | — |
| RSS 2.0 feed | 12 → 0 | 320.7/s (26.4 ms) | 467.8/s (18.0 ms) | 2,741/s (2.8 ms) | 177,882/s |
| 404 page | 12 → 0 | 242.3/s (40.1 ms) | 1,216/s (8.0 ms) | 2,058/s (2.6 ms) | — |
| REST `/wp/v2/posts` | 17 → 0 | 322.2/s (34.1 ms) | 1,209/s (7.0 ms) | 5,040/s (1.4 ms) | 173,269/s |
| Login | 4 → 0 | 694.8/s (9.0 ms) | 10,450/s (0.45 ms) | 35,731/s (0.13 ms) | — |
| Admin posts (`edit.php`) | 56 → 0 | 40.2/s (188.5 ms) | 52.9/s (75.3 ms) | 574.0/s (11.1 ms) | — |
| Block editor (`post.php`) | 86 → 0 | 44.6/s (109.2 ms) | 302.6/s (44.8 ms) | 2,375/s (2.9 ms) | — |
| Admin AJAX | 10 → 0 | 893.9/s (7.3 ms) | 7,480/s (0.59 ms) | 59,295/s (0.08 ms) | — |
| Static JS (`jquery.min.js`) | 0 → 0 | 34.4/s (0.53 ms) | 92,940/s (0.03 ms) | 159,016/s (br) | 129,952/s |

- **Memory and cold start:** 70.6 MiB peak RSS in production mode vs 686.1 MiB for 10 PHP workers (9.7× less memory), 46.0 ms cold start to first HTTP 200.
- **WP-CLI (`c=1` median):** `option get` 8.4 ms vs 205.0 ms (24.2×); `post list` 16.4 ms vs 220.1 ms (14.3×).
- **Mixed read + live writes (`c=32` readers + REST post updates every 80 ms):** 61,888 req/s, 0.25 ms p50, 6.04 ms p99, 5,446 misses coalesced, 0 errors, 0 stale reads.

</details>

## Getting started

### Linux VPS (no Docker)

On a fresh Ubuntu, Debian, Rocky/AlmaLinux, or Alpine server, run the installer to provision MariaDB, download `wprs` and static assets, write `/srv/wprs/wprs.toml`, enable `systemd`, and configure automatic HTTPS with Caddy:

```bash
curl -fsSL https://raw.githubusercontent.com/cullenwebber/wordpress-rust/main/deploy/install.sh \
  | sudo bash -s -- --domain example.com --email you@example.com --install-mariadb --enable-caddy
```

If you already have a MySQL or MariaDB server, omit `--install-mariadb` and pass `--db-host`, `--db-name`, `--db-user`, and `--db-pass` instead.

### Local from source

Requires stable Rust and a running MySQL 8.0+ or MariaDB 10.6+ database:

```bash
git clone https://github.com/cullenwebber/wordpress-rust.git
cd wordpress-rust
cargo build --release --no-default-features --locked -p wprs --bin wprs

cp deploy/wprs.toml.prod.example wprs.toml
./target/release/wprs install --config wprs.toml --url http://127.0.0.1:8080 \
  --title "My Site" --admin-user admin --admin-email you@example.test
./target/release/wprs serve --config wprs.toml --listen 127.0.0.1:8080
```

Visit `http://127.0.0.1:8080/` for the site, `http://127.0.0.1:8080/wp-admin/` for the dashboard, or `http://127.0.0.1:8080/__wprs/health` for health and cache metrics. To run with Docker instead, run `docker compose up -d` inside `deploy/`.

## Configuration

Runtime configuration lives in [wprs.toml](deploy/wprs.toml.prod.example) instead of `wp-config.php`. For production deployments, enable caching, compression, and admin script bundling:

```toml
[cache]
shared = true
page_cache = true

[server]
compression = true
bundle_admin_scripts = true
```

## Documentation

- [Themes & plugins guide](docs/EXTENSIONS.md) — unified `wp-content/` layout for block themes, classic Rust themes, and plugins.
- [Deployment guide](docs/DEPLOY.md) — VPS installs, SSH push deploys, Caddy, Nginx, Cloudflare, Multisite, backups, and `systemd` hardening.

## License

WordPress Rust is open-source software licensed under [GPLv2-or-later](LICENSE).
