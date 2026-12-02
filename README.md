<p align="center"><img src="docs/logo.png" width="440" alt="WordPress Rust Logo"></p>

## About

WordPress Rust (`wprs`) is a native Rust rewrite of WordPress 7.1.4. It compiles the web server, themes, plugins, REST API, and WP-CLI into one binary that runs against a standard WordPress MySQL 8.0 or MariaDB 10.6+ database. No PHP or PHP-FPM needed.

What's included:

- Core WordPress 7.1.4 (`db_version 61833`), pretty permalinks, feeds, XML sitemaps, comments, revisions, cron, WXR import/export, multisite, and `wp_mail`.
- Full `wp-admin`, Gutenberg Block Editor, Site Editor, Media Library, and bundled themes (Twenty Twenty-Five, Twenty Twenty-Four, Twenty Twenty-Three, and classic Twenty Twenty-One).
- All 257 core REST API routes, Application Passwords, 77 XML-RPC methods, and built-in WP-CLI (`wprs wp`).
- Built-in in-memory object cache, full-page cache with automatic invalidation on edits, Brotli/Gzip compression, and admin script bundling.
- A Rust SDK (`wprs-sdk`) with Hello Dolly and WPRS-CF (an SCF/ACF-compatible custom fields plugin) built in.

## Benchmarks

Tested on an Apple M1 Pro (10 cores, 16 GiB RAM) against a 10,000-post, 50,000-comment MySQL 8.0 database using Twenty Twenty-Five and `/%postname%/` permalinks. Both ran 10 workers; PHP 8.3.20 used OPcache and tracing JIT.

The charts compare three built-in `wprs` modes:

- **No cache**: hits MySQL and renders fresh HTML/JSON on every request (like stock WordPress with no caching plugins).
- **Object cache**: caches options, posts, users, and queries in RAM while still rendering pages dynamically (like adding Redis or Memcached).
- **Page cache**: serves pre-rendered, Brotli-compressed pages from RAM and clears them automatically when you publish or edit (like WP Rocket or Varnish).

![Dynamic rendering throughput: wprs vs PHP 8.3](docs/perf/charts/throughput-dynamic-vs-php.png)

![Full-page cache throughput: built-in HTML cache and Brotli](docs/perf/charts/throughput-fullstack.png)

![Concurrency scaling and p99 tail latency at c=128](docs/perf/charts/scaling-and-latency.png)

### v0.1.1 updates

The latest release cuts request-boot overhead, switches hooks and object caching to `foldhash`, and batches REST and admin SQL queries (tested on MySQL 9.3, 201 posts, 401 comments, `wprs-cf` active, 8 workers):

![v0.1.1 optimization pass: throughput gains and SQL query reduction](docs/perf/charts/v011-optimizations.png)

<details>
<summary>Full 12-route benchmark numbers</summary>

| Route | SQL (no cache → object cache) | PHP 8.3 `c=10` (`c=1` p50) | `wprs` no cache `c=10` (`c=1` p50) | `wprs` object cache `c=10` (`c=1` p50) | `wprs` page cache |
| --- | ---: | ---: | ---: | ---: | ---: |
| Front page (`/`) | 15 → 0 | 190.5/s (60.9 ms) | 755.6/s (9.9 ms) | 1,558/s (3.7 ms) | 143,246/s |
| Single post | 30 → 0 | 182.8/s (67.3 ms) | 657.9/s (12.7 ms) | 1,539/s (3.6 ms) | 151,010/s |
| Category archive | 21 → 0 | 196.8/s (52.2 ms) | 843.0/s (8.8 ms) | 1,430/s (4.0 ms) | 164,742/s |
| Search (`/?s=alpha`) | 21 → 0 | 98.5/s (71.8 ms) | 168.6/s (42.8 ms) | 1,422/s (4.3 ms) | n/a |
| RSS 2.0 feed | 12 → 0 | 320.7/s (26.4 ms) | 467.8/s (18.0 ms) | 2,741/s (2.8 ms) | 177,882/s |
| 404 page | 12 → 0 | 242.3/s (40.1 ms) | 1,216/s (8.0 ms) | 2,058/s (2.6 ms) | n/a |
| REST `/wp/v2/posts` | 17 → 0 | 322.2/s (34.1 ms) | 1,209/s (7.0 ms) | 5,040/s (1.4 ms) | 173,269/s |
| Login | 4 → 0 | 694.8/s (9.0 ms) | 10,450/s (0.45 ms) | 35,731/s (0.13 ms) | n/a |
| Admin posts (`edit.php`) | 56 → 0 | 40.2/s (188.5 ms) | 52.9/s (75.3 ms) | 574.0/s (11.1 ms) | n/a |
| Block editor (`post.php`) | 86 → 0 | 44.6/s (109.2 ms) | 302.6/s (44.8 ms) | 2,375/s (2.9 ms) | n/a |
| Admin AJAX | 10 → 0 | 893.9/s (7.3 ms) | 7,480/s (0.59 ms) | 59,295/s (0.08 ms) | n/a |
| Static JS (`jquery.min.js`) | 0 → 0 | 34.4/s (0.53 ms) | 92,940/s (0.03 ms) | 159,016/s | 129,952/s |

- **Memory and startup**: 70.6 MiB peak RSS vs 686.1 MiB for 10 PHP workers (9.7x less RAM), 46 ms cold start.
- **WP-CLI (`c=1` median)**: `option get` 8.4 ms vs 205 ms (24.2x faster); `post list` 16.4 ms vs 220 ms (14.3x faster).
- **Mixed reads + live writes (`c=32` readers, REST updates every 80 ms)**: 61,888 req/s, 0.25 ms p50, 6.04 ms p99, 0 errors, 0 stale reads.

</details>

## Getting started

### Linux VPS

Run the installer on Ubuntu, Debian, Rocky/AlmaLinux, or Alpine to set up MariaDB, `wprs`, `systemd`, and HTTPS via Caddy:

```bash
curl -fsSL https://raw.githubusercontent.com/cullenwebber/wordpress-rust/main/deploy/install.sh \
  | sudo bash -s -- --domain example.com --email you@example.com --install-mariadb --enable-caddy
```

Already have MySQL or MariaDB? Drop `--install-mariadb` and pass `--db-host`, `--db-name`, `--db-user`, and `--db-pass`.

### Build from source

Requires stable Rust and MySQL 8.0+ or MariaDB 10.6+:

```bash
git clone https://github.com/cullenwebber/wordpress-rust.git
cd wordpress-rust
cargo build --release --no-default-features --locked -p wprs --bin wprs

cp deploy/wprs.toml.prod.example wprs.toml
./target/release/wprs install --config wprs.toml --url http://127.0.0.1:8080 \
  --title "My Site" --admin-user admin --admin-email you@example.test
./target/release/wprs serve --config wprs.toml --listen 127.0.0.1:8080
```

Open `http://127.0.0.1:8080/` for the site or `/wp-admin/` for the dashboard. For Docker, run `docker compose up -d` inside `deploy/`.

## Configuration

Settings live in [wprs.toml](deploy/wprs.toml.prod.example) instead of `wp-config.php`. For production, enable caching, compression, and admin script bundling:

```toml
[cache]
shared = true
page_cache = true

[server]
compression = true
bundle_admin_scripts = true
```

## Docs

- [Themes & plugins](docs/EXTENSIONS.md): unified `wp-content/` layout for block themes, classic Rust themes, and plugins.
- [Deployment](docs/DEPLOY.md): VPS installs, SSH deploys, Caddy, Nginx, Cloudflare, multisite, backups, and `systemd`.

## License

GPLv2-or-later. See [LICENSE](LICENSE).
