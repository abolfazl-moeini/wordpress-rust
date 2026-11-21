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

### Slice 4 — Borrow cached autoloaded options (November 21, 2026)

`get_option` now borrows `alloptions` and clones only the selected entry on an
unobserved cache hit. If `alloptions` or the global `all` hook can see the
array, the full array still goes through filter dispatch. Cold loads,
pre-option overrides, per-option filters, and invocation counts are unchanged.
Navigation's page links still call `Rewrite::load` repeatedly. The reads are
cheaper now, but the derived rewrite settings are not memoized: doing so
here would skip option hooks and could hide option writes within the request.

Fresh before/after comparison against checkout `2b8a698` on the same isolated
scale fixture and M1 Pro, using the fixture, parity, FPM, and load routines from
`bench/php-vs-rust` (`b60d961`). Both Rust binaries were release builds with
10 workers and 10 DB connections; PHP 8.3.20 used 10 FPM workers behind nginx
with OPcache tracing JIT. Each result is the median of three 5-second runs at
c=10 after a 2-second warm-up, rotating stack order. These are paired results
from a separate run, not directly comparable with the earlier table.

| Route | Path | Rust before (req/s) | Rust after (req/s) | PHP (req/s) |
| --- | --- | ---: | ---: | ---: |
| page | `/scale-post-00050/` | 45.9 | 95.4 | 232.0 |
| home | `/` | 37.1 | 67.2 | 167.4 |
| REST | `/wp-json/wp/v2/posts` | 127.7 | 317.3 | 296.4 |

Both Rust builds passed the benchmark parity check against PHP on all three
routes, and the Rust response bodies were byte-identical before and after.
All timed requests returned HTTP 200. The REST median exceeds PHP in this
run, but the per-run rates overlap (Rust 290–320, PHP 286–301 req/s).

### Slice 5 — Defer filter arguments until dispatch (November 21, 2026)

`apply_filters` now clones callback arguments only for a listener. The global
`all` hook still sees the original arguments before the named hook is looked
up, so it can register or remove named callbacks for the same invocation.
Filter counts still advance without listeners, and repeated hook names no
longer allocate a new count key.

Paired against `5beef0c` using the same M1 Pro, scale fixture, release builds,
PHP 8.3.20 FPM with OPcache tracing JIT, and rotating c=10 protocol as Slice 4.

| Route | Path | Rust before (req/s) | Rust after (req/s) | PHP (req/s) |
| --- | --- | ---: | ---: | ---: |
| page | `/scale-post-00050/` | 56.0 | 58.7 | 109.4 |
| home | `/` | 55.2 | 61.3 | 90.2 |
| REST | `/wp-json/wp/v2/posts` | 304.8 | 338.0 | 298.9 |

All three responses passed the PHP parity probe and were byte-identical
between Rust builds. All timed responses returned HTTP 200. The candidate
was faster in each paired repetition, but shared-host load varied widely:
PHP page throughput ranged from 106.8 to 229.9 req/s. Use this run's paired
results, not comparisons to the absolute rates in Slice 4.

### Slice 6 — Reuse default prose formatting data (November 21, 2026)

`convert_smilies` shares the immutable default table and search pattern;
translations no longer clone the table for each text fragment. `wptexturize`
shares the English replacement patterns and the HTML-only split pattern.
Filtered whitespace, smilies and texturize exclusions still use request data,
and observable filters keep their original arguments and invocation counts.

Paired against `370c3b4` on the same scale fixture, M1 Pro, and PHP 8.3.20
FPM tracing-JIT setup as Slice 5. Each cell is the median of three 5-second
runs at c=10 after a 2-second warm-up. Stack order rotated between runs.

| Route | Path | Rust before (req/s) | Rust after (req/s) | PHP (req/s) |
| --- | --- | ---: | ---: | ---: |
| page | `/scale-post-00050/` | 98.5 | 112.1 | 227.4 |
| home | `/` | 70.3 | 82.0 | 174.8 |
| REST | `/wp-json/wp/v2/posts` | 340.9 | 354.7 | 289.2 |
| single | `/scale-post-00001/` | 25.6 | 26.2 | 34.5 |
| category | `/category/scale-category-0001/` | 68.3 | 71.4 | 155.8 |
| search | `/search/alpha/` | 50.9 | 57.8 | 92.1 |
| RSS | `/feed/` | 241.0 | 251.2 | 278.3 |
| admin (authenticated) | `/wp-admin/edit.php` | 19.0 | 19.2 | 43.9 |

All eight passed the benchmark's existing PHP parity checks, and all timed
requests returned HTTP 200. Rust response bodies were byte-identical across
builds for the seven public routes; admin passed normalized parity but its
raw body hashes differed. Page, home and REST improved in each paired run.
The remaining five ran in a separate, busier window (one-minute load up to
41); their medians improved, but individual runs varied substantially.

### Slice 7 — Borrow the URL protocol list (November 21, 2026)

`esc_url` borrows the active protocol list rather than cloning it before each
check. Requests without a filtered list use immutable defaults. Pre-`wp_loaded`
filter counts, the global `all` hook, filtered keys and the empty-list reset
still follow WordPress. Explicit protocol lists and per-URL checks are unchanged.

Release builds paired against `d36c417` on the same scale fixture, M1 Pro and
PHP 8.3.20 FPM tracing-JIT setup as Slice 6. Medians of three 3-second runs at
c=10 after a 1-second warm-up; stack order rotated between runs.

| Route | Path | Rust before (req/s) | Rust after (req/s) | PHP (req/s) |
| --- | --- | ---: | ---: | ---: |
| page | `/scale-post-00050/` | 110.4 | 115.2 | 230.4 |
| home | `/` | 80.3 | 83.3 | 172.7 |
| REST | `/wp-json/wp/v2/posts` | 358.9 | 363.4 | 305.8 |
| single | `/scale-post-00001/` | 27.6 | 28.1 | 37.0 |
| category | `/category/scale-category-0001/` | 79.1 | 82.1 | 183.9 |
| search | `/search/alpha/` | 59.5 | 60.7 | 99.6 |
| RSS | `/feed/` | 269.5 | 271.9 | 306.5 |
| admin (authenticated) | `/wp-admin/edit.php` | 20.3 | 21.2 | 43.8 |

All eight passed the existing PHP parity checks on both builds, and all timed
requests returned HTTP 200. Public response bodies were byte-identical across
Rust builds; admin passed normalized parity. An initial preflight crossed a
second boundary in admin's `userSettings.time`; the successful rerun used the
same comparator. The medians rose by 0.9–4.4% on a shared host, but individual
pairs varied. Rust is still ahead of PHP only on the REST URL.

### Slice 8 — Reuse derived rewrite settings (November 21, 2026)

`Rewrite::load` still reads and filters the same options in the same order on
every call. When the resolved settings match, it reuses the request's last
derived rewrite object instead of rebuilding the tag and permastruct tables
for each link. Changed settings replace the entry, including after a
same-request option write or a filter returning a different value. Rule
generation and regex matching are unchanged.

Release builds paired against `587e916` on the same scale fixture and host as
Slice 7. Medians of three 3-second runs at c=10 after a 1-second warm-up; stack
order rotated between runs.

| Route | Path | Rust before (req/s) | Rust after (req/s) | PHP (req/s) |
| --- | --- | ---: | ---: | ---: |
| page | `/scale-post-00050/` | 114.9 | 115.4 | 211.6 |
| home | `/` | 80.4 | 82.9 | 159.5 |
| REST | `/wp-json/wp/v2/posts` | 340.1 | 354.0 | 273.8 |
| single | `/scale-post-00001/` | 27.9 | 28.1 | 36.0 |
| category | `/category/scale-category-0001/` | 79.9 | 81.2 | 175.9 |
| search | `/search/alpha/` | 60.6 | 63.1 | 97.8 |
| RSS | `/feed/` | 272.6 | 270.3 | 307.3 |
| admin (authenticated) | `/wp-admin/edit.php` | 21.3 | 21.0 | 42.3 |

All eight URLs passed PHP parity on both builds; all measured requests
returned HTTP 200. Public responses were byte-identical across Rust builds.
Preflight attempts that crossed a one-second boundary in admin's
`userSettings.time` were retried with the same comparator. Page throughput
was nearly unchanged; home, REST and search rose, and RSS and admin dipped.
Host load varied between runs, so these small differences do not establish a
consistent gain or regression. Rust remains ahead of PHP only on REST.

### Slice 9 — Reuse compiled rewrite rules (November 21, 2026)

Each worker reuses compiled rules by exact pattern, including failed
compilations. The cache clears when a new entry would exceed 128 patterns;
patterns longer than 1 KiB are still matched but aren't retained. The
current request still reads the rewrite option, walks rules in order, tries
raw and decoded paths, and validates verbose page matches as before.

Release builds paired against `65480ed` on the same scale fixture and host
as Slice 8. Medians of three 3-second runs at c=10 after a 1-second warm-up;
stack order rotated between runs.

| Route | Path | Rust before (req/s) | Rust after (req/s) | PHP (req/s) |
| --- | --- | ---: | ---: | ---: |
| page | `/scale-post-00050/` | 113.2 | 121.2 | 212.0 |
| home | `/` | 78.8 | 78.6 | 162.9 |
| REST | `/wp-json/wp/v2/posts` | 358.8 | 357.6 | 278.3 |
| single | `/scale-post-00001/` | 26.8 | 27.5 | 34.6 |
| category | `/category/scale-category-0001/` | 77.8 | 77.8 | 160.0 |
| search | `/search/alpha/` | 58.1 | 61.0 | 93.0 |
| RSS | `/feed/` | 262.8 | 285.1 | 290.7 |
| admin (authenticated) | `/wp-admin/edit.php` | 19.6 | 19.4 | 44.7 |

All eight URLs passed PHP parity on both builds; all measured requests
returned HTTP 200. Public responses were byte-identical across Rust builds.
Page and RSS medians rose 7% and 8%, respectively; home, category, REST and
admin changed little. Host load varied across runs. The highest observed Rust
RSS across all timed runs rose from 156.4 to 173.9 MiB; neither build met
the memory target. Rust throughput remains ahead of PHP only on REST.

### Slice 10 — Copy-on-write `PhpArray` (November 21, 2026)

`wprs_php::PhpArray` now stores its ordered map in `Option<Arc<IndexMap<Key, Value>>>`
instead of an inline `IndexMap`, matching PHP's refcounted copy-on-write array
semantics. Empty arrays allocate nothing, cloning is O(1), missing-key
`get_mut`/`remove` preserve sharing without detaching, and `Value` shrinks
inline. IEEE `PartialEq` semantics (including `NaN != NaN`) are unchanged.

Release builds (`CARGO_PROFILE_RELEASE_DEBUG=true`) paired against `c075e1c6`
on the isolated scale fixture (`--workers 10`, `pool_max = 10`), M1 Pro.
Medians of three 3-second `oha` 1.17.0 runs at c=10 after a 1-second warm-up;
stack order rotated between runs.

| Route | Path | Rust before (req/s) | Rust after (req/s) | Delta |
| --- | --- | ---: | ---: | ---: |
| page | `/scale-post-00050/` | 163.2 | 175.2 | +7.4% |
| home | `/` | 121.9 | 140.2 | +15.0% |

Both routes improved in all three paired runs and produced byte-identical
responses across builds (all timed requests HTTP 200). `Value::clone` and
`drop_glue<Value>` disappeared from the top sampled CPU functions on both
routes (`wprs_hooks::apply_filters` fell from 27.5% to 13.5% on page and from
29.4% to 18.1% on home).

### Slice 11 — Navigation page-list, permalink/rewrite, option and KSES fast paths (November 21, 2026)

Reduced per-item overhead in `wprs_theme::navigation::page_list`,
`wprs_feeds::permalinks`/`links`, `wprs_query::rewrite::Rewrite::load`,
`wprs_options::get`, and `wprs_formatting::kses`/`entities`:
- `PhpArray::get_bytes` looks up byte keys without heap allocation;
  `ObjectCache` tracks `options_version()` and borrows `alloptions` without
  allocating cache keys.
- `wprs_options::get` uses stack-buffered hook names and skips argument
  allocations for unobserved `pre_option_*` / `pre_option` /
  `pre_wp_load_alloptions` / `option_*` filters while preserving `did_filter`.
- `Rewrite::load` reuses the cached `Arc<Rewrite>` by `options_version` when
  no relevant option filters are observed, and `_get_page_link` reuses the
  loaded `Rewrite` for `user_trailingslashit`.
- Permalink and URL filters (`get_post_status`, `get_page_uri`,
  `pre_post_link`, `post_link`, `user_trailingslashit`, `set_url_scheme`,
  `home_url`) skip building `post_value(post)` / extra arguments when
  unobserved.
- `normalize_entities` and `kses::content` fast-path plain text without `&`,
  control bytes, `<`/`>`, or `pre_kses` observers.
- `navigation::page_list` replaces O(N²) parent/child scans with `HashMap`
  lookups, computes `aria_label` only for items with children, and appends
  link markup directly.

Release builds (`CARGO_PROFILE_RELEASE_DEBUG=true`) paired against `4a32db49`
on the isolated scale fixture (`--workers 10`, `pool_max = 10`), M1 Pro.
Medians of three 3-second `oha` 1.17.0 runs at c=10 after a 1-second warm-up;
stack order rotated between runs.

| Route | Path | Rust before (req/s) | Rust after (req/s) | Delta | PHP-FPM ref (req/s) |
| --- | --- | ---: | ---: | ---: | ---: |
| page | `/scale-post-00050/` | 187.2 | 200.1 | +6.9% | 212.0 |
| home | `/` | 145.9 | 153.2 | +5.0% | 162.9 |

Both routes improved in all three paired runs and produced byte-identical
responses across builds (all timed requests HTTP 200).

### Slice 12 — `convert_smilies` and `wptexturize` zero-PCRE fast paths (November 21, 2026)

Eliminated per-block/per-post PCRE split, match, and regex-construction
overhead in `wprs_formatting::smilies::convert_smilies` and
`wprs_formatting::texturize::wptexturize`:
- `Smilies` precomputes a 256-bit first-byte bitmap and per-byte bucket ranges
  into its sorted smiley table (`may_match`); `convert_smilies` skips PCRE
  splitting and matching entirely when no smiley substring appears in non-ignored
  text chunks, replaces `<[^>]*>` splitting and ignored-tag matching with a
  zero-copy Rust scanner, lazily allocates output only on the first match, and
  runs a single `preg_match_all` pass instead of two `preg_replace_callback`
  passes when smilies do match.
- `wptexturize` caches `Spaces` (`Default` vs `Custom(Arc<[u8]>)`) without
  per-call `Vec<u8>` clones or unobserved `wp_spaces_regexp` filter allocations,
  skips shortcode PCRE scanning when `[` is absent, replaces `HTML_SPLIT` PCRE
  with a zero-copy `HtmlSplitIter` when no shortcodes match, replaces
  `AMP_PATTERN` PCRE with a pure-Rust `replace_amp`, precomputes `primes()`
  patterns in `DEFAULT_PATTERNS`, gates static/quote/dash/multiplication passes
  on a single byte-class scan, and allocates output lazily only when a chunk
  changes.

Release builds (`CARGO_PROFILE_RELEASE_DEBUG=true`) paired against `11aaeb74`
on the isolated scale fixture (`--workers 10`, `pool_max = 10`), M1 Pro.
Medians of three 3-second `oha` 1.17.0 runs at c=10 after a 1-second warm-up;
stack order rotated between runs.

| Route | Path | Rust before (req/s) | Rust after (req/s) | Delta | PHP-FPM ref (req/s) |
| --- | --- | ---: | ---: | ---: | ---: |
| page | `/scale-post-00050/` | 190.1 | 401.1 | +111.0% | 212.0 |
| home | `/` | 143.5 | 274.4 | +91.2% | 162.9 |

Both routes improved in all three paired runs and produced byte-identical
responses across builds (all timed requests HTTP 200; page 116,151 B, home
138,854 B). Removing the per-chunk PCRE calls eliminated both CPU time and
10-worker PCRE cache contention, putting `wprs` ahead of the PHP-FPM reference
on both routes.

### Slice 13 — Cache derived global-styles CSS and hashes per resolved theme.json (November 21, 2026)

Eliminated per-request stylesheet generation, `serde_json` metadata
construction, `json_encode_decoded` + MD5 hashing, and transient array cloning
for resolved theme.json trees in `wprs-theme`:
- `theme_json::ResolvedData` pairs the cached merged `Value` with lazy
  `OnceLock` slots for pure stylesheet derivatives (`global_base`,
  `classic_global`, `block_node_styles` with precomputed `wp-block-*` core
  handles, `block_style_cache` hash + entries, and `duotone_block_names`) plus
  `root_padding_aware`. Each request still reads the active theme, checks the
  `wp_theme_json_data_*` hooks, and queries published `wp_global_styles` user
  data so theme switches and saved-style edits select a fresh `ResolvedData`.
- Upgraded the single-revision `resolve_merged_data` and `resolve_classic_data`
  caches from `Mutex` to `RwLock`, with a zero-allocation fast path when user
  global styles are `Null`.
- `page::styles_for_blocks_cache` still reads `wp_styles_for_blocks` on every
  request and updates it on any hash mismatch or missing block entry, but checks
  warm hits via `PhpArray::get_bytes` without cloning the cached `blocks` map.

Release builds (`CARGO_PROFILE_RELEASE_DEBUG=true`) paired against `71f8b3da`
on the isolated scale fixture (`--workers 10`, `pool_max = 10`), M1 Pro.
Medians of three 3-second `oha` 1.17.0 runs at c=10 after a 1-second warm-up;
stack order rotated between runs (background host load rose between R1 and
R2/R3, so all stacks slowed together; `after` led `before` in all three rounds).

| Route | Path | Rust before (req/s) | Rust after (req/s) | Delta | PHP-FPM ref (req/s) |
| --- | --- | ---: | ---: | ---: | ---: |
| page | `/scale-post-00050/` | 210.9 | 284.1 | +34.7% | 80.2 |
| home | `/` | 129.1 | 174.4 | +35.1% | 63.0 |

Both routes improved in all three paired runs (R1: 359.1 -> 438.3 and 236.7 ->
264.7; R2: 210.9 -> 284.1 and 129.1 -> 168.9; R3: 188.9 -> 272.3 and 128.5 ->
174.4) and produced byte-identical responses across builds (all timed requests
HTTP 200; page 116,151 B, home 138,854 B).
