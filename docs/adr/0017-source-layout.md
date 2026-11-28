# ADR 0017 — WordPress source layout

**Accepted**

Core ports live under the WordPress directory they come from, inside the
matching subsystem. Use the PHP file stem with underscores in place of
hyphens and omit the `class-` prefix from WordPress class filenames.
For example, `class-wp-html-processor.php` maps to `wp_html_processor.rs`.
When a PHP file is ported across several Rust files in the same subsystem,
use its normalized stem as a directory. Keep descriptive names for
generated inputs, Rust infrastructure, and files that combine multiple
PHP sources without a clear primary counterpart.

The server uses `#[path]` declarations for ports that use its `Ctx` or
other server internals. They live next to the corresponding subsystem on
disk and compile in the server package. For example, the admin screen tree
lives in `wp-admin/wprs-admin/src/screens/`. Keep Rust module names and
visibility stable when moving existing files. Defer further Cargo crate
splits until build times justify them.

Cron, XML-RPC and WP-CLI are server module directories. Rewrite code
continues to live in the query, model, theme and feed crates. The i18n,
multisite and SDK crate names describe planned work. The API, preparation
and query parts of `class-wpdb.php` stay in `wprs-model/src/wpdb/` because
they use `wprs-hooks` and `wprs-php`, which are outside the dependencies
of `wprs-db`.

Bundled SimplePie, Requests, the AI client and PSR-7 stay in
`wprs-http-client`. Sodium stays in `wprs-auth`, getID3 and PclZip in
`wprs-media`, and PHPMailer in `wprs-mail`.

The server keeps its entry-point routing and request context under
`src/`. Put vector adapters under `src/vectors/` and harness checks
under `src/checks/`. The binary's source-layout unit test enforces the
list of top-level Rust files in `src/`.
