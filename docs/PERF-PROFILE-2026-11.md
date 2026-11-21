# WordPress Rust CPU profile, November 21, 2026

The largest cost on both routes was retrieving options. It accounted for
63.4% of sampled active request-worker CPU on the page and 57.2% on home.
Repeated page permalink generation in the navigation block drove many of
those reads. An ordinary cache hit copies the full `alloptions` map before
the caller looks up one key.

## Capture

- Source `39614b6`, which includes the request-local cache branch at `398d8f8`.
  Built with Rust 1.100.0 and `CARGO_PROFILE_RELEASE_DEBUG=true cargo build --release`.
- MacBookPro18,1, Apple M1 Pro, ten cores, macOS 14.1.1. Isolated scale
  fixture with 10,000 posts/pages, 50,000 comments, Twenty Twenty-Five
  and pretty permalinks. MySQL 8.0.40 on loopback. Rust used ten request
  workers and a ten-connection pool. SQL instrumentation was off.
- Two samples each for `/scale-post-00050/` and `/`, alternating route order.
  Each `oha` 1.17.0 run used ten HTTP/1.1 keep-alive connections, no compression,
  and the harness Host header. Started `sample <pid> 10 1 -fullPaths` four
  seconds into each 20-second load window. Every response was HTTP 200.

The shares below use 61,010 page and 85,514 home observations of the
`wprs-request-*` threads after removing samples ending in recognizable waits,
including lock, receive, and idle waits. They estimate active CPU by sampled
stack and attribute each observation to one region. The omitted rows account
for roughly 2% of active samples. Tokio and MySQL run outside these shares.
The PHP column uses the pinned WordPress 7.1.4 source.

| Rust work and source | Page | Home | WordPress behavior and what can be reused |
| --- | ---: | ---: | --- |
| Option retrieval and temporary destruction, `wprs-options/src/lib.rs::get` / `load_all`, `wprs-cache/src/lib.rs::ObjectCache::get` | 63.4% | 57.2% | PHP looks up options in a request-local, copy-on-write array. `WP_Object_Cache::get` clones objects and returns arrays by value without an eager deep copy. Rust can share the cached array or read one entry inside the request. Preserve option filters and writes. |
| Other filter dispatch and callbacks, `wprs-hooks/src/lib.rs::apply_filters` / `dispatch` | 8.0% | 12.6% | PHP increments filter counts and checks for listeners before arranging callback arguments. Rust can defer argument cloning to the listener path and reuse the frozen registry. Hook counts and overlays remain request-local. |
| Block rendering and remaining block content filters, `wprs-blocks/src/render.rs::render_inner`, `wprs-feeds/src/content.rs::apply_block_content_filters` | 4.5% | 9.0% | PHP runs `render_block` with current post and ancestor context. Rust can parse bundled immutable templates and build static registries at startup. Database templates can reuse parsed blocks keyed by content version. Dynamic rendering stays per request. |
| Prose formatting, `wprs-formatting/src/smilies.rs::convert_smilies` and `texturize.rs::wptexturize` | 5.2% | 5.9% | PHP initializes smiley tables and texturizing static data once per request, then processes each string. Rust already caches compiled PCRE patterns. Reuse default tables and patterns and keep locale, filters and text handling in the request. |
| Escaping and URL sanitation, `wprs-formatting/src/url.rs::esc_url` and `protocols.rs::allowed_protocols` | 4.6% | 4.5% | PHP shares an allowed-protocols list through a function static. Rust already seeds request state. Borrow the list or share immutable defaults while keeping filtered variants and per-value escaping. |
| Navigation and permalink construction after option reads, `wprs-theme/src/navigation.rs::responsive` and `wprs-feeds/src/permalinks.rs::_get_page_link` | 4.2% | 4.2% | PHP renders the menu and its current-item state per request and uses the global rewrite object while generating links. Rust can reuse a parsed menu tree by content version. The current item, authorizations and link filters need request context. |
| Global CSS preparation, `wprs-theme/src/page.rs::styles_for_blocks_cache` and `wprs-theme/src/stylesheet.rs::block_node_styles` | 3.8% | 3.3% | PHP reuses theme JSON within a request and uses the `wp_styles_for_blocks` transient for individual CSS nodes keyed by merged data. Rust can compile bundled CSS at startup. Saved styles, theme switches, development mode and filters must govern reuse of merged styles. |
| Rewrite setup and matching after option reads, `wprs-query/src/rewrite.rs::Rewrite::load` and `wprs-query/src/wp.rs::Wp::parse_request` | 3.8% | 1.2% | PHP constructs the global `WP_Rewrite` once at bootstrap and lazily caches `get_page_permastruct()`. Rust can reuse the derived structure for a snapshot of resolved settings and registrations. Cache compiled rules by their revision and still match each incoming path. |

`Rewrite::load` was on 50.6% of page and 44.0% of home active stacks
**including option reads**. Most of that time was under option retrieval.
The cache-hit array copy accounted for 16.6% and 14.8%, respectively.
The `alloptions` filter path, which constructs arguments before checking for
listeners, accounted for another 28.6% and 26.1%. Destruction under the
remaining option call accounted for 14.2% and 12.7%. The allocator was the
leaf on about 61% of active observations on each route.

Allocator lock waits were another 16.5% of **all** sampled page worker
observations and 19.3% of home observations. Socket receive waits were
4.8% and 4.0%. These wait shares use a different denominator from the CPU
table. The dominant option share held in each repetition, at 62.8–63.6%
on page and 56.8–57.5% on home.

Sampled load windows completed 18.7–25.5 page and 20.5–22.1 home requests/s.
A short run without the sampler reached 41.0 and 33.6 requests/s. This was a
shared machine with one-minute load averages of roughly 17–19 during
capture. The earlier throughput study is in the [first-pass benchmark
report](https://github.com/cullenwebber/wordpress-rust/blob/b60d96176e9a74d301c3b720cbd72738a69ad5b5/docs/BENCHMARK-2026-11.md).

## First change to try

On an `alloptions` cache hit, read just the requested entry when no
`pre_wp_load_alloptions`, `alloptions` or `all` callback can observe the
array. Keep the full filter path for observable cases, and preserve
`did_filter`, option defaults and invalidation. Re-run these captures and
the option, cache, hook and front-end parity suites against that change.
