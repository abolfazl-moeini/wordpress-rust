# WordPress Rust — Implementation Specification

Status: draft 1, 2026-11-15; owner scope update 2026-11-16. Audience: the implementing agent (and its sub-agents).

The project is named **WordPress Rust**. `wprs` is its short form: the command-line program, the crate prefix and the configuration file name. This document uses `wprs` for the software and "WordPress" for the original PHP software.

---

## 0. How to use this document

This is the contract for a ground-up reimplementation of WordPress core in Rust. Read sections 1 to 5 completely before writing any code. Sections 6 to 10 are reference material per subsystem. Section 11 defines how work is verified. Section 13 is the build order.

Three rules override everything else:

1. **The pinned WordPress source is the behavioural source of truth.** Where this document is silent or wrong about what WordPress does, WordPress wins. Where this document deliberately differs from WordPress, the difference is listed in section 2.3 or recorded in `docs/DEVIATIONS.md`.
2. **Nothing counts as done until the differential harness (section 11) says so.** Unit tests you wrote yourself against your own understanding are not evidence of parity.
3. **Never weaken, skip or special-case a parity test to make it pass.** Fix the implementation, or record a deviation with a reason and get it approved by the project owner.

---

## 1. Goal

Reimplement WordPress core as a single persistent Rust server that:

- uses the **WordPress database structure unchanged** (same tables, columns and indexes), on databases it creates itself. Opening a database made by PHP WordPress is not a requirement;
- exposes the **same HTTP surface**: URLs, redirects, status codes, headers that matter, REST API JSON, feeds, sitemaps, XML-RPC, and semantically equal HTML;
- provides **wp-admin 1:1**, by shipping WordPress's own admin CSS/JS and block editor bundles and rendering the same markup from Rust;
- lets authors write **plugins and themes in Rust** the way they would write them in PHP for WordPress: same concepts, same function names, same file layout where it makes sense;
- is at least **10x faster** than PHP WordPress (section 12).

There is no PHP anywhere in the product: no interpreter, no PHP files read, parsed or executed at build time or runtime. A PHP WordPress install exists only inside the test harness, as the reference oracle that wprs is compared against. wprs and PHP WordPress never share a live database.

---

**Current implementation phase:** single-site core first. The owner-approved deferrals in section 2.4 override broader descriptions of the eventual port below.

## 2. Fixed decisions

These were decided by the project owner. Do not reopen them; raise a question instead if one proves unworkable.

### 2.1 Decision table

| Area                               | Decision                                                                                                                                                                                                                                                                                                         |
| ---------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| PHP plugins and classic PHP themes | Not supported. No PHP runtime.                                                                                                                                                                                                                                                                                   |
| Plugins                            | Rust crates placed in the `wp-content/plugins/` folder and **compiled into the server binary**. Adding or updating one means a rebuild and restart. WordPress-style API: actions, filters, `register_post_type`, shortcodes, REST routes, admin pages.                                                                      |
| Themes | Rust crates in wp-content/themes, compiled in. Current phase supports block themes (theme.json, HTML block templates/parts and patterns). Classic-style Rust themes (section 8.3) follow, reactivated by ADR 0014; PHP themes are never loaded. |
| Meaning of "1:1"                   | Same database, same HTTP surface, semantically equal HTML (DOM diff). Not byte-identical.                                                                                                                                                                                                                        |
| Scope | Single-site core first: front end, REST and auth, wp-admin, media, blocks, block themes and the single-site long tail. Classic-style Rust themes follow the editor and media (ADR 0014). Multisite, XML-RPC and WXR import/export are deferred (section 2.4). |
| Licence                            | GPLv2-or-later. WordPress source may be read and translated. WordPress admin assets and Gutenberg bundles are shipped unchanged.                                                                                                                                                                                 |
| Database                           | Same structure as WordPress. wprs creates its own database and is always the only application using it. Existing WordPress databases are never opened. Structured values are stored as JSON, not PHP serialization (section 5.3).                                                                                |
| Outbound calls                     | The server makes **zero** requests to wordpress.org or any of its services (section 6.21).                                                                                                                                                                                                                       |
| Servers                            | One wprs process per site. Multi-server operation is not required.                                                                                                                                                                                                                                               |
| Name                               | WordPress Rust (`wprs`).                                                                                                                                                                                                                                                                                         |
| Reference version                  | The latest stable WordPress release when work starts. Following later releases is deferred.                                                                                                                                                                                                                      |
| Ecosystem                          | Rust equivalents of popular PHP plugins (WooCommerce, ACF, SEO, forms) are deferred until core is complete.                                                                                                                                                                                                      |
| Deployment                         | Runs on site owners' own servers (section 9.7).                                                                                                                                                                                                                                                                  |
| Performance                        | At least 10x requests/second, p50 TTFB under 5 ms on uncached front-end pages, under 100 MB resident memory. Baseline is PHP 8.3 + OPcache, same machine, same data, no page cache on either side.                                                                                                               |

### 2.2 Decisions made by the spec author (challenge these if wrong)

These were not put to the project owner. Each is a default; changing one needs an ADR in `docs/adr/`.

- **Reference version**: on the day work starts, look up the latest stable WordPress release (do not rely on memory) and pin it. On 2026-11-15 that was **7.1.4**, per `https://api.wordpress.org/core/version-check/1.7/`; use a newer one if it exists when work starts. Record the exact version, git tag and `db_version` in `reference/REFERENCE_VERSION`. All parity claims are against that tag only.
- **Reference configuration**: stock WordPress, zero plugins, bundled default themes, PHP 8.3 + OPcache, MySQL 8.0. wprs must also pass on MariaDB 10.6+.
- **Database engines**: MySQL and MariaDB only. No SQLite, no PostgreSQL.
- **Request execution model**: synchronous request handling on a worker thread pool behind an async HTTP front end (section 4.2). Hook callbacks are plain synchronous functions.
- **Content import**: content from an existing WordPress site comes in through a WXR export file only (section 6.19). There is no database migration path.
- **Bundled themes**: the bundled block themes are ported as first-party Rust crates and form the current front-end acceptance set. Classic-style theme ports and their compatibility fixtures are deferred under section 2.4.
- **Core updates**: replaced by releasing a new wprs binary. The WordPress core updater is not ported.

### 2.3 Standing deviations from WordPress

- No PHP plugin or PHP theme loading of any kind. PHP files in an imported `wp-content` are ignored. Must-use plugins and drop-ins (`object-cache.php`, `advanced-cache.php`, `db.php`) have no equivalent.
- Plugin and theme file editors in wp-admin are removed. The wordpress.org plugin and theme installers are removed. Plugins and themes arrive as folders in `wp-content/plugins/` and `wp-content/themes/` followed by a rebuild.
- No requests to wordpress.org. Everything in WordPress that depends on one is removed or made local (section 6.21). Core, plugin, theme and translation auto-update are removed. Language packs are installed by placing files in `wp-content/languages`.
- Translations load from `.mo` files only. WordPress's `.l10n.php` translation files are PHP and are not read.
- `wp-config.php` does not exist. Configuration is `wprs.toml` (section 4.5).
- Structured values in options and meta are stored as JSON instead of PHP serialization (section 5.3).
- Image bytes produced by resizing may differ from GD/Imagick output. Dimensions, filenames and stored metadata must match.
- Response headers `X-Powered-By` and `Server` differ. The `generator` meta tag and feed generator match WordPress so that the DOM diff stays clean.

Every further deviation goes into `docs/DEVIATIONS.md` with: what differs, why, user-visible effect, and the test that pins the new behaviour.

### 2.4 Owner-approved phasing — single-site core first

**Owner decision, 2026-11-16:** defer the following until after the single-site core phase. They remain future work and must not delay the current implementation or its release gates.

| Deferred feature | Scope of the deferral | Core work that remains active |
| --- | --- | --- |
| Multisite | Network/site provisioning and resolution, subdomain/subdirectory networks, domain mapping, cross-blog switching, network-only options/transients, super admins, signup/activation and network admin. | Ordinary single-site users, permissions, options, transients and any site-option aliases used by single-site WordPress. |
| XML-RPC | xmlrpc.php server/method compatibility, legacy remote publishing and XML-RPC-based pingback integration (section 6.17). | REST, feeds, sitemaps, authentication and non-XML-RPC functionality. Trackbacks are not independently removed by this decision. |
| WXR import/export | Product import/export commands, admin flows, attachment migration and PHP-serialized WXR conversion (section 6.19). | Fresh-site installation and ordinary content/media creation. Existing PHP WordPress databases still cannot be opened or migrated directly. |

**Owner decision, 2026-11-18 (ADR 0014):** legacy/classic-style theme compatibility is reactivated as compiled Rust theme crates (section 8.3). It follows the block editor and media work. Existing PHP themes remain permanently unsupported.

This is the complete approved deferral list for this scope update. The block editor, remaining single-site admin, media, security and single-site CLI remain planned; no other suggested feature has been removed.

Keep the detailed deferred sections as requirements for a later phase. Their feature-specific fixtures and exit criteria are excluded from the current phase, while the inventory continues to show them honestly as deferred/unimplemented. Existing cheap regression cases may remain. Do not delete failures, weaken active parity tests or describe an unsupported feature as working. Unsupported/deferred routes must fail explicitly and must not silently act as successful single-site substitutes. Reject attempts to enable multisite before single-site HTTP dispatch can treat them as ordinary sites.

Test-only tooling may still seed the reference with WXR or read PHP serialization for fixture comparison; it is not a shipped importer. Do not advertise WXR as an available migration path until its later implementation passes its acceptance tests. Record progress and future work in TASKS.md and docs/STATUS.md; resume deferred implementation only when the owner asks.

---

### 2.5 Owner-approved implementation priority — usable core first

**Owner decision, 2026-11-16:** prioritize completing a working single-site core
before exhaustive granular helper parity or compatibility coverage. Choose work
by the user-visible core behavior it unlocks, rather than the number of helper
symbols or golden vectors it can mark verified.

The immediate delivery path is: initialize a fresh single-site database with
settings, roles and first-run content; query that content; serve a rendered page;
then extend the working core through the remaining active-scope milestones.
Implement and verify helper behavior as required by those integrated paths.
Do not finish every helper branch, obscure edge case, compatibility adapter or
large differential corpus before moving on to the next core capability.

This changes implementation order, not the final acceptance criteria or the
approved feature scope in section 2.4. Preserve security and data integrity on
implemented paths, verify each integrated slice against the pinned source, and
keep unimplemented behavior and failing parity cases explicit. Broader helper
parity and compatibility remain tracked follow-up work; do not claim them done.
An unfinished subsystem or milestone does not block integration through its
verified paths merely because unrelated helper branches remain incomplete.

## 3. Non-goals

- Improving WordPress's design, schema, markup, URL structure or admin UX.
- Running, parsing or transpiling PHP.
- Sharing a live database with PHP WordPress.
- A hosted service, a page builder, or a headless-only CMS.
- Porting any third-party plugin or theme. Deferred until core is complete. (First-party sample plugins in section 9.6 exist only to prove the SDK.)
- Following WordPress releases after the pinned one. Deferred.

---

## 4. Architecture

### 4.1 Workspace layout

The folder layout mirrors WordPress, so a WordPress developer knows where to look and paths on disk match URLs. It is also one Cargo workspace. Core is split into many crates because a crate is Rust's unit of compilation: a change rebuilds only that crate and its dependants. Crate folders keep the `wprs-` prefix so they never collide with WordPress's own asset folders (`js/`, `css/`, `blocks/`, `images/`, `fonts/`) that sit beside them.

```
wordpress-rust/
  Cargo.toml                 workspace root, and the server binary package
  build.rs                   discovers wp-content/plugins and wp-content/themes (section 9.5)
  src/                       server binary, configuration and request context
    entry_points/            root handlers for index.php, wp-login.php, wp-comments-post.php and wp-links-opml.php
    server/                  server infrastructure
    vectors/                 function-level differential test adapters
    checks/                  state checks and harness tooling
  wprs.toml                  configuration (replaces wp-config.php)
  wp-includes/               core library, as in WordPress
    js/ css/ blocks/ images/ fonts/ ...   static assets, copied unchanged from the reference
    wprs-php/                PHP semantics: Value type, stored-value JSON codec, loose comparison,
                             date()/strtotime, sprintf, PCRE wrapper, string functions with PHP edge cases
    wprs-db/                 connection pool, connection-level $wpdb helpers, schema constants, table prefixing
    wprs-hooks/              actions and filters
    wprs-cache/              object cache, transients
    wprs-options/            options, site options, autoload
    wprs-i18n/               planned: .mo/.po loading, plurals, locale switching, script translations
    wprs-formatting/         wpautop, wptexturize, sanitize_*, esc_*, kses, make_clickable, shortcodes, emoji, smilies
    wprs-html/               HTML API (tag processor, HTML processor)
    wprs-model/              posts, post types, statuses, meta, taxonomies, terms, users, comments, revisions, links, $wpdb API/prepare/query
    wprs-query/              WP_Query, WP_Term_Query, WP_User_Query, WP_Comment_Query, meta/tax/date query SQL builders
                             rewrite rules and request parsing also live in wprs-query; canonical redirects in wprs-theme and wprs-feeds
    wprs-auth/               password hashing, cookies, sessions, nonces, roles, capabilities, application passwords
    wprs-blocks/             block parser, registry, serialisation, core block renderers, supports, bindings, patterns
    wprs-theme/              theme discovery, theme.json, global styles, style engine, template hierarchy,
                             block template rendering, theme runtime
    wprs-scripts/            script/style registries, dependencies, load-scripts.php, script modules, inline data
    wprs-media/              uploads, attachments, image sizes, metadata, srcset
    wprs-http-client/        WP HTTP API equivalent, oEmbed, safe remote requests
    wprs-rest/               REST server, schema validation, all core controllers
    wprs-feeds/              RSS2, Atom, RDF, comment feeds, sitemaps, robots.txt
    wprs-xmlrpc/             XML-RPC server entry point, compiled in the binary
    wprs-cron/               cron API, wp-cron.php and scheduler, compiled in the binary
    wprs-mail/               wp_mail equivalent
    wprs-multisite/          planned: networks, sites, switching, signup
    wprs-sdk/                planned: public plugin and theme API (re-exports, macros, prelude)
    wprs-cli/                WP-CLI equivalent, compiled in the binary
  wp-admin/                  dashboard, as in WordPress
    js/ css/ images/ ...     static assets, copied unchanged from the reference
    wprs-admin/              admin, installation and upgrades
      src/screens/           admin screens and includes, compiled in the binary
      src/entry_points/      installation HTTP entry points, compiled in the binary
      src/wxr/               WXR import and export, compiled in the binary
  wp-content/
    plugins/                 one folder per plugin crate; every folder here is compiled in (section 9.5)
    themes/                  one folder per theme crate; every folder here is compiled in.
                             The ported default themes live here, as they do in WordPress
    uploads/                 media
    languages/               .mo files and script translation JSON
  reference/                 pinned WordPress checkout (read-only, never compiled or served), REFERENCE_VERSION
  harness/                   differential test harness (section 11)
  docs/adr/  docs/DEVIATIONS.md  docs/PARITY.md  docs/STATUS.md
```

An installed site has the same shape as a WordPress install: `wp-includes/`, `wp-admin/`, `wp-content/`, a configuration file, and the server program in place of the `.php` entry points. A prebuilt release ships the binary plus the static asset folders, without the Rust sources.

Within a crate, name source files after the WordPress file they port where one exists (`wp-includes/post.php` becomes `wp-includes/wprs-model/src/post.rs`, `class-wp-query.php` becomes `wprs-query/src/wp_query.rs`), so the reference file for any Rust file is obvious.

`wprs-php` is the foundation. A large share of WordPress behaviour is really PHP behaviour (loose comparison, `empty()`, numeric strings, array ordering, `date()` format characters, `strtotime`, byte-length strings). Put those semantics in one crate, test them against real PHP, and never re-derive them ad hoc elsewhere.

### 4.2 Process and concurrency model

PHP WordPress is share-nothing: every request rebuilds all state. wprs is one long-lived process. This is where the speed comes from and also where most subtle bugs will come from.

- **HTTP front end**: async (tokio + hyper or axum). Handles TLS-less HTTP/1.1 and HTTP/2, static files, request body limits, timeouts.
- **Request execution**: each dynamic request runs to completion on a worker thread from a fixed pool, using a blocking pooled MySQL client. Code inside a request is synchronous. Reason: plugin and theme code must read like WordPress PHP, and hooks that query the database from inside a filter are normal in WordPress. Async hook signatures would destroy that ergonomics.
- **Boot state** (immutable after start, shared by `Arc`): registered plugins, base hook table, post type and taxonomy registrations made at boot, block registry, script registry, compiled rewrite rules, parsed theme.json, loaded translations.
- **Request state** (`Ctx`, one per request, never shared): everything that is a PHP global in WordPress. This includes the main query, current post, current user, current blog, locale, the output buffers, enqueued scripts and styles, and the hook overlay.

`Ctx` is passed explicitly as `&mut Ctx`. There are no mutable global variables, no thread-locals holding request data, and no `static mut`. This is a hard rule: it is the only thing preventing data leaking between users.

**Per-request registration.** WordPress registers post types, taxonomies, blocks and scripts on the `init` hook on every request, and plugins may do so conditionally. wprs runs registration once at boot against a synthetic boot context, and freezes the result. Anything registered or unregistered during a request goes into a copy-on-write overlay on `Ctx` and vanishes when the request ends. Per-site differences in multisite (active plugins, active theme) are handled by keeping one frozen boot state per distinct (active plugin set, active theme) combination, built lazily and cached.

### 4.3 Request lifecycle

Mirror the WordPress load order, because hook firing order is observable behaviour:

1. Parse request, resolve the configured single site and load `Ctx`. Multisite resolution is deferred under section 2.4.
2. Fire the equivalents of `muplugins_loaded`, `plugins_loaded`, `setup_theme`, `after_setup_theme`, `init`, `wp_loaded` (as overlay no-ops when nothing changes versus boot state, but the hooks still fire for callbacks that want them).
3. Dispatch by entry point (deferred entries in section 2.4 remain explicitly unsupported): front-end main query, `wp-login.php`, `wp-admin/*`, `admin-ajax.php`, `admin-post.php`, REST, XML-RPC, `wp-cron.php`, `wp-comments-post.php`, `wp-trackback.php`, `wp-signup.php`, `wp-activate.php`, `wp-links-opml.php`, feeds, sitemaps, `robots.txt`, favicon.
4. Front end: `parse_request` → `send_headers` → `query_posts` → `handle_404` → `wp` → `template_redirect` (canonical redirect lives here) → `template_include` → render → `shutdown`.

Every action and filter that WordPress fires in these paths must fire in wprs, with the same name, in the same order, with equivalent arguments.

### 4.4 Entry points and URLs

All WordPress URLs keep working, including the `.php` ones. `/wp-login.php`, `/wp-admin/edit.php?post_type=page`, `/wp-admin/admin-ajax.php`, `/xmlrpc.php`, `/wp-json/…`, `/?rest_route=/…`, `/index.php/…` path-info permalinks, `/wp-admin/load-scripts.php` and `/wp-admin/load-styles.php`. These are routes in the Rust server, not files.

Static assets under `/wp-includes/` and `/wp-admin/` are served from the `js/`, `css/`, `images/` and other asset folders inside `wp-includes/` and `wp-admin/` on disk, copied unmodified from the reference checkout, with the same `ver=` query strings. `/wp-content/uploads/` is served from the uploads directory on disk. `/wp-content/themes/<slug>/…` and `/wp-content/plugins/<slug>/…` serve the static assets of compiled-in themes and plugins, so asset URLs look like WordPress's. Never serve source files (`.rs`, `Cargo.toml`, or stray `.php` from an imported site) from any of these paths.

### 4.5 Configuration

Runtime configuration lives in `wprs.toml`. A fresh install is configured by the setup screens (the equivalent of `setup-config.php` and `install.php`), which write `wprs.toml` and create the tables.

Keys and salts are generated locally from the operating system's secure random source. WordPress's setup fetches them from a wordpress.org API; wprs does not.

`wprs.toml` must have an equivalent for each of these WordPress constants: database credentials, charset and collate, table prefix, all eight keys and salts, `WP_HOME`, `WP_SITEURL`, `WP_DEBUG*`, `WP_CONTENT_DIR/URL`, `UPLOADS`, `FORCE_SSL_ADMIN`, cookie constants, `DISALLOW_*`, `WP_POST_REVISIONS`, `AUTOSAVE_INTERVAL`, `EMPTY_TRASH_DAYS`, `WP_MEMORY_LIMIT` (ignored, accepted), cron constants, and reserved multisite constants. Accepting a reserved constant is not support for enabling multisite during the current phase (section 2.4).

Salts stored in the database (`auth_salt` and similar options) are read as WordPress reads them.

---

## 5. Database contract

### 5.1 Schema

Use the WordPress schema exactly as created by the pinned version: the single-site tables (`posts`, `postmeta`, `terms`, `term_taxonomy`, `term_relationships`, `termmeta`, `comments`, `commentmeta`, `users`, `usermeta`, `options`, `links`) and the multisite tables (`blogs`, `blogmeta`, `site`, `sitemeta`, `signups`, `registration_log`), all with the configured prefix. The current fresh installer and schema acceptance cover the single-site set; network tables and additional blog schemas belong to the deferred multisite phase (section 2.4).

wprs **never** creates, alters, drops or re-indexes a core table, and never changes a column's meaning. Rust plugins may create their own prefixed tables, as PHP plugins do.

wprs creates the schema itself on a fresh install, with DDL equal to the pinned version's `wp-admin/includes/schema.php` and the same default options, roles and first-run content.

The `db_version` option is set to the pinned version's value. A separate `wprs_db_version` option marks databases created by wprs. At start, wprs refuses to serve a database that lacks it, with a message saying that databases made by PHP WordPress are not supported. WXR export/import will be the later content-transfer path; it must not be advertised as currently available while section 2.4 defers it. WordPress's upgrade routines from older schema versions are not ported.

### 5.2 Connection behaviour

Replicate what `wpdb` does on connect, because it changes query results: `SET NAMES` with the configured charset and collation, and the `sql_mode` adjustment that removes strict and no-zero-date modes. Target MySQL 8.0+ and MariaDB 10.6+.

**Zero dates.** WordPress stores `0000-00-00 00:00:00` in date columns (drafts, for example). Rust date types reject this value. Date columns must be read into a type that represents the zero date, and written back as the zero date.

**Charset.** `utf8mb4` throughout. Invalid UTF-8 arriving in a request is handled as WordPress handles it (`wp_check_invalid_utf8`) and never causes a panic.

### 5.3 Stored formats

The table structure is WordPress's. The values inside it are too, with one deliberate change.

- **Structured values are JSON.** WordPress stores arrays and objects in `options.option_value` and all `*meta.meta_value` columns as PHP-serialized text. wprs stores them as JSON text in the same columns. Column types do not change. Reasons: there is no PHP in the system, JSON is readable and queryable with MySQL's JSON functions, and no existing database has to be opened.
  - Scalars are stored exactly as WordPress stores them: strings as-is, integers and floats as their decimal text, `true` as `1`, `false` as the empty string. This keeps `meta_value` comparisons, `meta_query` SQL and `ORDER BY meta_value` behaving as in WordPress.
  - Arrays and objects are stored as JSON. A PHP list (keys 0..n-1 in order) is a JSON array. Any other PHP array is a JSON object with key order preserved; the decoder must keep insertion order and must restore integer-like keys as integers, as PHP does. The dynamic `Value` type in `wprs-php` is the in-memory form.
  - Reading mirrors `maybe_unserialize`: a stored value is decoded only if it begins with `{`, `[` or `"` and is one complete valid JSON document; otherwise it is the plain string. Writing mirrors `maybe_serialize`, including its guard: a plain string that the reader would decode is stored JSON-encoded as a JSON string, so that it comes back as the same string. This replaces WordPress's double-serialization quirk and must be covered by round-trip property tests.
  - Typed core values (attachment metadata, roles, cron, widgets, theme mods, rewrite rules, session tokens) have Rust structs with a fixed JSON shape documented next to the struct, mirroring the PHP array shape key for key.
  - A reader for PHP's serialization format is allowed only outside normal server paths: the test harness (to compare against the reference) and the future WXR importer (deferred by section 2.4). It only reads. It never instantiates objects; a serialized object becomes a plain map with a recorded class name.
  - Places where WordPress pattern-matches serialized text in SQL (for example the `LIKE '%"administrator"%'` capability search in `WP_User_Query` role queries) are re-expressed against the JSON form with equal results. List each such place in `docs/DEVIATIONS.md`.
- **Options autoload** values, including the newer `on`, `off`, `auto`, `auto-on`, `auto-off` alongside legacy `yes` and `no`.
- **Password hashes**: the schemes the pinned version writes for user passwords and for application passwords and keys. Read them from the reference `wp-includes/pluggable.php` and `class-wp-application-passwords.php`; do not rely on memory. Verification of older legacy formats (MD5, phpass) is not needed, since no existing user table is ever opened.
- **Sessions**: `session_tokens` usermeta. **Auth cookies**: same names, same HMAC construction, same expiry rules and flags.
- **Nonces**: same tick algorithm, lifetime and action binding. The admin JavaScript depends on the refresh behaviour.
- **Cron**: the `cron` option array layout.
- **Transients**: `_transient_*` and `_transient_timeout_*` rows, and site transients.
- **Rewrite rules**: the `rewrite_rules` option. Rules are PCRE patterns. Rust's `regex` crate does not support the full PCRE syntax that core and stored rules use; use a PCRE2 binding or `fancy-regex`, behind the `wprs-php` PCRE wrapper, and test for identical match results and capture numbering.
- **Roles**: the `{prefix}user_roles` option and `{prefix}capabilities` usermeta.
- **Widgets, sidebars, nav menus, theme mods, Customizer changesets, global styles, templates and template parts** (`wp_template`, `wp_template_part`, `wp_global_styles`, `wp_navigation`, `wp_block`, `wp_font_family`, `wp_font_face` post types).
- **Attachment metadata**: `_wp_attached_file`, `_wp_attachment_metadata`, `_wp_attachment_image_alt`.

### 5.4 Plugin and theme state

Use the WordPress options as they are: `active_plugins` (and `active_sitewide_plugins` in multisite) holds plugin identifiers of the form `<folder>/<folder>`, `template` and `stylesheet` hold theme folder slugs. At start, entries with no compiled-in match (a plugin or theme folder was removed before the last build) are dropped with a logged notice, and a missing active theme falls back to the default bundled theme, as WordPress does for a missing theme.

Any state WordPress has no place for goes in options prefixed `wprs_`.

### 5.5 Caching

wprs is the only writer to its database, so the object cache is process-wide and lives for the life of the process, with precise invalidation on every write path following WordPress's own `clean_*_cache` call sites. A missed invalidation is a correctness bug that PHP WordPress would never show, because PHP rebuilds everything per request. Every write-path test therefore re-reads through the cache after the write and compares with a fresh uncached read.

Rows changed behind the server's back (a manual SQL edit, a restored backup) are not seen until `wprs cache flush` or a restart. Document this for operators.

One wprs process per site is the only supported arrangement. Keep the cache behind a trait so that a shared implementation for several servers could be added later, but build nothing for it now. wprs takes a database-level lock at start and refuses to run if another wprs process already holds it for the same database and table prefix.

Write paths still use the same concurrency-safe statements WordPress uses (for example the insert-or-update form for options), because requests run in parallel on many threads.

---

## 6. Core subsystems

For each subsystem: the reference files to port from, and the points most likely to be got wrong. Reference paths are relative to `reference/wordpress/`.

### 6.1 Hooks — `wp-includes/plugin.php`, `class-wp-hook.php`

Priorities, insertion order within a priority, `accepted_args`, `remove_*` during iteration, nested and recursive `do_action` on the same hook, the `all` hook, `current_filter`, `doing_filter`, `did_action`, `has_filter`, `apply_filters_ref_array`, `apply_filters_deprecated`. WordPress's own default hooks (`wp-includes/default-filters.php`, `wp-admin/includes/admin-filters.php`) must be registered identically: core behaviour such as `the_content` formatting is implemented through them and callers remove and re-add them.

Hook names are identical to WordPress, including dynamic names (`save_post_{type}`, `option_{name}`, `manage_{screen}_columns`). See section 9.2 for typing.

A hook with no callbacks must cost no more than one hash lookup or a pre-resolved slot check.

### 6.2 Options and cache — `option.php`, `cache.php`, `class-wp-object-cache.php`

Autoload preloading, the `notoptions` negative cache, `pre_option_*`/`default_option_*`/`option_*` filters, default-value semantics, the "value unchanged, skip the write" comparison (which is a PHP loose-ish comparison on serialized forms), `alloptions` race handling, cache groups, global groups and `switch_to_blog` interaction.

### 6.3 Data model — `post.php`, `class-wp-post.php`, `taxonomy.php`, `user.php`, `comment.php`, `meta.php`, `revision.php`

`wp_insert_post` is the heart of the write path: field defaults, sanitisation per field and context, slug uniqueness (`wp_unique_post_slug`), status transitions and the full sequence of transition hooks, GUID, date and GMT date handling, post parents, term assignment, sticky posts, trashing and untrashing meta, revisions and autosaves, `wp_slash`/`wp_unslash` expectations. Term counts, term splitting leftovers, shared terms. Comment approval rules, disallowed keys, flood checks, threading, `comment_count`. User creation, `user_nicename` uniqueness, `user_activation_key`, spam and deleted flags in multisite.

Meta: the multiple-values-per-key model, `single` semantics, `add_metadata` unique flag, registered meta with types, defaults, sanitise and auth callbacks, protected meta keys.

### 6.4 Queries — `class-wp-query.php`, `class-wp-meta-query.php`, `class-wp-tax-query.php`, `class-wp-date-query.php`, `class-wp-term-query.php`, `class-wp-user-query.php`, `class-wp-comment-query.php`

Port the SQL builders faithfully. The acceptance test is that for the same query vars, wprs returns the same rows in the same order as WordPress on the same data. Identical SQL text is the easiest way to guarantee that and is the default expectation; any divergence in generated SQL needs a comment explaining why results cannot differ.

Cover every public query var, all conditional flags (`is_single`, `is_archive`, and the rest), pagination and `found_posts`, sticky post injection, `posts_*` SQL filters (`posts_where`, `posts_join`, `posts_clauses`, `posts_request`, `posts_pre_query`, `the_posts`), `pre_get_posts`, split queries and cache priming, search term parsing and stopwords, `orderby` in all forms, `fields` modes, and `suppress_filters`.

### 6.5 Rewrite and canonical — `class-wp-rewrite.php`, `class-wp.php`, `rewrite.php`, `canonical.php`, `link-template.php`

Rule generation for every permalink structure and tag, endpoints, feeds, pagination, attachments, post type and taxonomy rewrites, verbose page rules. `WP::parse_request` matching. `redirect_canonical` in full; it is long, irregular, and directly visible as redirect behaviour. Old-slug and old-date redirects. `redirect_guess_404_permalink`. All `get_permalink`-family functions and their filters.

### 6.6 Formatting and sanitisation — `formatting.php`, `kses.php`, `shortcodes.php`

Highest density of edge cases in the codebase. Pure functions, so they are verified by golden vectors (section 11.3), not by reasoning. Priority list: `wpautop`, `wptexturize`, `wp_kses` and its allowed-HTML tables and CSS property filter, `sanitize_title` with `remove_accents`, `sanitize_file_name`, `sanitize_text_field`, `esc_html`/`esc_attr`/`esc_url`/`esc_js`/`esc_textarea`, `wp_trim_words`, `wp_trim_excerpt`, `make_clickable`, `convert_smilies`, `wp_staticize_emoji`, `balanceTags`, `wp_strip_all_tags`, `sanitize_email`, `is_email`, `wp_check_invalid_utf8`, `shortcode_parse_atts`, `do_shortcode` and its handling of shortcodes inside HTML attributes, `get_the_excerpt`, `wp_filter_content_tags` (lazy loading, `srcset`, `sizes`, dimensions, `fetchpriority`).

**Unknown shortcodes** (left by removed PHP plugins) are output verbatim, as WordPress does for unregistered shortcodes.

### 6.7 HTML API — `wp-includes/html-api/`

Port `WP_HTML_Tag_Processor` and `WP_HTML_Processor`. Core block rendering, block supports, the Interactivity API and content filtering depend on their exact tolerance of malformed HTML. Do not substitute a general HTML5 parser crate unless differential tests show identical output on the fuzz corpus.

### 6.8 Blocks — `blocks.php`, `class-wp-block*.php`, `class-wp-block-parser*.php`, `wp-includes/blocks/`, `block-supports/`, `block-patterns.php`, `block-bindings/`, `interactivity-api/`, `style-engine/`

Parser (must match the reference parser's output tree, including freeform blocks and malformed comment delimiters), `serialize_blocks`, registry from `block.json`, context propagation, `render_block` and its filters, block hooks (auto-inserted blocks), block supports (generated classes and inline styles), layout support and its generated container classes, duotone, block bindings and sources, pattern registration and synced patterns, block style variations, the style engine, and server-side processing of Interactivity API directives.

Every core block with a PHP render callback needs a Rust renderer: at least navigation, query and its post-template family, post-_ blocks, site-_ blocks, comments family, template-part, pattern, latest-posts, latest-comments, archives, categories, tag-cloud, calendar, search, rss, page-list, image, gallery, cover, file, button, heading, list, footnotes, shortcode, widget-group, legacy-widget, block (reusable), home-link, loginout, avatar, read-more, term-description, query-title, query-pagination family, table of contents if present in the pinned version. Enumerate from `wp-includes/blocks/` at the pinned tag; that directory, not this list, is authoritative.

**Unknown dynamic blocks** (from removed PHP plugins) render their saved inner HTML, as WordPress does when the block type is not registered on the server.

### 6.9 Themes and global styles — `theme.php`, `class-wp-theme.php`, `class-wp-theme-json*.php`, `global-styles-and-settings.php`, `block-template*.php`, `template.php`, `template-loader.php`, `theme-templates.php`

Current phase: block themes and their shared core dependencies. Classic-style theme compatibility paths below are later work under section 2.4.

Theme discovery and headers, child themes, `theme.json` parsing, schema migration between versions, merging of core, theme and user origins, CSS custom property and preset generation, per-block and per-element style output, style variations, font library and `@font-face` output, template hierarchy resolution for both classic-style and block-style themes, database templates overriding file templates, template parts, `wp_head`/`wp_footer` output order, body classes, post classes, title tag, admin bar.

The generated global stylesheet is long and order-sensitive. It is compared as parsed CSS (rule order preserved, whitespace ignored).

### 6.10 Scripts and styles — `class-wp-scripts.php`, `class-wp-styles.php`, `class-wp-dependencies.php`, `script-loader.php`, `script-modules.php`

Registry of every core handle with its dependencies, versions, in-footer flag, strategy (`defer`/`async`), inline before/after data, localisation objects, script translations (`wp_set_script_translations` and the JSON files), `load-scripts.php`/`load-styles.php` concatenation, RTL and `.min` variants, script modules and import maps. The block editor will not boot unless inline bootstrap data, preloaded REST responses and editor settings match what WordPress emits.

Do not hand-copy the core handle table. WordPress keeps handle dependencies and versions in `assets/*.php` manifests. A harness script runs once on the reference install, dumps the complete registered script, style and script-module tables to JSON, and that JSON is committed and compiled into `wprs-scripts`. The product build reads the JSON, never the PHP.

### 6.11 Auth and capabilities — `pluggable.php`, `capabilities.php`, `class-wp-roles.php`, `class-wp-user.php`, `class-wp-session-tokens.php`, `class-wp-application-passwords.php`, `wp-login.php`

`map_meta_cap` in full (every meta capability, post type capability mapping, multisite super admin rules, `user_has_cap` filter). Login, logout, lost password, reset, registration, interim login, reauth, `wp_safe_redirect` allowed hosts, login error messages (which deliberately leak or hide information; match them), `authenticate` filter chain order, application passwords over Basic auth, cookie paths for admin versus site, `SameSite`/`Secure`/`HttpOnly` flags.

### 6.12 Internationalisation — `l10n.php`, `pomo/`, `class-wp-locale*.php`, `l10n/`

Load `.mo` files from `wp-content/languages`, and from each plugin's and theme's `languages/` folder. `.l10n.php` files are ignored. Plural-form expression evaluation, context (`_x`), locale switching, user locale, just-in-time text domain loading, date and number localisation (`date_i18n`/`wp_date`, `number_format_i18n`), RTL.

`wprs-php` must implement PHP `date()` format characters, `strtotime` for the inputs WordPress passes it, `mktime`/`gmdate`, and timezone handling with `timezone_string` and legacy `gmt_offset`.

### 6.13 Media — `media.php`, `wp-admin/includes/image.php`, `file.php`, `class-wp-image-editor*.php`

Upload handling and MIME/extension verification, unique filenames, year/month folders, intermediate size generation with the same size names, dimensions and crop decisions, big-image scaling threshold and `-scaled` suffix, EXIF orientation rotation, metadata arrays, `srcset`/`sizes` calculation, image editing in admin (crop, rotate, flip, restore), PDF thumbnails if the reference has them enabled, audio and video metadata, attachment pages, deletion of all derived files. Filenames and dimensions must match exactly; pixel data need not.

### 6.14 REST API — `rest-api.php`, `rest-api/`

Server, routing, namespaces and index, argument validation and sanitisation from JSON Schema (`rest_validate_value_from_schema` and friends are exacting), `_fields`, `_embed`, `_envelope`, `_method`, `context`, pagination headers, link headers, CORS, nonce and cookie auth, application passwords, batch endpoint, `OPTIONS` schema output, error shape and status codes.

Every core controller at the pinned version, enumerated from `wp-includes/rest-api/endpoints/`. Do not work from a remembered list. Verification is JSON deep-equality of responses, and equality of database state after writes.

### 6.15 Feeds, sitemaps, robots — `feed*.php`, `sitemaps/`

RSS 2.0, Atom, RDF, RSS 0.92, comment feeds, per-term and per-author feeds, conditional GET (`Last-Modified`, `ETag`, 304). Core XML sitemaps with index, providers, pagination and stylesheet. `robots.txt` and the `blog_public` option.

### 6.16 Cron, mail, HTTP client

Cron: schedules, single and recurring events, `spawn_cron` loopback semantics, `DISABLE_WP_CRON`, `ALTERNATE_WP_CRON`, `wp-cron.php` endpoint. An in-process scheduler replaces the loopback HTTP request by default, so events run on time without site traffic. The stored `cron` option stays authoritative and the `wp-cron.php` URL still works for external triggers.

Mail: `wp_mail` with all its filters and header parsing, sent by SMTP or a local sendmail binary per configuration. Every core notification email with the reference's subject and body text.

HTTP client: `wp_remote_*` equivalents, `wp_safe_remote_*` with the same host and port restrictions and redirect re-validation (section 10), proxy constants, oEmbed discovery and provider list, oEmbed cache posts, the site's own oEmbed provider endpoint and embed template.

### 6.17 XML-RPC, trackbacks, pingbacks — `class-wp-xmlrpc-server.php`, `class-IXR.php`, `wp-trackback.php`

XML-RPC and XML-RPC-based pingbacks are deferred under section 2.4. The XML-RPC requirements below describe later work; unrelated REST, XML feeds/sitemaps and trackback scope are unchanged.

All `wp.*`, `metaWeblog.*`, `blogger.*`, `mt.*`, `pingback.*`, `system.*` methods. Enabled and disabled states as in WordPress.

### 6.18 Multisite — `ms-*.php`, `class-wp-network*.php`, `class-wp-site*.php`, `wp-admin/network/`

Deferred by the owner on 2026-11-16 (section 2.4). Do not implement or expand multisite environments during the current single-site core phase. The requirements below are retained for later.

Subdomain and subdirectory installs, site resolution (the `ms-settings.php` logic), domain mapping fields, `switch_to_blog` with correct cache and table-prefix switching inside one request, network options, network-activated Rust plugins, super admins, signup and activation, per-site upload paths, network admin screens, site and user limits, `ms-files` legacy handling.

### 6.19 Import and export — `wp-admin/includes/export.php`, the WordPress Importer's WXR behaviour

Deferred by the owner on 2026-11-16 (section 2.4). The following is the later product import/export contract; current installation creates fresh single-site databases.

WXR import is the only way content from an existing WordPress site enters wprs. The importer is a plugin in WordPress; here it is built in, with author mapping and attachment fetching. Meta values in a WXR file that are PHP-serialized are converted to the JSON stored form on import (section 5.3). Imported users get no password and must use the reset flow.

WXR export produces a file that the WordPress Importer accepts, so content can also leave. On export, structured meta values are written PHP-serialized, which is what that importer expects. A WXR file exported by the reference and imported into wprs, then exported again, must describe the same content.

### 6.20 CLI — `wprs`

Mirror WP-CLI's command names and output formats for the commonly scripted set: `core`, `db`, `option`, `post`, `term`, `user`, `comment`, `menu`, `media`, `rewrite`, `cron`, `transient`, `cache`, `site`, `theme`, `plugin` (list/activate/deactivate), `search-replace` (serialization-safe), `export`, `import`. `eval` is not available. Plus wprs-only: `build`, `restart`, `new`, `doctor`, `bench`, `parity`.

### 6.21 No calls to wordpress.org

The server never contacts wordpress.org, api.wordpress.org, downloads.wordpress.org, s.w.org, or any other service operated for WordPress. Enforce it: the HTTP client refuses those hosts outright, and a harness test runs the whole suite with outbound traffic logged and fails on any such request.

What this removes or changes, each of which is a recorded deviation:

| WordPress feature                                                              | wprs behaviour                                                                           |
| ------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------- |
| Core, plugin, theme and translation update checks; Updates screen              | Removed. The Updates screen shows the running wprs version only.                         |
| Plugin and theme directory browsing and install                                | Removed.                                                                                 |
| Language pack download when a site language is chosen                          | Removed. Languages offered are those with `.mo` files present in `wp-content/languages`. |
| Block directory (install blocks from the editor)                               | Removed. The REST routes exist and return empty results.                                 |
| Pattern directory (remote patterns)                                            | Removed. Only core, theme and plugin patterns registered locally.                        |
| Font Library default collection list                                           | Removed. Uploading fonts still works.                                                    |
| Dashboard "Events and News" widget; browser and PHP version nags               | Removed.                                                                                 |
| Credits and About pages that fetch data                                        | Static content, or removed.                                                              |
| Secret key generation service                                                  | Local generation (section 4.5).                                                          |
| Importer attachment fetching, oEmbed, pingbacks, `wp_remote_*` used by plugins | Kept. These contact other sites, not wordpress.org.                                      |

Browser-side references are a separate matter: WordPress front-end markup points visitors' browsers at `s.w.org` for emoji images, and at Gravatar for avatars. Default: emoji images are served from the local copy under `wp-includes/images/` instead; Gravatar stays, because it is a user-facing feature with a setting to turn it off. Both are deviations visible in the DOM diff and go in the normalisation list with their justification.

The reference install in the harness is configured with the matching features disabled (external HTTP blocked, remote patterns off) so that differential tests compare like with like.

---

## 7. wp-admin

### 7.1 Approach

Ship WordPress's admin CSS, JavaScript, images and the Gutenberg bundles unchanged from the pinned release. Rust renders the same HTML the PHP admin renders: same element structure, ids, classes, form field names, hidden nonce fields and inline script data. The JavaScript is the specification for the markup: if a screen's script cannot find its elements or data, the screen is broken.

### 7.2 Screens

Every screen in `wp-admin/` and `wp-admin/network/` and `wp-admin/user/` at the pinned version, minus the removals in section 2.3. Enumerate from the reference directory and track each in `docs/PARITY.md`. Includes: dashboard and its widgets, posts/pages/custom post type lists with quick edit and bulk edit, the block editor, the site editor, the classic editor screen (TinyMCE assets ship too), media library (grid and list) and media modal, comments, appearance (themes, Customizer, widgets, menus, background, header), plugins (list of compiled-in Rust plugins with activate/deactivate), users and profile, tools (import, export, site health, privacy export and erasure), all settings pages, updates page (reduced), about pages, install and setup screens, network admin.

Shared machinery to build first: admin menu and submenu with capability checks and plugin-added pages, `WP_Screen`, screen options and help tabs, `WP_List_Table` and every subclass, admin notices, settings API (`register_setting`, sections, fields, `options.php` handler), meta boxes (and their bridge into the block editor), `admin-ajax.php` with every core action (`wp-admin/includes/ajax-actions.php`), `admin-post.php`, Heartbeat (post locks, auth check, nonce refresh), pointers, user settings cookie, colour schemes, admin bar.

### 7.3 Block editor bootstrap

`post.php`/`post-new.php`/`site-editor.php` must emit the same editor settings object, preloaded REST responses, block type definitions, block categories, pattern data, style and script handles, iframe assets, and nonce middleware configuration as the reference. Compare the inline bootstrap data against the reference as parsed JSON.

### 7.4 Plugin and theme screens under the compiled-in model

The Plugins screen lists compiled-in plugins, with header data from crate metadata, and activates or deactivates them at runtime with no restart. The Themes screen does the same for compiled-in themes, with screenshot, live preview and activation.

Both screens also scan `wp-content/plugins/` and `wp-content/themes/` on disk and show folders that are present but not in the running binary, or newer than it, as "needs rebuild". If a Rust toolchain is available on the server and file modifications are allowed, a "Rebuild and restart" button runs the build of section 9.5 and shows its output. Otherwise the screen shows the command to run.

---

## 8. Themes

### 8.1 Model

A theme is a folder in `wp-content/themes/` containing a Rust crate. It is the Rust equivalent of a WordPress theme folder, file for file where the file is not PHP:

| WordPress theme                                                                             | wprs theme                                                                                            |
| ------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| `style.css` header (name, version, author, `Template:` for child themes, text domain, tags) | Same `style.css` with the same header. It stays the source of theme metadata and the main stylesheet. |
| `functions.php`                                                                             | `src/lib.rs`: the `setup` function                                                                    |
| `index.php`, `single.php`, `header.php`, … (classic)                                        | Rust template functions (section 8.3)                                                                 |
| `theme.json`, `styles/*.json`                                                               | Same files, unchanged                                                                                 |
| `templates/*.html`, `parts/*.html` (block)                                                  | Same files, unchanged                                                                                 |
| `patterns/*.php`                                                                            | Rust pattern functions (section 8.2)                                                                  |
| `assets/`, `screenshot.png`, `languages/`                                                   | Same files, unchanged                                                                                 |

A theme may be classic-style, block-style, or hybrid, as in WordPress. Child themes work as in WordPress: a child crate names its parent, and templates, parts, `theme.json` and assets resolve child first, then parent.

Porting an existing WordPress theme means: copy the non-PHP files unchanged, and rewrite the PHP files in Rust. No tool reads the PHP.

The default themes bundled with the pinned WordPress release are ported as first-party themes. Each must pass the full front-end DOM diff against its PHP original running on the reference install. That is the acceptance test for the whole theme system.

### 8.2 Block-style themes

`theme.json`, style variations, HTML block templates, template parts, the Site Editor, user customisations saved to the database (`wp_template`, `wp_template_part`, `wp_global_styles`) and the resolution order between file and database versions all behave as in WordPress.

Patterns are Rust functions carrying the same metadata as a WordPress pattern file header, and returning block markup:

```rust
#[pattern(
    title = "Hero",
    slug = "example/hero",
    categories = ["banner"],
    keywords = ["intro"],
    block_types = ["core/template-part/header"],
    inserter = true
)]
fn hero(cx: &mut Ctx) -> String {
    format!(
        r#"<!-- wp:cover {{"url":"{img}","dimRatio":40}} -->
<div class="wp-block-cover">…<h1>{title}</h1>…</div>
<!-- /wp:cover -->"#,
        img = esc_url(&get_theme_file_uri(cx, "assets/images/hero.webp")),
        title = esc_html__(cx, "Welcome", "example"),
    )
}
```

A pattern with no dynamic parts may instead be a plain `.html` file in `patterns/` with its metadata in a leading HTML comment.

### 8.3 Classic-style themes

Deferred by the owner on 2026-11-16 and reactivated on 2026-11-18 as compiled Rust crates (ADR 0014). Scheduled after the block editor and media work.

A classic-style theme reads like a classic PHP theme. It has a `setup` function (the `functions.php` equivalent) and template functions registered under template hierarchy names (`index`, `single`, `single-{post_type}`, `page`, `archive`, `category-{slug}`, `404`, `search`, `header`, `footer`, `sidebar`, `comments`, named template parts, custom page templates). The hierarchy resolves a request to the most specific registered template exactly as `template-loader.php` does for files.

Templates write to the request output buffer and call template tags. Provide an HTML macro for markup with escaping by default, plus raw functions for those who prefer them. Sketch (shape, not final API):

```rust
use wprs_sdk::prelude::*;

#[theme(name = "Example", version = "1.0.0", text_domain = "example")]
pub struct Example;

impl Theme for Example {
    fn setup(&self, cx: &mut Ctx) {
        add_theme_support(cx, "title-tag");
        add_theme_support(cx, "post-thumbnails");
        register_nav_menus(cx, &[("primary", __("Primary menu", "example"))]);
        add_action(cx, "wp_enqueue_scripts", 10, |cx| {
            wp_enqueue_style(cx, "example", get_stylesheet_uri(cx), &[], Some("1.0.0"));
        });
    }
}

#[template("single")]
fn single(cx: &mut Ctx) {
    get_header(cx, None);
    while have_posts(cx) {
        the_post(cx);
        html!(cx,
            <article id={ format!("post-{}", get_the_id(cx)) } class={ post_class(cx, "") }>
                <h1>{ the_title(cx) }</h1>
                <div class="entry">{ raw(the_content(cx)) }</div>
            </article>
        );
        comments_template(cx);
    }
    get_footer(cx, None);
}
```

All classic template tags and conditional tags exist with their WordPress names (snake*case as in PHP) and semantics, including the `get*`/`the\_` pairs and their filters. Classic widgets, sidebars, nav menu walkers and the comment walker are available to themes.

The guiding test for the theme API: a developer holding a PHP theme file in one window should be able to write the Rust version in the other window line by line, changing syntax but not structure.

---

## 9. Plugin and theme SDK (`wprs-sdk`)

### 9.1 Principles

- A WordPress developer should recognise the API on sight. Keep WordPress function names. Keep argument order. Replace PHP globals with the `cx: &mut Ctx` first argument.
- The documentation for each SDK function links to the WordPress function it mirrors and states any difference.
- Core is built on the same public SDK that plugins use, wherever WordPress core itself uses its public API. If core needs a private back door for something WordPress does through public hooks, the SDK is incomplete.

### 9.2 Hook typing

PHP hooks are untyped. Rust needs types. Design:

- A **hook catalogue** in `wprs-hooks` declares every core hook: name (or name pattern for dynamic hooks), argument types, and for filters the value type. Generated documentation lists them all.
- Typed registration is the default: `add_filter(cx, hooks::THE_CONTENT, 10, |cx, content: String| -> String { … })`. A wrong signature is a compile error.
- String-named registration exists for hooks defined by plugins and for dynamic names, using a PHP-like dynamic `Value` (null, bool, int, float, byte string, ordered array, opaque object). Plugins can declare their own typed hooks with a macro so other plugins can depend on them.
- Priority, `accepted_args` semantics (callbacks may take fewer arguments), and removal by handle work as in WordPress. Since Rust closures have no identity, `add_*` returns a handle, and callbacks registered from named functions can also be removed by function path.

### 9.3 Surface

Everything a WordPress plugin commonly touches: hooks; options and transients; object cache; post types, taxonomies, statuses; posts, terms, users, comments and all meta CRUD; the query classes; `wpdb` equivalent with `prepare`, `get_results`, `insert`, `update`, `delete`, and custom table creation with a `dbDelta` equivalent; shortcodes; blocks (register from `block.json` plus a Rust render callback); block bindings sources, patterns and styles; REST routes and fields; rewrite rules, tags and endpoints; admin menus, settings API, meta boxes, list table columns, dashboard widgets, notices, admin-ajax actions; scripts and styles; cron; HTTP client; mail; capabilities and roles; i18n; widgets; Customizer settings and controls; filesystem and uploads; CLI subcommands; activation, deactivation and uninstall hooks.

### 9.4 Plugin shape

```rust
use wprs_sdk::prelude::*;

#[plugin(name = "Reading Time", version = "1.0.0", text_domain = "reading-time")]
pub struct ReadingTime;

impl Plugin for ReadingTime {
    fn activate(&self, cx: &mut Ctx) { add_option(cx, "reading_time_wpm", 200); }

    fn load(&self, cx: &mut Ctx) {
        add_filter(cx, hooks::THE_CONTENT, 20, |cx, content: String| {
            if !is_singular(cx, "post") { return content; }
            let wpm: u32 = get_option(cx, "reading_time_wpm").unwrap_or(200);
            let minutes = (str_word_count(&wp_strip_all_tags(&content)) as u32).div_ceil(wpm);
            format!("<p class=\"reading-time\">{}</p>{}",
                esc_html(&sprintf(&_n("%d minute read", "%d minutes read", minutes, "reading-time"), minutes)),
                content)
        });
    }
}
```

### 9.5 Build and distribution

Installing a plugin or theme is: put its folder in `wp-content/plugins/` or `wp-content/themes/`, rebuild, restart. Nothing else. No manifest to edit, no registration line to add.

- The root `build.rs` scans `wp-content/plugins/*/Cargo.toml` and `wp-content/themes/*/Cargo.toml`, adds each as a dependency, and generates the registration code. Removing a folder removes the plugin at the next build.
- `wprs build` wraps `cargo build --release` and reports errors per plugin. A plugin that fails to compile fails the build with a message naming the plugin; the running server is not touched.
- `wprs restart` starts the new binary, waits until it is serving, then stops the old one, so that visitors see no downtime. `wprs build --restart` does both.
- `wprs new plugin <name>` and `wprs new theme <name>` scaffold a folder.
- The folder name is the plugin or theme slug, as in WordPress. Header data (name, version, author, description, text domain, requires) comes from `[package.metadata.wprs]` in `Cargo.toml` for plugins and from `style.css` for themes.
- Static assets (JS, CSS, images, `block.json`, translations) are served under `/wp-content/plugins/<slug>/` and `/wp-content/themes/<slug>/`.
- Each plugin and theme pins the `wprs-sdk` version it was written for. The build refuses incompatible versions with a clear message.

Compiled-in code runs with the full privileges of the server. There is no sandbox. Operators must only install plugins and themes they trust, exactly as with PHP WordPress. Say so in the operator documentation.

A plugin panic must not take the server down: catch unwinding at the request boundary, return a 500 for that request, log the plugin and hook. Build with unwinding enabled for this reason.

Semantic versioning of `wprs-sdk` is a compatibility promise to plugin authors. Do not break it casually once declared stable.

### 9.6 First-party samples (prove the SDK, are not products)

1. A minimal content filter (above).
2. A custom post type with taxonomy, meta boxes, REST fields, admin columns and a settings page.
3. A dynamic block with `block.json`, editor script, and Rust render callback.
4. A plugin with its own table, cron event, admin-ajax handler and CLI command.
5. Rust ports of the bundled block themes (section 8.1) prove the current theme SDK by DOM diff. A Rust port of Twenty Twenty-One proves the classic-style theme SDK the same way (ADR 0014).

### 9.7 Deployment

wprs must run on ordinary servers that site owners control: a VPS, a dedicated machine, or a container. It is one long-running program, not a set of files a web host executes per request, so PHP-only shared hosting cannot run it. State this plainly in the documentation.

- **Platforms**: Linux x86-64 and arm64 are required and tested in CI. macOS must work for development. Windows is best effort.
- **Prebuilt release**: each release ships a ready-to-run binary per platform containing core and the bundled themes, statically linked so it has no system library dependencies, plus the static assets. A site with no extra plugins or themes needs no Rust toolchain: download, run the setup screens, done.
- **Sites with plugins or custom themes** need a build. Two supported routes: install the Rust toolchain on the server and run `wprs build --restart`; or build elsewhere (a developer machine or CI, cross-compiling for the server's platform) and upload the resulting binary. Provide a Docker image containing the toolchain and sources so that a build is one command with nothing to install.
- **Running**: ship a systemd unit, a Docker image and a Compose file with MySQL. The server listens on a port; documented setups cover running behind nginx or Caddy for TLS, and running directly with built-in TLS if that is implemented.
- **Files on disk**: the same shape as a WordPress install: the binary, `wprs.toml`, `wp-includes/` and `wp-admin/` (static assets), `wp-content/` (plugins, themes, uploads, languages). The process needs write access only to uploads, languages and its own cache and log directories.
- **Operations**: graceful shutdown, zero-downtime restart, health endpoint, structured logs, `wprs doctor` to check database connectivity, schema version, file permissions and missing themes.

---

## 10. Security requirements

Parity includes WordPress's security behaviour. A faster WordPress that is less safe is a failure.

- Capability and nonce checks on every write path, at the same points as the reference. Add a test per admin-ajax action, admin-post action, REST route and XML-RPC method that asserts unauthenticated and under-privileged requests are refused as in the reference.
- All SQL through prepared statements or the `prepare` equivalent. Identifier interpolation (table names, `ORDER BY` columns) only from allowlists.
- Output escaping by default in the SDK's HTML macro. `wp_kses` parity is security-critical; fuzz it differentially against the reference.
- Never instantiate or act on serialized object payloads.
- Upload validation: extension and content sniffing as the reference, no executable types, `unfiltered_upload` rules, filename sanitisation, no path traversal anywhere a user-supplied path fragment is joined.
- Outbound HTTP made on behalf of users (oEmbed, pingbacks, URL uploads, importer attachment fetch) must use the safe variant: reject private, loopback and link-local addresses, validate after DNS resolution and again on every redirect, allow only the ports the reference allows.
- XML parsing with external entities disabled.
- `unsafe` code is forbidden in wprs crates (`#![forbid(unsafe_code)]`), except in a single reviewed FFI crate if a PCRE2 binding requires it.
- Request data never lives outside `Ctx` (section 4.2). Add a test that runs interleaved requests for different users under load and asserts no cross-user content.
- Secrets (salts, database password, application passwords) never appear in logs or error pages.
- Limits: request body size, header size, multipart parts, JSON depth, regex execution time or backtracking limit, per-request memory where practical, slow-request timeout.
- `cargo audit` and `cargo deny` clean in CI.

---

## 11. Verification

### 11.1 Harness layout

`harness/` runs the reference WordPress (PHP 8.3 + OPcache, pinned version, no plugins) and wprs, each with its **own** MySQL database. The two systems never share a database.

**Owner decision, 2026-11-15: no Docker for now.** Use native PHP 8.3 and MySQL for the development and differential-test harness. Docker and Compose are not prerequisites or blockers for the current implementation. Container-based harness setup and deployment artefacts are deferred; the pinned reference and separate databases remain required.

**Instances.** Several agents run the harness at once from separate worktrees. Each (worktree, fixture family) pair has its own reference database, target database, reference server, ports and scratch directory, so no run can change state that another run is comparing. Only the MySQL server process, downloaded tools and credentials are shared (`harness/README.md`).

Fixtures are built on the reference and transferred by a harness tool that copies every table row for row into the wprs database, converting PHP-serialized values to the JSON stored form on the way. The same tool, run in reverse on read, normalises both databases to one comparable form for state diffs. This converter is test tooling. It is not shipped and is not a supported migration path. The initial single-site phase requires the unit-content and scale families below. The multisite family is retained for the later phase (section 2.4):

- **unit-test content**: the official theme unit test WXR, plus users of every role, threaded and paginated comments, sticky and password-protected and private and scheduled posts, every core block in multiple configurations, nav menus, widgets, custom templates and global style edits saved to the database, media of every supported type;
- **scale**: 10,000 posts, 50,000 comments, 2,000 terms, 1,000 users, long meta tables;
- **multisite — deferred**: subdirectory and subdomain networks. Not a current-phase M0 or release gate.

Run each snapshot under several settings: each permalink structure, at least two non-English locales including one RTL, a non-UTC timezone, each active bundled block theme (PHP original on the reference, Rust port on wprs). Classic-theme fixtures are deferred under section 2.4.

### 11.2 HTTP differential tests

For a URL corpus generated from the fixture (every post, page, archive, term, author, date archive, search, feed, sitemap, attachment, paginated variant, 404s, malformed and canonical-redirect-triggering URLs), request both servers and compare:

- status code and redirect `Location`;
- headers that matter: `Content-Type`, `Link`, `X-Robots-Tag`, `Cache-Control`/`Expires`/`Pragma`, `Last-Modified`, `ETag`, `X-WP-*`, `Allow`, `Set-Cookie` names and attributes;
- body: HTML as a normalised DOM (attribute order and insignificant whitespace ignored; text nodes compared after whitespace collapse; inline `<style>` compared as parsed CSS; inline JSON compared as JSON); XML as canonical XML; JSON by deep equality.

Normalisation is limited to a written list in `harness/NORMALISE.md`: nonces, timestamps that depend on wall-clock time, session tokens, generated passwords. Every addition to that list needs a one-line justification. Normalising away a real difference is a violation of rule 3 in section 0.

### 11.3 Function-level golden vectors

For pure functions (formatting, sanitisation, escaping, serialization, block parsing, kses, PHP-semantics helpers, date formatting, plural rules, rewrite rule generation, theme.json to CSS): a PHP script runs each function on the reference over a corpus and writes golden files; Rust tests replay them. Corpus sources: the inputs from WordPress's own PHPUnit data providers, real content from the fixtures, and a fuzzer that keeps inputs on which implementations disagree. Thousands of cases per function are expected.

### 11.4 Write-path state tests

For each mutating operation (every REST write, every admin form post, every admin-ajax action, XML-RPC write, comment post, login flows, cron run): start both servers from the same snapshot, perform the operation on each, then diff the full contents of the two databases row by row, after the documented normalisation and after decoding structured values on both sides (PHP-serialized on the reference, JSON on wprs) to one common form. Also run **fresh-install tests**: install both from nothing through their setup screens with the same answers, and diff the resulting databases.

### 11.5 Browser tests

Run WordPress's and Gutenberg's own Playwright end-to-end suites, from the pinned tags, against wprs. Track the pass rate. Tests that depend on PHP plugins used as test helpers need those helpers ported as Rust test plugins; do this rather than skipping the tests. Add visual regression (screenshot diff, reference versus wprs) for every admin screen and for front-end pages of every bundled theme.

### 11.6 Parity ledger

`docs/PARITY.md` (generated, not hand-edited) lists every reference PHP function and class method in core, every REST route, admin screen, admin-ajax action, hook, core block, XML-RPC method and CLI command, each with status: not started, implemented, verified by which test, or deviation. `wprs parity` regenerates it. A Rust function that ports a PHP function carries a doc comment naming the reference file and function. Progress is reported from this ledger and from harness pass rates only.

### 11.7 Port of the PHPUnit suite

WordPress's PHPUnit tests encode years of bug fixes. Port their cases to Rust tests, prioritised by subsystem as it is implemented. Track the count ported and passing.

---

## 12. Performance

### 12.1 Targets

Measured on the scale snapshot, release build, same host, same database server version and same data as the reference, no page cache on either side, logged-out requests unless stated.

| Metric                                            | Target                                 |
| ------------------------------------------------- | -------------------------------------- |
| Throughput, single post page                      | at least 10x reference requests/second |
| Throughput, home/archive, REST `posts` collection | at least 10x                           |
| p50 TTFB, single post                             | under 5 ms                             |
| p99 TTFB, single post                             | under 25 ms                            |
| Resident memory under sustained load              | under 100 MB                           |
| Logged-in admin list screen                       | at least 5x                            |
| Cold start to first request served                | under 1 second                         |

Use a fixed load tool and settings recorded in `harness/bench/`, a warm-up period, and at least three runs. `wprs bench` reproduces the whole comparison and prints the table. Report hardware.

### 12.2 Rules

- Correctness first. No optimisation may change observable behaviour, and the full differential suite runs on every performance change.
- Expected sources of speed: no per-request bootstrap, frozen registries, process-wide object cache with precise invalidation, pooled connections, precompiled rewrite regexes, parsed-block and parsed-template caches keyed by content hash, cached theme.json stylesheet, fewer queries through the same cache-priming WordPress does.
- Do not add a full-page cache. It is out of scope and would hide regressions.
- Hook dispatch with no listeners must be nearly free. Measure it.
- Add a benchmark regression gate to CI once M3 is reached.

---

## 13. Milestones

Each milestone ends with its active-scope exit criteria met and reported from the harness. Section 2.4 deferrals override the broader eventual-port descriptions: they do not block the current single-site phase, and must not be reported as implemented. Verify the dependencies exercised by each integrated path before relying on them. Under section 2.5, incomplete unrelated helper coverage does not block progress toward a usable core. The plan works for one agent working alone, in sequence, over many sessions. Agents may also work in parallel, one worktree and branch each, on independent crates or slices; `AGENTS.md` has the rules for that, and the project owner settles any conflict between branches.

| #   | Milestone                    | Exit criteria                                                                                                                                                                                                                                                                                                   |
| --- | ---------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| M0 | Harness and reference | Native PHP 8.3 + OPcache/MySQL reference up; active single-site fixture matrix loads; URL corpus and differential report exist; golden generation and parity inventory work. Multisite fixtures are deferred under section 2.4; Docker remains deferred. |
| M1  | Foundations                  | `wprs-php`, `wprs-db`, `wprs-hooks`, `wprs-cache`, `wprs-options`, `wprs-i18n`, configuration. PHP-semantics golden vectors 100%. Stored-value JSON codec round-trip property tests pass. Harness fixture converter works. Options state tests pass. Fresh install creates a schema identical to the reference. |
| M2  | Data and queries             | Model, queries, rewrite, permalinks. Query result equality across the query-var matrix. Rewrite rule arrays equal to the reference for every permalink structure.                                                                                                                                               |
| M3  | Front-end read path          | Formatting, HTML API, blocks, theme system, scripts, plugin and theme folder discovery and build. Bundled block-style default themes ported. DOM diff passes on 100% of the URL corpus for each, logged out. First benchmark recorded.                                                                          |
| M4  | Identity and interaction     | Auth, capabilities, login flows, comments, feeds, sitemaps, canonical redirects, logged-in front end and admin bar. Fresh-install tests pass.                                                                                                                                                                   |
| M5  | REST API                     | Every core route: read responses deep-equal; write state tests pass; permission matrix tests pass.                                                                                                                                                                                                              |
| M6  | Block editor                 | Admin shell, script loader, editor bootstrap, media modal, Heartbeat. Gutenberg e2e pass rate at least 95%, with every failure triaged in writing.                                                                                                                                                              |
| M7  | Classic admin                | Every remaining admin screen, list tables, settings, admin-ajax, Customizer, widgets, menus. Visual diff and state tests pass per screen.                                                                                                                                                                       |
| M8 | SDK and theme extensions | SDK beta; active samples in 9.6 use only the public SDK; block-theme and plugin/theme admin rebuild flows pass. Classic-style theme compatibility and samples are deferred under section 2.4. |
| M9  | Media                        | Upload, sizes, metadata, editing, deletion. Metadata and filename equality; state tests.                                                                                                                                                                                                                        |
| M10 | Active single-site long tail | Cron, mail, HTTP client/oEmbed, active non-XML-RPC interaction, single-site CLI, privacy tools and Site Health have differential tests. Multisite, XML-RPC and WXR import/export are deferred under section 2.4. |
| M11 | Performance                  | All targets in 12.1 met and reproducible with `wprs bench`.                                                                                                                                                                                                                                                     |
| M12 | Hardening and release        | Deployment artefacts of section 9.7, zero-wordpress.org traffic test, security test suite, fuzzing campaigns on parsers and kses, load test for cross-request leakage, soak test for memory growth, documentation for operators and plugin authors, SDK declared stable.                                        |

Scale warning: WordPress core is several hundred thousand lines of PHP plus the admin, accumulated over two decades. This is a long programme. The milestones are ordered so that M3 already yields a useful, measurable artefact (a fast read-only front end on a real database), and every later milestone adds verified surface.

---

## 14. Working rules for the implementing agent

1. Before porting a subsystem, read the reference files named for it. Port behaviour, including behaviour that looks like a bug. Known-odd behaviour that sites depend on is still the contract.
2. Do not write from memory of how WordPress works. Check the pinned source. Lists in this document are aids; directories in the reference checkout are authoritative.
3. No silent stubs. Unimplemented paths return 501 (or panic in debug builds) and log the missing function. A stub that returns a plausible value hides gaps from the harness.
4. Each ported function cites its reference file and function name in a doc comment.
5. Record every architectural choice not fixed by this document as an ADR: context, decision, alternatives, consequences.
6. Record every behavioural difference in `docs/DEVIATIONS.md`. An unrecorded difference is a bug.
7. Keep `main` green: formatting, clippy with warnings denied, unit tests and golden vectors run in CI, and `./harness/run quick` exits 0 before every commit. The gate exits 0 only when the failing set equals the owner-approved baseline in `harness/known-failures/`. A new failure is a regression; a baseline case that now passes is removed from the baseline. The baseline only shrinks.
8. Small commits scoped to one subsystem. Commit messages state which parity tests moved.
9. When blocked by a decision that belongs to the project owner (section 15, or anything that changes section 2), stop that thread, write the question with options and a recommendation, and continue on work that does not depend on it.
10. Report status as numbers from the harness and ledger, including failures. Do not describe a milestone as done while its exit criteria are unmet.
11. Apply section 2.5 when selecting work: finish integrated single-site core capabilities before exhaustive helper parity or compatibility. Helper work must directly unblock the current core path; track remaining coverage for follow-up.
12. The oracle is protected from the implementer. Changes to the comparator, `harness/NORMALISE.md`, `docs/DEVIATIONS.md`, the fixture transfer, the gate and guard, CI and existing harness tests, changes to existing golden cases, and additions to a known-failure baseline are blocked by `harness/oracle_guard.py` until the project owner approves them with an `Oracle-Change-Approved` commit trailer. An agent never adds that trailer on its own decision.
13. Standing rules that come out of repeated failures live in `AGENTS.md`. Read it first in every session.

### 14.1 Environment the agent needs

Check these before anything else and stop with a clear report if one is missing, because without them nothing can be verified:

- a Rust toolchain and permission to run long builds;
- native PHP 8.3 + OPcache and MySQL, able to run the pinned WordPress reference oracle with a database separate from wprs; Docker is deferred by the owner decision in section 11.1;
- network access to fetch the WordPress source at the pinned tag and crates;
- a headless browser for the Playwright suites (needed from M6);
- commands allowed to run for at least 30 minutes, and several GB of disk.

For now, use the native PHP 8.3 and MySQL setup; do not install or require Docker. There is no fallback for having no reference at all: do not proceed on unit tests alone.

### 14.2 Working across sessions

This project is far larger than one session or one context window. Assume every session starts with no memory of the last.

- `docs/STATUS.md` is the handoff file and holds the current state only: scope, numbers from the last gate run, what is in progress and its exact state, the next three tasks. Keep it short and replace stale lines; what a slice did belongs in its commit message. Read `AGENTS.md` first in every session, then `docs/STATUS.md`, then `SPEC.md` sections 0 to 2, then the section for the subsystem in hand.
- Work in slices small enough to finish and verify within one session: one function family, one REST controller, one admin screen, one core block.
- The loop for every slice: read the reference source, generate or extend the golden vectors or differential cases for it, watch them fail, implement, watch them pass, run the regression subset, commit, update the ledger.
- `./harness/run` is the single entry point. `./harness/run quick` (under two minutes: unit tests, golden vectors, and differential tests for the subsystem named) runs after each slice. `./harness/run full` runs before closing a milestone. Both print a short summary (counts, the first few failures with a minimal diff each, new failures first, then the gate verdict) and write full detail to a file, so results fit in the agent's context.
- Failures must be reproducible one at a time: `./harness/run case <id>` reruns a single URL, function vector or state test and prints the complete diff.
- Commit after every verified slice, so a lost session loses at most one slice.

---

## 15. Open questions for the project owner

These are unresolved and affect design. Defaults are in force until answered.

None blocking. Three defaults chosen by the spec author that the owner may want to overrule:

1. **Emoji and Gravatar** (section 6.21). Emoji images are served locally; Gravatar avatars still load from gravatar.com in visitors' browsers. Gravatar could instead be off by default.
2. **WXR import and export** (section 6.19) is kept as the one bridge to and from existing WordPress sites. It could be dropped entirely.
3. **Trademark.** The name "WordPress Rust" was chosen by the owner; see the note at the top.

Deferred by decision, not open: multisite; XML-RPC; WXR import/export (owner decision 2026-11-16, section 2.4); Rust equivalents of popular PHP plugins; following WordPress releases after the pinned one; multi-server operation. Full WP-CLI compatibility and the editor/admin were discussed as possible further cuts, but were not approved for deferral.
