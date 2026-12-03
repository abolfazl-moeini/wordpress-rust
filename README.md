<p align="center"><img src="docs/logo.png" width="440" alt="WordPress Rust Logo"></p>

## About

WordPress Rust (`wprs`) is a native Rust rewrite of WordPress 7.1.4. It compiles the web server, themes, plugins, REST API, and WP-CLI into one binary that runs against MySQL 8.0+, MariaDB 10.6+, PostgreSQL 14+ (including Neon), or a single embedded SQLite file. No PHP or PHP-FPM needed.

What's included:

- Core WordPress 7.1.4 (`db_version 61833`), pretty permalinks, feeds, XML sitemaps, comments, revisions, cron, WXR import/export, multisite, and `wp_mail`.
- Full `wp-admin`, Gutenberg Block Editor, Site Editor, Media Library, and bundled themes (Twenty Twenty-Five, Twenty Twenty-Four, Twenty Twenty-Three, and classic Twenty Twenty-One).
- All 257 core REST API routes, Application Passwords, 77 XML-RPC methods, and built-in WP-CLI (`wprs wp`).
- Pluggable databases (MySQL, MariaDB, PostgreSQL/Neon, embedded SQLite) and remote media uploads (local disk, S3/Cloudflare R2, Vercel Blob).
- Built-in in-memory database cache, in-memory HTTP response cache with automatic invalidation on writes, Brotli/Gzip compression, and admin script bundling.
- A Rust SDK (`wprs-sdk`) with WPRS-CF (an SCF/ACF-compatible custom fields plugin) built in.

## Benchmarks

Tested on an Apple M1 Pro (10 cores, 16 GiB RAM) against a 10,000-post, 50,000-comment MySQL 8.0 database using Twenty Twenty-Five and `/%postname%/` permalinks. Both ran 10 workers; PHP 8.3.20 used OPcache and tracing JIT.

Concurrency is measured in simultaneous in-flight requests with zero pause between them, not individual visitors. At 128 concurrent requests, `wprs` sustains over 1,700 dynamic pages/sec (roughly 15k to 30k active readers browsing at once) or 120k+ cached pages/sec (over 1 million active readers).

The charts compare three built-in `wprs` modes:

- **Uncached**: queries MySQL and renders fresh HTML/JSON on every request.
- **In-memory DB cache**: caches database query results in RAM while still rendering HTML/JSON dynamically on every request.
- **In-memory HTTP cache**: serves pre-rendered, Brotli-compressed HTTP responses from RAM and invalidates automatically on writes.

![Dynamic rendering throughput: wprs vs PHP 8.3](docs/perf/charts/throughput-dynamic-vs-php.png)

![wprs in-memory HTTP cache throughput](docs/perf/charts/throughput-fullstack.png)

![Front page throughput and 99th-percentile latency at 128 concurrent requests](docs/perf/charts/scaling-and-latency.png)

<details>
<summary>Full 12-route benchmark numbers</summary>

| Route | SQL (uncached -> DB cache) | PHP 8.3 (10 concurrent, 1-req median) | `wprs` uncached (10 concurrent, 1-req median) | `wprs` in-memory DB cache (10 concurrent, 1-req median) | `wprs` in-memory HTTP cache |
| --- | ---: | ---: | ---: | ---: | ---: |
| Front page (`/`) | 15 -> 0 | 190.5/s (60.9 ms) | 798.4/s (9.5 ms) | 1,743/s (3.3 ms) | 155,943/s |
| Single post | 30 -> 0 | 182.8/s (67.3 ms) | 694.8/s (13.4 ms) | 1,661/s (3.1 ms) | 156,593/s |
| Category archive | 21 -> 0 | 196.8/s (52.2 ms) | 894.8/s (9.0 ms) | 1,591/s (3.5 ms) | 159,535/s |
| Search (`/?s=alpha`) | 21 -> 0 | 98.5/s (71.8 ms) | 173.9/s (39.4 ms) | 1,528/s (3.8 ms) | n/a |
| RSS 2.0 feed | 12 -> 0 | 320.7/s (26.4 ms) | 483.6/s (16.9 ms) | 2,830/s (2.7 ms) | 163,834/s |
| 404 page | 12 -> 0 | 242.3/s (40.1 ms) | 1,342/s (7.0 ms) | 2,232/s (2.2 ms) | n/a |
| REST `/wp/v2/posts` | 8 -> 0 | 322.2/s (34.1 ms) | 1,569/s (7.4 ms) | 5,720/s (1.1 ms) | 158,732/s |
| Login | 4 -> 0 | 694.8/s (9.0 ms) | 10,613/s (0.40 ms) | 44,055/s (0.10 ms) | n/a |
| Admin posts (`edit.php`) | 36 -> 0 | 40.2/s (188.5 ms) | 157.4/s (41.8 ms) | 803.3/s (7.5 ms) | n/a |
| Block editor (`post.php`) | 65 -> 0 | 44.6/s (109.2 ms) | 328.3/s (40.4 ms) | 2,365/s (2.9 ms) | n/a |
| Admin AJAX | 10 -> 0 | 893.9/s (7.3 ms) | 7,177/s (0.60 ms) | 68,227/s (0.07 ms) | n/a |
| Static JS (`jquery.min.js`) | 0 -> 0 | 34.4/s (0.53 ms) | 82,516/s (0.04 ms) | 133,461/s | 150,130/s |

- **Memory and startup**: 64.3 MiB peak RSS vs 686.1 MiB for 10 PHP workers (10.7x less RAM), 53 ms cold start.
- **WP-CLI (single-request median)**: `option get` 8.4 ms vs 205 ms (23.4x faster); `post list` 15.8 ms vs 220 ms (15.0x faster).
- **Mixed reads + live writes (32 readers, REST updates every 80 ms)**: 66,053 req/s, 0.25 ms median, 4.62 ms p99, 0 errors, 0 stale reads.

</details>

## Get started

### Local

Requires stable Rust. Embedded SQLite works out of the box with no database server (PostgreSQL and MySQL/MariaDB are also supported):

```bash
git clone https://github.com/cullenwebber/wordpress-rust.git
cd wordpress-rust
cargo build --release --no-default-features --locked -p wprs --bin wprs

cp deploy/wprs.toml.sqlite.example wprs.toml
./target/release/wprs install --config wprs.toml --url http://127.0.0.1:8080 \
  --title "My Site" --admin-user admin --admin-email you@example.test
./target/release/wprs serve --config wprs.toml --listen 127.0.0.1:8080
```

Open `http://127.0.0.1:8080/` for the site or `http://127.0.0.1:8080/wp-admin/` for the dashboard.

### Cloudflare

Run 100% on Cloudflare with zero external database: Cloudflare Containers runs `wprs` with embedded SQLite, Litestream continuously replicates the database to a single Cloudflare R2 bucket (which also stores media uploads), and the Worker caches public pages and admin assets at the edge.

```bash
cd deploy/cloudflare
npm install
npx wrangler r2 bucket create wprs-site

# Set your Worker secrets (R2 API token + random seed)
npx wrangler secret put R2_BUCKET
npx wrangler secret put CLOUDFLARE_ACCOUNT_ID
npx wrangler secret put R2_ACCESS_KEY_ID
npx wrangler secret put R2_SECRET_ACCESS_KEY
npx wrangler secret put WPRS_SECRET_SEED

npm run deploy
```

No local Docker? Set `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` in GitHub Actions secrets and trigger the **Deploy to Cloudflare Containers** workflow. To pin container placement closer to your users (for example `OC,APAC` or `WEUR,EEUR`), pass the `regions` workflow input or set `constraints.regions` in [deploy/cloudflare/wrangler.jsonc](deploy/cloudflare/wrangler.jsonc).

### Vercel

Import the repository into Vercel and attach **Neon Postgres** and **Vercel Blob** in the Storage tab. The root `Dockerfile` and `vercel.json` select Vercel's Container Runtime automatically.

[![Deploy with Vercel](https://vercel.com/button)](https://vercel.com/new/clone?repository-url=https%3A%2F%2Fgithub.com%2Fcullenwebber%2Fwordpress-rust&env=DATABASE_URL,BLOB_READ_WRITE_TOKEN,WPRS_SECRET_SEED)

### Linux VPS

On Ubuntu, Debian, Rocky/AlmaLinux, or Alpine, the installer sets up `wprs`, `systemd`, and automatic HTTPS via Caddy with embedded SQLite (or MariaDB/PostgreSQL):

```bash
# Embedded SQLite (fastest setup, no database server):
curl -fsSL https://raw.githubusercontent.com/cullenwebber/wordpress-rust/main/deploy/install.sh \
  | sudo bash -s -- --domain example.com --email you@example.com --sqlite --enable-caddy

# Or install MariaDB locally:
curl -fsSL https://raw.githubusercontent.com/cullenwebber/wordpress-rust/main/deploy/install.sh \
  | sudo bash -s -- --domain example.com --email you@example.com --install-mariadb --enable-caddy
```

Already have MySQL, MariaDB, or PostgreSQL/Neon? Pass `--postgres-url` or `--db-host`/`--db-name`/`--db-user`/`--db-pass`. See [Deployment](docs/DEPLOY.md) for full Cloudflare, Vercel, Docker, and VPS instructions.

## Trade-offs

- **No PHP runtime**: existing PHP plugins and PHP-based classic themes do not execute. Plugins and classic themes are written as compiled Rust crates using `wprs-sdk`.
- **Block themes work directly**: standard WordPress block themes (`theme.json` + HTML templates/parts) load without writing Rust.
- **Standalone server binary**: `wprs` runs as a persistent HTTP server (VPS, Docker, Cloudflare Containers, Vercel Container Runtime), not on PHP-only shared hosting.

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
- [Deployment](docs/DEPLOY.md): Cloudflare Containers, Vercel, VPS installs, SSH deploys, Caddy, Nginx, multisite, backups, and `systemd`.
- [Contributing](CONTRIBUTING.md) and [Security](SECURITY.md).

## License

GPLv2-or-later. See [LICENSE](LICENSE).

WordPress Rust (`wprs`) is an independent project and is not affiliated with, endorsed by, or sponsored by the WordPress Foundation or Automattic.
