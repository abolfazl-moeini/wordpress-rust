# Request-Local Caching Performance Log

Hardware: MacBook Pro (`MacBookPro18,1`), Apple M1 Pro (10 cores), 16 GiB RAM, macOS 14.1.1.
Fixture: `scale` snapshot (10,000 posts, 50,000 comments, 2,000 terms, 1,000 users, Twenty Twenty-Five, `/%postname%/`), release build (`wprs serve --workers 10`, `pool_max = 10`) vs PHP 8.3.20 FPM + OPcache tracing JIT (10 workers behind nginx).
Load tool: `oha` 1.17.0, concurrency 10, 2 s warm-up + 5 s timed run.
SQL counts: Rust `WPRS_SQL_DEBUG=log` (`Connection::query_count()` after session setup) vs PHP `SAVEQUERIES` (`$wpdb->num_queries`).

## Per-URL SQL Queries (Rust vs PHP)

| URL | Path | PHP SQL | Baseline | Slice 1 (Comments) | Slice 2 (Posts & Meta) | Slice 3 (Terms & Users) | vs PHP |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| home | `/` | 23 | 49 | 49 | 21 | **20** | -13% |
| single | `/scale-post-00001/` | 58 | 206 | 91 | 54 | **50** | -14% |
| page | `/scale-post-00050/` | 21 | 25 | 25 | 23 | **22** | +5% |
| category | `/category/scale-category-0001/` | 27 | 63 | 63 | 35 | **27** | 0% |
| search | `/search/alpha/` | 30 | 57 | 57 | 26 | **25** | -17% |
| rss | `/feed/` | 14 | 49 | 49 | 21 | **12** | -14% |
| rest | `/wp-json/wp/v2/posts` | 25 | 146 | 146 | 18 | **18** | -28% |

## Per-URL Throughput at c=10 (req/s)

| URL | Path | PHP req/s | Baseline | Slice 1 (Comments) | Slice 2 (Posts & Meta) | Slice 3 (Terms & Users) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| home | `/` | 134.8 | 57.6 | 54.4 | 64.6 | **69.1** |
| single | `/scale-post-00001/` | 32.8 | 15.5 | 21.1 | 22.5 | **25.4** |
| page | `/scale-post-00050/` | 179.3 | 73.3 | 70.7 | 73.4 | **78.3** |
| category | `/category/scale-category-0001/` | 137.9 | 56.7 | 56.0 | 60.9 | **65.0** |
| search | `/search/alpha/` | 79.3 | 49.2 | 47.4 | 49.3 | **50.6** |
| rss | `/feed/` | 289.2 | 192.6 | 197.5 | 213.6 | **207.1** |
| rest | `/wp-json/wp/v2/posts` | 288.5 | 152.0 | 147.4 | 177.1 | **190.2** |

## Slices

### Slice 1 — SQL instrumentation, `ObjectCache` `last_changed`/typed groups, and comment caching
- Added per-request SQL counter and optional query logger on `wprs_db::Connection` behind `WPRS_SQL_DEBUG` (`count` / `log`, off by default) and `WPRS_SQL_LOG_FILE`.
- Extended `wprs_cache::ObjectCache` with `wp_cache_get_last_changed` / `wp_cache_set_last_changed`, salted cache helpers (`get_salted` / `set_salted`), and request-local typed entity/query caches unified with `flush()`, `flush_group()`, `delete()`, and `suspend_additions()`.
- Ported comment caching in `wprs-query::cache`, `wprs-theme::comments`, `wprs-rest::comments`, `wprs-rest::comment_deletes`, and `src/ctx/auth.rs`:
  - `get_comment` reads/populates the `'comment'` group;
  - `update_comment_cache` / `_prime_comment_caches` prime comment rows from `WP_Comment_Query` and REST collection loads;
  - `WP_Comment_Query` (`query_comments`, `found_comments`, and `get_page_of_comment` older-comment counts) caches in `'comment-queries'` salted by `last_changed('comment')`;
  - `CapabilityContext::cap_comment_post_id` reads from `'comment'` cache before querying MySQL;
  - `clean_comment_cache` and fail-safe write invalidation on `RowContext`/`QueryContext` keep writes within a request coherent.
- Result on `/scale-post-00001/`: 206 → 91 SQL queries (-115), 15.5 → 21.1 req/s (+36%).

### Slice 2 — Posts and metadata caching (`get_post`, `_prime_post_caches`, `update_meta_cache`, `WP_Query` priming)
- Added `get_post`, `update_post_cache`, `prime_post_caches`, `clean_post_cache`, `update_meta_cache`, `get_meta_all`, `get_meta_values`, `get_meta_single`, and `clean_meta_cache` to `wprs-query::cache`.
- Wired `WP_Query` (`load_posts` and `get_posts`) to prime `'posts'` and `'post_meta'` caches (matching WordPress `update_post_caches` / `_prime_post_caches`, respecting `cache_results` and `update_post_meta_cache`).
- Routed `get_post`, `CapabilityContext::cap_post` / `cap_meta`, and postmeta reads across `wprs-query`, `wprs-feeds`, `wprs-theme`, `wprs-rest`, and `src/` through the request-local `'posts'` and `'post_meta'` caches.
- Matched `WP_Query::set_found_posts` in REST `latest_revision` by skipping `SELECT FOUND_ROWS()` when no revision row matched.
- Results: `home` 49 → 21 (PHP 23), `single` 91 → 54 (PHP 58), `page` 25 → 23 (PHP 21), `category` 63 → 35 (PHP 27), `search` 57 → 26 (PHP 30), `rss` 49 → 21 (PHP 14), `rest` 146 → 18 (PHP 25). Throughput rose across all routes (`home` 54.4 → 64.6, `rest` 147.4 → 177.1, `rss` 197.5 → 213.6 req/s).

### Slice 3 — Terms and users caching (`get_term`, `WP_Term_Query`, `get_user`, `cache_users`, `update_post_author_caches`)
- Added `get_term`, `update_term_cache`, `cached_term_query` (salted by `last_changed('terms')`), `clean_term_cache`, `clean_object_term_cache`, `get_user`, `get_user_field`, `cache_users`, `update_post_author_caches`, and `clean_user_cache` in `wprs-query::cache`.
- Wired `wp_query::term_row` through `cached_term_query`, `wprs-feeds::terms::term_rows` through `'terms'` cache, and `get_term` in `wprs-theme::term_blocks` and `wprs-rest::terms`.
- Wired `update_post_author_caches` in `wprs-feeds::rss2` and routed user lookups across `rss2`, `permalinks`, `comments`, `page`, `blocks`, `latest_posts`, `query_loop`, `wprs-rest::comments`, and `CapabilityContext::cap_user_exists` through `'users'` cache.
- Passed `update_post_meta_cache = false` on the `page-list` block query (matching PHP `get_pages()`).
- Results: every benchmark URL is now at, below, or within 5% of PHP's SQL query count (`home` 20 vs 23, `single` 50 vs 58, `page` 22 vs 21, `category` 27 vs 27, `search` 25 vs 30, `rss` 12 vs 14, `rest` 18 vs 25). Throughput improved further (`single` 15.5 → 25.4 req/s +64%, `rest` 152.0 → 190.2 req/s +25%, `home` 57.6 → 69.1 req/s +20%). Remaining gap vs PHP at c=10 is now outside request-local SQL count (e.g. per-checkout `SET NAMES`/`sql_mode` roundtrips, theme/CSS rendering CPU, and future process-wide caching per SPEC §5.5).
